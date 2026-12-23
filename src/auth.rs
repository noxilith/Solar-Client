//! Microsoft -> Xbox Live -> XSTS -> Minecraft login using the OAuth device-code flow.
//!
//! Needs an Azure "Application (client) ID" registered as a public client that allows personal
//! Microsoft accounts. Mojang must also approve the app for the Minecraft services API.

use std::{
    fs,
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, anyhow, bail};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::launcher::{Events, data_root};

const DEVICE_CODE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const XBL_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MC_LOGIN_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
const MC_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
const AUTHORIZE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
const SCOPE: &str = "XboxLive.signin offline_access";

struct Session {
    name: String,
    uuid: String,
    mc_token: String,
    expires_at: u64,
    refresh_token: String,
    skin_url: Option<String>,
    variant: String,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
/// Bumped to cancel or replace a running device-code poller.
static POLL_GEN: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Serialize)]
pub struct AccountInfo {
    pub name: String,
    pub uuid: String,
    /// Full skin PNG, base64. The UI crops the head out of it.
    pub skin_png: Option<String>,
    /// "classic" (wide arms) or "slim"
    pub variant: String,
}

/// An account in the switcher.
#[derive(Clone, Serialize)]
pub struct AccountSummary {
    pub name: String,
    pub uuid: String,
    pub skin_png: Option<String>,
    pub active: bool,
}

#[derive(Serialize)]
pub struct DeviceCode {
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
}

pub struct LaunchAuth {
    pub name: String,
    pub uuid: String,
    pub token: String,
}

#[derive(Serialize, Deserialize, Default)]
struct Config {
    #[serde(default)]
    ms_client_id: String,
}

// ------------------------------------------------------------------ storage

fn config_path() -> Result<PathBuf> {
    Ok(data_root()?.join("config.json"))
}

fn account_path() -> Result<PathBuf> {
    Ok(data_root()?.join("account.json"))
}

/// Client ID embedded at build time (see build.rs), if this build has one.
pub fn builtin_client_id() -> Option<&'static str> {
    option_env!("SOLAR_MS_BUILTIN").filter(|k| !k.is_empty())
}

/// Order: environment, the player's saved ID, then the one built into this version.
pub fn client_id() -> Option<String> {
    if let Ok(id) = std::env::var("SOLAR_MS_CLIENT_ID") {
        if !id.trim().is_empty() {
            return Some(id.trim().to_string());
        }
    }
    let saved = config_path()
        .ok()
        .and_then(|p| fs::read(p).ok())
        .and_then(|b| serde_json::from_slice::<Config>(&b).ok())
        .map(|c| c.ms_client_id.trim().to_string())
        .filter(|id| !id.is_empty());
    saved.or_else(|| builtin_client_id().map(String::from))
}

pub fn set_client_id(id: &str) -> Result<()> {
    let id = id.trim();
    let valid = id.len() >= 32 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    if !valid {
        bail!("That does not look like an Azure client ID (a GUID like 00000000-0000-0000-0000-000000000000)");
    }
    let path = config_path()?;
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(path, serde_json::to_vec_pretty(&Config { ms_client_id: id.into() })?)?;
    Ok(())
}

#[derive(Serialize, Deserialize, Clone)]
struct Stored {
    uuid: String,
    name: String,
    refresh_token: String,
    #[serde(default)]
    skin_png: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct Store {
    active: Option<String>,
    accounts: Vec<Stored>,
}

fn store_path() -> Result<PathBuf> {
    Ok(data_root()?.join("accounts.json"))
}

fn load_store() -> Store {
    if let Some(s) = store_path().ok().and_then(|p| fs::read(p).ok()).and_then(|b| serde_json::from_slice::<Store>(&b).ok()) {
        return s;
    }
    // Older versions kept one bare refresh token; adopt it (its name/uuid are filled in at login).
    let old: Option<String> = account_path()
        .ok()
        .and_then(|p| fs::read(p).ok())
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v.get("refresh_token")?.as_str().map(String::from));
    match old {
        Some(t) => Store { active: Some(String::new()), accounts: vec![Stored { uuid: String::new(), name: String::new(), refresh_token: t, skin_png: None }] },
        None => Store::default(),
    }
}

fn save_store(st: &Store) -> Result<()> {
    let path = store_path()?;
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(&path, serde_json::to_vec(st)?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    }
    if let Ok(old) = account_path() {
        let _ = fs::remove_file(old);
    }
    Ok(())
}

// --------------------------------------------------------------------- http

fn http() -> ureq::Agent {
    // Without timeouts one stalled request leaves the login spinning forever.
    ureq::Agent::new_with_config(
        ureq::config::Config::builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(30)))
            .build(),
    )
}

pub(crate) fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn read(mut resp: ureq::http::Response<ureq::Body>) -> (u16, Value) {
    let status = resp.status().as_u16();
    (status, resp.body_mut().read_json().unwrap_or(Value::Null))
}

fn form_post(agent: &ureq::Agent, url: &str, fields: &[(&str, &str)]) -> Result<(u16, Value)> {
    let body = fields
        .iter()
        .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
        .collect::<Vec<_>>()
        .join("&");
    let resp = agent
        .post(url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(body)
        .with_context(|| format!("POST {url}"))?;
    Ok(read(resp))
}

fn json_post(agent: &ureq::Agent, url: &str, body: &Value) -> Result<(u16, Value)> {
    let resp = agent
        .post(url)
        .header("Accept", "application/json")
        .send_json(body)
        .with_context(|| format!("POST {url}"))?;
    Ok(read(resp))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// -------------------------------------------------------------------- chain

fn xsts_error(code: u64) -> String {
    match code {
        2148916233 => "This Microsoft account has no Xbox profile. Sign in once at xbox.com to create one.".into(),
        2148916235 => "Xbox Live is not available in your country or region.".into(),
        2148916236 | 2148916237 => "This account needs adult verification on the Xbox site.".into(),
        2148916238 => "This is a child account. An adult must add it to a Microsoft family first.".into(),
        c => format!("Xbox authorization failed (error {c})"),
    }
}

/// Turns a Microsoft access token into a Minecraft session.
fn minecraft_session(agent: &ureq::Agent, ms_access: &str, refresh_token: String) -> Result<Session> {
    let (st, xbl) = json_post(
        agent,
        XBL_URL,
        &json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={ms_access}")
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        }),
    )?;
    if st != 200 {
        bail!("Xbox Live sign-in failed (HTTP {st})");
    }
    let xbl_token = xbl["Token"].as_str().ok_or_else(|| anyhow!("Xbox Live sent no token"))?;
    let uhs = xbl["DisplayClaims"]["xui"][0]["uhs"]
        .as_str()
        .ok_or_else(|| anyhow!("Xbox Live sent no user hash"))?;

    let (st, xsts) = json_post(
        agent,
        XSTS_URL,
        &json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl_token] },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        }),
    )?;
    if st != 200 {
        match xsts["XErr"].as_u64() {
            Some(code) => bail!(xsts_error(code)),
            None => bail!("Xbox authorization failed (HTTP {st})"),
        }
    }
    let xsts_token = xsts["Token"].as_str().ok_or_else(|| anyhow!("XSTS sent no token"))?;

    let (st, mc) = json_post(
        agent,
        MC_LOGIN_URL,
        &json!({ "identityToken": format!("XBL3.0 x={uhs};{xsts_token}") }),
    )?;
    if st != 200 {
        bail!(
            "Minecraft sign-in failed (HTTP {st}). If this is a new Azure app, Mojang must approve it first: https://aka.ms/AppRegInfo"
        );
    }
    let mc_token = mc["access_token"].as_str().ok_or_else(|| anyhow!("no Minecraft token"))?.to_string();
    let expires_in = mc["expires_in"].as_u64().unwrap_or(86400);

    let resp = agent
        .get(MC_PROFILE_URL)
        .header("Authorization", format!("Bearer {mc_token}"))
        .call()
        .context("GET minecraft profile")?;
    let (st, profile) = read(resp);
    if st == 404 {
        bail!("This Microsoft account does not own Minecraft: Java Edition");
    }
    if st != 200 {
        bail!("Could not read the Minecraft profile (HTTP {st})");
    }
    let active_skin = profile["skins"].as_array().and_then(|s| s.iter().find(|x| x["state"] == "ACTIVE").or_else(|| s.first()));
    let skin_url = active_skin.and_then(|s| s["url"].as_str()).map(String::from);
    let variant = if active_skin.and_then(|s| s["variant"].as_str()) == Some("SLIM") { "slim" } else { "classic" }.to_string();

    Ok(Session {
        name: profile["name"].as_str().ok_or_else(|| anyhow!("profile has no name"))?.to_string(),
        uuid: profile["id"].as_str().ok_or_else(|| anyhow!("profile has no id"))?.to_string(),
        mc_token,
        expires_at: now() + expires_in,
        refresh_token,
        skin_url,
        variant,
    })
}

fn session_from_token_response(agent: &ureq::Agent, tok: &Value, fallback_refresh: &str) -> Result<Session> {
    let access = tok["access_token"].as_str().ok_or_else(|| anyhow!("no Microsoft access token"))?;
    let refresh = tok["refresh_token"].as_str().unwrap_or(fallback_refresh).to_string();
    minecraft_session(agent, access, refresh)
}

fn refresh(agent: &ureq::Agent, refresh_token: &str) -> Result<Session> {
    let client = client_id().ok_or_else(|| anyhow!("no Azure client ID configured"))?;
    let (st, tok) = form_post(
        agent,
        TOKEN_URL,
        &[
            ("client_id", &client),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("scope", SCOPE),
        ],
    )?;
    if st != 200 {
        bail!(
            "Session expired: {}",
            tok["error_description"].as_str().unwrap_or("please log in again")
        );
    }
    session_from_token_response(agent, &tok, refresh_token)
}

fn info(agent: &ureq::Agent, s: &Session) -> AccountInfo {
    let skin_png = s.skin_url.as_ref().and_then(|u| {
        let bytes = agent.get(u).call().ok()?.body_mut().read_to_vec().ok()?;
        Some(B64.encode(bytes))
    });
    AccountInfo { name: s.name.clone(), uuid: s.uuid.clone(), skin_png, variant: s.variant.clone() }
}

/// Makes this session the active one and remembers the account for next time.
fn store(agent: &ureq::Agent, s: Session) -> Result<AccountInfo> {
    let account = info(agent, &s);
    let mut st = load_store();
    st.accounts.retain(|a| a.uuid != s.uuid && !a.uuid.is_empty());
    st.accounts.insert(0, Stored { uuid: s.uuid.clone(), name: s.name.clone(), refresh_token: s.refresh_token.clone(), skin_png: account.skin_png.clone() });
    st.active = Some(s.uuid.clone());
    save_store(&st)?;
    *SESSION.lock().unwrap() = Some(s);
    Ok(account)
}

// --------------------------------------------------------------- public API

/// Restores the active saved login. `Ok(None)` when nobody is logged in.
pub fn restore() -> Result<Option<AccountInfo>> {
    if let Some(s) = SESSION.lock().unwrap().as_ref() {
        return Ok(Some(info(&http(), s)));
    }
    let st = load_store();
    let Some(active) = st.active.as_ref() else { return Ok(None) };
    let Some(acc) = st.accounts.iter().find(|a| &a.uuid == active) else { return Ok(None) };
    if client_id().is_none() {
        return Ok(None);
    }
    let agent = http();
    let session = refresh(&agent, &acc.refresh_token)?;
    Ok(Some(store(&agent, session)?))
}

pub fn accounts() -> Vec<AccountSummary> {
    let st = load_store();
    st.accounts
        .iter()
        .filter(|a| !a.uuid.is_empty())
        .map(|a| AccountSummary { name: a.name.clone(), uuid: a.uuid.clone(), skin_png: a.skin_png.clone(), active: st.active.as_deref() == Some(a.uuid.as_str()) })
        .collect()
}

/// Makes another saved account the active one.
pub fn switch(uuid: &str) -> Result<AccountInfo> {
    let st = load_store();
    let acc = st.accounts.iter().find(|a| a.uuid == uuid).ok_or_else(|| anyhow!("Unknown account"))?;
    let agent = http();
    let session = refresh(&agent, &acc.refresh_token)?;
    store(&agent, session)
}

/// Forgets one account. If it was the active one, nobody is logged in afterwards.
pub fn remove_account(uuid: &str) -> Result<()> {
    let mut st = load_store();
    st.accounts.retain(|a| a.uuid != uuid);
    let was_active = st.active.as_deref() == Some(uuid);
    if was_active {
        st.active = None;
        cancel();
        *SESSION.lock().unwrap() = None;
    }
    save_store(&st)
}

/// Switches to offline play without forgetting any account.
pub fn go_offline() -> Result<()> {
    cancel();
    *SESSION.lock().unwrap() = None;
    let mut st = load_store();
    st.active = None;
    save_store(&st)
}

pub fn begin(events: Events) -> Result<DeviceCode> {
    let client = client_id().ok_or_else(|| anyhow!("Set your Azure client ID first"))?;
    let agent = http();
    let (st, dc) = form_post(&agent, DEVICE_CODE_URL, &[("client_id", &client), ("scope", SCOPE)])?;
    if st != 200 {
        bail!(
            "Microsoft rejected the login request: {}",
            dc["error_description"].as_str().unwrap_or("check your client ID")
        );
    }
    let device_code = dc["device_code"].as_str().ok_or_else(|| anyhow!("no device code"))?.to_string();
    let code = DeviceCode {
        user_code: dc["user_code"].as_str().unwrap_or_default().to_string(),
        verification_uri: dc["verification_uri"].as_str().unwrap_or("https://www.microsoft.com/link").to_string(),
        expires_in: dc["expires_in"].as_u64().unwrap_or(900),
    };
    let mut interval = dc["interval"].as_u64().unwrap_or(5).max(1);
    let deadline = Instant::now() + Duration::from_secs(code.expires_in);
    let generation = POLL_GEN.fetch_add(1, Ordering::SeqCst) + 1;

    thread::spawn(move || {
        let fail = |msg: String| {
            let _ = events.emit("auth-error", msg);
        };
        let mut net_errors = 0;
        loop {
            thread::sleep(Duration::from_secs(interval));
            if POLL_GEN.load(Ordering::SeqCst) != generation {
                return;
            }
            if Instant::now() > deadline {
                return fail("The login code expired. Start again.".into());
            }
            let res = form_post(
                &agent,
                TOKEN_URL,
                &[
                    ("client_id", &client),
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                    ("device_code", &device_code),
                ],
            );
            let (st, tok) = match res {
                Ok(r) => r,
                Err(e) => {
                    net_errors += 1;
                    if net_errors >= 6 {
                        return fail(format!("Could not reach Microsoft: {e:#}"));
                    }
                    continue; // network hiccup, try again
                }
            };
            net_errors = 0;
            if st == 200 {
                let result = session_from_token_response(&agent, &tok, "").and_then(|s| store(&agent, s));
                if POLL_GEN.load(Ordering::SeqCst) != generation {
                    return;
                }
                match result {
                    Ok(account) => {
                        let _ = events.emit("auth-success", account);
                    }
                    Err(e) => fail(format!("{e:#}")),
                }
                return;
            }
            match tok["error"].as_str() {
                Some("authorization_pending") => {}
                Some("slow_down") => interval += 5,
                Some("authorization_declined") => return fail("Login was declined.".into()),
                Some("expired_token") => return fail("The login code expired. Start again.".into()),
                _ => {
                    return fail(
                        tok["error_description"].as_str().unwrap_or("Login failed").lines().next().unwrap_or("Login failed").to_string(),
                    );
                }
            }
        }
    });

    Ok(code)
}

fn random_b64(n: usize) -> Result<String> {
    let mut buf = vec![0u8; n];
    getrandom::fill(&mut buf).map_err(|e| anyhow!("no secure random source: {e}"))?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(buf))
}

fn query_param(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        if k != key {
            return None;
        }
        let v = v.replace('+', " ");
        let b = v.as_bytes();
        let mut out = Vec::with_capacity(b.len());
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'%' && i + 2 < b.len() {
                if let Some(x) = v.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    out.push(x);
                    i += 3;
                    continue;
                }
            }
            out.push(b[i]);
            i += 1;
        }
        Some(String::from_utf8_lossy(&out).into_owned())
    })
}

fn reply_page(stream: &mut std::net::TcpStream, ok: bool) {
    use std::io::Write;
    let (title, text) = if ok {
        ("You're signed in", "You can close this tab and go back to Solar Client.")
    } else {
        ("Sign-in failed", "Go back to Solar Client for details, then try again.")
    };
    let body = format!(
        "<!doctype html><meta charset=utf-8><title>Solar Client</title><body style=\"font-family:system-ui;background:#0b0c12;color:#eee;display:grid;place-items:center;height:100vh;margin:0\"><div style=\"text-align:center\"><h2 style=\"color:#ffab2e\">{title}</h2><p>{text}</p></div>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
}

/// Normal browser sign-in (authorization code + PKCE on a loopback port). Returns the URL to open.
pub fn begin_browser(events: Events) -> Result<String> {
    use std::io::{BufRead, BufReader};
    let client = client_id().ok_or_else(|| anyhow!("Set your Azure client ID first"))?;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").context("could not open a local port for the sign-in")?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let redirect = format!("http://localhost:{port}");
    let verifier = random_b64(48)?;
    let state = random_b64(16)?;
    let challenge = {
        use sha2::{Digest, Sha256};
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
    };
    let url = format!(
        "{AUTHORIZE_URL}?client_id={}&response_type=code&redirect_uri={}&response_mode=query&scope={}&state={}&code_challenge={}&code_challenge_method=S256&prompt=select_account",
        enc(&client),
        enc(&redirect),
        enc(SCOPE),
        enc(&state),
        enc(&challenge),
    );
    let generation = POLL_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let deadline = Instant::now() + Duration::from_secs(300);

    thread::spawn(move || {
        let fail = |msg: String| {
            let _ = events.emit("auth-error", msg);
        };
        loop {
            if POLL_GEN.load(Ordering::SeqCst) != generation {
                return;
            }
            if Instant::now() > deadline {
                return fail("Sign-in timed out. Try again, or use a code instead.".into());
            }
            let mut stream = match listener.accept() {
                Ok((s, _)) => s,
                Err(_) => {
                    thread::sleep(Duration::from_millis(200));
                    continue;
                }
            };
            let _ = stream.set_nonblocking(false);
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut line = String::new();
            if BufReader::new(&stream).read_line(&mut line).is_err() {
                continue;
            }
            let query = line.split_whitespace().nth(1).and_then(|t| t.split_once('?')).map(|(_, q)| q.to_string());
            let Some(query) = query else {
                reply_page(&mut stream, false); // favicon and other stray requests
                continue;
            };
            if let Some(err) = query_param(&query, "error") {
                reply_page(&mut stream, false);
                let desc = query_param(&query, "error_description").unwrap_or_default();
                let desc = desc.lines().next().unwrap_or("").to_string();
                return fail(format!("Microsoft sign-in failed: {err}. {desc}"));
            }
            if query_param(&query, "state").as_deref() != Some(state.as_str()) {
                reply_page(&mut stream, false);
                continue;
            }
            let Some(code) = query_param(&query, "code") else {
                reply_page(&mut stream, false);
                continue;
            };
            let agent = http();
            let result = form_post(
                &agent,
                TOKEN_URL,
                &[
                    ("client_id", &client),
                    ("grant_type", "authorization_code"),
                    ("code", &code),
                    ("redirect_uri", &redirect),
                    ("code_verifier", &verifier),
                    ("scope", SCOPE),
                ],
            )
            .and_then(|(st, tok)| {
                if st != 200 {
                    bail!("{}", tok["error_description"].as_str().unwrap_or("Microsoft refused the sign-in").lines().next().unwrap_or(""));
                }
                session_from_token_response(&agent, &tok, "")
            })
            .and_then(|s| store(&agent, s));
            reply_page(&mut stream, result.is_ok());
            if POLL_GEN.load(Ordering::SeqCst) != generation {
                return;
            }
            match result {
                Ok(account) => {
                    let _ = events.emit("auth-success", account);
                }
                Err(e) => fail(format!("{e:#}")),
            }
            return;
        }
    });

    Ok(url)
}

pub fn cancel() {
    POLL_GEN.fetch_add(1, Ordering::SeqCst);
}

/// Logs the active account out (forgets it).
pub fn logout() -> Result<()> {
    let active = SESSION.lock().unwrap().as_ref().map(|s| s.uuid.clone());
    match active {
        Some(uuid) => remove_account(&uuid),
        None => go_offline(),
    }
}

pub fn is_logged_in() -> bool {
    SESSION.lock().unwrap().is_some()
}

/// Credentials for starting the game; refreshes the Minecraft token when it is about to expire.
pub fn launch_session() -> Result<Option<LaunchAuth>> {
    let needs_refresh = {
        let guard = SESSION.lock().unwrap();
        match guard.as_ref() {
            None => return Ok(None),
            Some(s) if s.expires_at > now() + 120 => {
                return Ok(Some(LaunchAuth { name: s.name.clone(), uuid: s.uuid.clone(), token: s.mc_token.clone() }));
            }
            Some(s) => s.refresh_token.clone(),
        }
    };
    let agent = http();
    let session = refresh(&agent, &needs_refresh)?;
    let auth = LaunchAuth { name: session.name.clone(), uuid: session.uuid.clone(), token: session.mc_token.clone() };
    store(&agent, session)?;
    Ok(Some(auth))
}

// -------------------------------------------------------------------- skins

const SKINS_URL: &str = "https://api.minecraftservices.com/minecraft/profile/skins";

fn token() -> Result<String> {
    launch_session()?.map(|a| a.token).ok_or_else(|| anyhow!("Log in with Microsoft to change your skin"))
}

/// Width, height from a PNG header; errors when this is not a PNG.
fn png_size(png: &[u8]) -> Result<(u32, u32)> {
    if png.len() < 24 || &png[..8] != b"\x89PNG\r\n\x1a\n" || &png[12..16] != b"IHDR" {
        bail!("That is not a PNG image");
    }
    Ok((u32::from_be_bytes(png[16..20].try_into()?), u32::from_be_bytes(png[20..24].try_into()?)))
}

fn finish_skin_change(agent: &ureq::Agent, st: u16, body: &Value) -> Result<AccountInfo> {
    if st != 200 {
        let msg = body["errorMessage"].as_str().or_else(|| body["error"].as_str()).unwrap_or("the skin server refused the change");
        bail!("Could not change the skin (HTTP {st}): {msg}");
    }
    // Reload the profile so the preview shows what is really active.
    let refresh_token = SESSION.lock().unwrap().as_ref().map(|s| s.refresh_token.clone()).unwrap_or_default();
    let tok = token()?;
    let session = {
        let resp = agent.get(MC_PROFILE_URL).header("Authorization", format!("Bearer {tok}")).call()?;
        let (_, profile) = read(resp);
        let active = profile["skins"].as_array().and_then(|s| s.iter().find(|x| x["state"] == "ACTIVE").or_else(|| s.first()));
        let mut guard = SESSION.lock().unwrap();
        let s = guard.as_mut().ok_or_else(|| anyhow!("Logged out"))?;
        s.skin_url = active.and_then(|x| x["url"].as_str()).map(String::from);
        s.variant = if active.and_then(|x| x["variant"].as_str()) == Some("SLIM") { "slim" } else { "classic" }.into();
        let _ = refresh_token;
        Session { name: s.name.clone(), uuid: s.uuid.clone(), mc_token: s.mc_token.clone(), expires_at: s.expires_at, refresh_token: s.refresh_token.clone(), skin_url: s.skin_url.clone(), variant: s.variant.clone() }
    };
    let account = info(agent, &session);
    let mut st = load_store();
    if let Some(a) = st.accounts.iter_mut().find(|a| a.uuid == session.uuid) {
        a.skin_png = account.skin_png.clone();
        let _ = save_store(&st);
    }
    Ok(account)
}

/// Uploads a skin PNG (64x64 or 64x32) for the active account.
pub fn set_skin_png(png_b64: &str, variant: &str) -> Result<AccountInfo> {
    let png = B64.decode(png_b64).map_err(|_| anyhow!("The file could not be read"))?;
    let (w, h) = png_size(&png)?;
    if w != 64 || (h != 64 && h != 32) {
        bail!("Skins must be 64x64 (or old 64x32) pixels. This one is {w}x{h}.");
    }
    if png.len() > 1024 * 1024 {
        bail!("That file is too large for a skin");
    }
    let variant = if variant == "slim" { "slim" } else { "classic" };
    let boundary = "----SolarClientSkinBoundary7MA4YWxkTrZu0gW";
    let mut body = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\n{variant}\r\n").as_bytes());
    body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\nContent-Type: image/png\r\n\r\n").as_bytes());
    body.extend_from_slice(&png);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let agent = http();
    let resp = agent
        .post(SKINS_URL)
        .header("Authorization", format!("Bearer {}", token()?))
        .header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
        .send(&body[..])
        .context("uploading skin")?;
    let (st, v) = read(resp);
    finish_skin_change(&agent, st, &v)
}

/// Copies the skin of any Minecraft player (by name) onto the active account.
pub fn copy_skin_from(name: &str) -> Result<AccountInfo> {
    let name = name.trim();
    if !(1..=16).contains(&name.len()) || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        bail!("That is not a valid Minecraft username");
    }
    let agent = http();
    let (st, v) = read(agent.get(format!("https://api.mojang.com/users/profiles/minecraft/{name}")).call()?);
    let id = v["id"].as_str().filter(|_| st == 200).ok_or_else(|| anyhow!("No player named {name}"))?.to_string();
    let (st, prof) = read(agent.get(format!("https://sessionserver.mojang.com/session/minecraft/profile/{id}")).call()?);
    if st != 200 {
        bail!("Could not read that player's skin (HTTP {st})");
    }
    let tex = prof["properties"].as_array().and_then(|p| p.iter().find(|x| x["name"] == "textures")).and_then(|p| p["value"].as_str()).ok_or_else(|| anyhow!("That player has no skin data"))?;
    let decoded: Value = serde_json::from_slice(&B64.decode(tex)?)?;
    let skin = &decoded["textures"]["SKIN"];
    let url = skin["url"].as_str().ok_or_else(|| anyhow!("That player uses the default skin"))?;
    if !url.starts_with("https://textures.minecraft.net/") {
        bail!("Unexpected skin location");
    }
    let variant = if skin["metadata"]["model"] == "slim" { "slim" } else { "classic" };
    let resp = agent
        .post(SKINS_URL)
        .header("Authorization", format!("Bearer {}", token()?))
        .header("Content-Type", "application/json")
        .send_json(&json!({ "variant": variant, "url": url }))?;
    let (st, v) = read(resp);
    finish_skin_change(&agent, st, &v)
}

/// Removes the custom skin (back to Steve/Alex).
pub fn reset_skin() -> Result<AccountInfo> {
    let agent = http();
    let resp = agent.delete(format!("{SKINS_URL}/active")).header("Authorization", format!("Bearer {}", token()?)).call()?;
    let (st, v) = read(resp);
    finish_skin_change(&agent, st, &v)
}

#[cfg(test)]
mod skin_tests {
    #[test]
    fn parses_redirect_query() {
        let q = "code=M.C5%2Fabc%3Dd&state=x+y&error_description=bad%20thing";
        assert_eq!(super::query_param(q, "code").as_deref(), Some("M.C5/abc=d"));
        assert_eq!(super::query_param(q, "state").as_deref(), Some("x y"));
        assert_eq!(super::query_param(q, "error_description").as_deref(), Some("bad thing"));
        assert_eq!(super::query_param(q, "nope"), None);
    }

    use super::*;

    #[test]
    fn reads_png_size() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend_from_slice(&64u32.to_be_bytes());
        png.extend_from_slice(&32u32.to_be_bytes());
        assert_eq!(png_size(&png).unwrap(), (64, 32));
        assert!(png_size(b"not a png at all, definitely").is_err());
    }
}
