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
const SCOPE: &str = "XboxLive.signin offline_access";

struct Session {
    name: String,
    uuid: String,
    mc_token: String,
    expires_at: u64,
    refresh_token: String,
    skin_url: Option<String>,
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

pub fn client_id() -> Option<String> {
    if let Ok(id) = std::env::var("SOLAR_MS_CLIENT_ID") {
        if !id.trim().is_empty() {
            return Some(id.trim().to_string());
        }
    }
    let cfg: Config = serde_json::from_slice(&fs::read(config_path().ok()?).ok()?).ok()?;
    let id = cfg.ms_client_id.trim().to_string();
    (!id.is_empty()).then_some(id)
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

fn save_refresh_token(token: &str) -> Result<()> {
    let path = account_path()?;
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(&path, serde_json::to_vec(&json!({ "refresh_token": token }))?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

fn load_refresh_token() -> Option<String> {
    let v: Value = serde_json::from_slice(&fs::read(account_path().ok()?).ok()?).ok()?;
    v.get("refresh_token")?.as_str().map(String::from)
}

// --------------------------------------------------------------------- http

fn http() -> ureq::Agent {
    ureq::Agent::new_with_config(ureq::config::Config::builder().http_status_as_error(false).build())
}

fn enc(s: &str) -> String {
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
    let skin_url = profile["skins"]
        .as_array()
        .and_then(|s| s.iter().find(|x| x["state"] == "ACTIVE").or_else(|| s.first()))
        .and_then(|s| s["url"].as_str())
        .map(String::from);

    Ok(Session {
        name: profile["name"].as_str().ok_or_else(|| anyhow!("profile has no name"))?.to_string(),
        uuid: profile["id"].as_str().ok_or_else(|| anyhow!("profile has no id"))?.to_string(),
        mc_token,
        expires_at: now() + expires_in,
        refresh_token,
        skin_url,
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
    AccountInfo { name: s.name.clone(), uuid: s.uuid.clone(), skin_png }
}

fn store(agent: &ureq::Agent, s: Session) -> Result<AccountInfo> {
    save_refresh_token(&s.refresh_token)?;
    let account = info(agent, &s);
    *SESSION.lock().unwrap() = Some(s);
    Ok(account)
}

// --------------------------------------------------------------- public API

/// Restores a saved login. `Ok(None)` when nobody is logged in.
pub fn restore() -> Result<Option<AccountInfo>> {
    if let Some(s) = SESSION.lock().unwrap().as_ref() {
        return Ok(Some(info(&http(), s)));
    }
    let Some(token) = load_refresh_token() else { return Ok(None) };
    if client_id().is_none() {
        return Ok(None);
    }
    let agent = http();
    let session = refresh(&agent, &token)?;
    Ok(Some(store(&agent, session)?))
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
                Err(_) => continue, // network hiccup, try again
            };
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

pub fn cancel() {
    POLL_GEN.fetch_add(1, Ordering::SeqCst);
}

pub fn logout() -> Result<()> {
    cancel();
    *SESSION.lock().unwrap() = None;
    if let Ok(path) = account_path() {
        let _ = fs::remove_file(path);
    }
    Ok(())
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
