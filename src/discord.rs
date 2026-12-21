//! Discord Rich Presence over the local IPC socket (no extra crates). Does nothing when Discord is
//! not running, when the toggle is off, or when this build has no Discord application ID.

use std::{
    io::{Read, Write},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(unix)]
type Stream = std::os::unix::net::UnixStream;
/// On Windows Discord listens on a named pipe, which opens like a file.
#[cfg(windows)]
type Stream = std::fs::File;

use serde_json::{Value, json};

static CONN: Mutex<Option<Stream>> = Mutex::new(None);
static STATE: Mutex<(String, u64)> = Mutex::new((String::new(), 0));

pub fn app_id() -> Option<String> {
    std::env::var("SOLAR_DISCORD_ID")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| option_env!("SOLAR_DISCORD_BUILTIN").filter(|v| !v.is_empty()).map(String::from))
}

pub fn available() -> bool {
    app_id().is_some()
}

#[cfg(unix)]
fn socket_paths() -> Vec<std::path::PathBuf> {
    let mut bases = Vec::new();
    if let Ok(d) = std::env::var("XDG_RUNTIME_DIR") {
        for sub in ["", "app/com.discordapp.Discord/", "app/dev.vencord.Vesktop/", "snap.discord/"] {
            bases.push(std::path::PathBuf::from(&d).join(sub));
        }
    }
    bases.push(std::path::PathBuf::from("/tmp"));
    bases.iter().flat_map(|b| (0..10).map(move |i| b.join(format!("discord-ipc-{i}")))).collect()
}

#[cfg(windows)]
fn socket_paths() -> Vec<std::path::PathBuf> {
    (0..10).map(|i| std::path::PathBuf::from(format!(r"\\.\pipe\discord-ipc-{i}"))).collect()
}

fn frame(op: u32, payload: &Value) -> Vec<u8> {
    let body = payload.to_string().into_bytes();
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

fn read_frame(s: &mut Stream) -> Option<Value> {
    let mut head = [0u8; 8];
    s.read_exact(&mut head).ok()?;
    let len = u32::from_le_bytes(head[4..8].try_into().ok()?) as usize;
    if len > 1 << 20 {
        return None;
    }
    let mut body = vec![0u8; len];
    s.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

#[cfg(unix)]
fn open(path: &std::path::Path) -> Option<Stream> {
    let s = Stream::connect(path).ok()?;
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(3)));
    let _ = s.set_write_timeout(Some(std::time::Duration::from_secs(3)));
    Some(s)
}

#[cfg(windows)]
fn open(path: &std::path::Path) -> Option<Stream> {
    std::fs::OpenOptions::new().read(true).write(true).open(path).ok()
}

fn connect(id: &str) -> Option<Stream> {
    for path in socket_paths() {
        let Some(mut s) = open(&path) else { continue };
        if s.write_all(&frame(0, &json!({ "v": 1, "client_id": id }))).is_err() {
            continue;
        }
        if read_frame(&mut s).is_some() {
            return Some(s);
        }
    }
    None
}

fn send(activity: Option<Value>) {
    let Some(id) = app_id() else { return };
    let mut guard = CONN.lock().unwrap();
    for attempt in 0..2 {
        if guard.is_none() {
            *guard = connect(&id);
        }
        let Some(s) = guard.as_mut() else { return };
        let msg = json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": std::process::id(), "activity": activity },
            "nonce": format!("{}", SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)),
        });
        if s.write_all(&frame(1, &msg)).is_ok() && read_frame(s).is_some() {
            return;
        }
        *guard = None; // connection died; retry once with a fresh one
        let _ = attempt;
    }
}

fn enabled() -> bool {
    crate::settings::load().discord_rpc && available()
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn show(details: String, state: String, since: u64) {
    if !enabled() {
        return;
    }
    std::thread::spawn(move || {
        send(Some(json!({
            "details": details,
            "state": state,
            "timestamps": { "start": since },
            // Shows the logo if an art asset with this key was uploaded to the Discord application.
            "assets": { "large_image": "solar", "large_text": "Solar Client" },
        })));
    });
}

/// Called when the launcher opens.
pub fn start() {
    let since = now_secs();
    *STATE.lock().unwrap() = (String::new(), since);
    show("In the launcher".into(), "Solar Client".into(), since);
}

pub fn playing(label: &str) {
    let since = now_secs();
    *STATE.lock().unwrap() = (label.to_string(), since);
    show(format!("Playing {label}"), "Solar Client".into(), since);
}

pub fn idle() {
    let since = now_secs();
    *STATE.lock().unwrap() = (String::new(), since);
    show("In the launcher".into(), "Solar Client".into(), since);
}

/// Applies the settings toggle immediately.
pub fn apply_setting() {
    if enabled() {
        let (label, since) = STATE.lock().unwrap().clone();
        if label.is_empty() {
            show("In the launcher".into(), "Solar Client".into(), if since == 0 { now_secs() } else { since });
        } else {
            show(format!("Playing {label}"), "Solar Client".into(), since);
        }
    } else if available() {
        std::thread::spawn(|| {
            send(None);
            *CONN.lock().unwrap() = None;
        });
    }
}
