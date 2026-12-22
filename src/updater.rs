//! Looks for a newer Solar Client release on GitHub and, on Windows, installs it: the setup
//! program from the release is downloaded, checked, and run in passive update mode.

use std::{fs, io::Read, path::PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

const LATEST: &str = "https://api.github.com/repos/noxilith/Solar-Client/releases/latest";

#[derive(Debug, Serialize)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub notes: String,
    pub current: String,
    /// Set when this system can install the update by itself (the Windows setup program).
    pub can_install: bool,
}

/// What the installer download needs, taken from the release's asset list.
#[derive(Debug, PartialEq)]
pub struct Installer {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub sha256: Option<String>,
}

/// The `*-Setup.exe` asset, if the release has one. Only github.com release downloads are accepted.
pub fn pick_installer(release: &Value) -> Option<Installer> {
    release["assets"].as_array()?.iter().find_map(|a| {
        let name = a["name"].as_str()?;
        let url = a["browser_download_url"].as_str()?;
        if !name.ends_with("-Setup.exe") || !url.starts_with("https://github.com/noxilith/Solar-Client/releases/download/") {
            return None;
        }
        Some(Installer {
            name: name.to_string(),
            url: url.to_string(),
            size: a["size"].as_u64().unwrap_or(0),
            sha256: a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(|d| d.to_lowercase()),
        })
    })
}

fn parts(v: &str) -> Vec<u64> {
    v.trim_start_matches('v').split(['.', '-', '+']).map_while(|p| p.parse().ok()).collect()
}

pub fn newer(latest: &str, current: &str) -> bool {
    parts(latest) > parts(current)
}

fn fetch_latest() -> Result<Option<Value>> {
    let mut resp = ureq::get(LATEST)
        .header("User-Agent", concat!("noxilith/Solar-Client/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .config()
        .http_status_as_error(false)
        .build()
        .call()?;
    if resp.status().as_u16() != 200 {
        return Ok(None);
    }
    Ok(Some(resp.body_mut().read_json()?))
}

/// `Ok(None)` when up to date, or when no release has been published yet.
pub fn check() -> Result<Option<Release>> {
    let current = env!("CARGO_PKG_VERSION");
    let Some(v) = fetch_latest()? else { return Ok(None) };
    let tag = v["tag_name"].as_str().unwrap_or_default();
    let url = v["html_url"].as_str().unwrap_or_default();
    if tag.is_empty() || !url.starts_with("https://github.com/") || !newer(tag, current) {
        return Ok(None);
    }
    Ok(Some(Release {
        version: tag.trim_start_matches('v').to_string(),
        url: url.to_string(),
        notes: v["body"].as_str().unwrap_or_default().chars().take(600).collect(),
        current: current.to_string(),
        can_install: cfg!(windows) && pick_installer(&v).is_some(),
    }))
}

fn download_installer(i: &Installer) -> Result<PathBuf> {
    let dir = std::env::temp_dir().join("Solar-Client-Update");
    fs::create_dir_all(&dir)?;
    let path = dir.join(&i.name);
    let mut resp = ureq::get(&i.url)
        .header("User-Agent", concat!("noxilith/Solar-Client/", env!("CARGO_PKG_VERSION")))
        .call()
        .context("downloading the update")?;
    let mut reader = resp.body_mut().as_reader();
    let mut file = fs::File::create(&path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        std::io::Write::write_all(&mut file, &buf[..n])?;
        total += n as u64;
        if total > 300 * 1024 * 1024 {
            bail!("The update is unexpectedly large");
        }
    }
    drop(file);
    if i.size != 0 && total != i.size {
        let _ = fs::remove_file(&path);
        bail!("The update download was incomplete");
    }
    if let Some(expected) = &i.sha256 {
        let got: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if &got != expected {
            let _ = fs::remove_file(&path);
            bail!("The update failed its checksum and was not installed");
        }
    }
    Ok(path)
}

/// Starts the setup program through the shell. A plain process spawn fails with "the requested
/// operation requires elevation" because the installer asks for administrator rights; the shell
/// shows the usual Windows prompt instead.
#[cfg(windows)]
fn start_installer(path: &std::path::Path) -> Result<()> {
    use std::{ffi::OsStr, os::windows::ffi::OsStrExt};
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let wide = |s: &OsStr| s.encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let (verb, file, params) = (wide(OsStr::new("open")), wide(path.as_os_str()), wide(OsStr::new("/P /R /UPDATE")));
    // SAFETY: all strings are NUL-terminated and outlive the call.
    let result = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), params.as_ptr(), std::ptr::null(), SW_SHOWNORMAL) };
    if (result as isize) <= 32 {
        bail!("Windows could not start the installer (code {})", result as isize);
    }
    Ok(())
}

#[cfg(not(windows))]
fn start_installer(_path: &std::path::Path) -> Result<()> {
    bail!("Automatic updates are only available in the Windows installer version")
}

/// Downloads the newest setup program and starts it in passive update mode (a progress bar, then the
/// new version starts). The caller should quit right after this returns so the files are free.
pub fn install_latest() -> Result<()> {
    if !cfg!(windows) {
        bail!("Automatic updates are only available in the Windows installer version");
    }
    let v = fetch_latest()?.ok_or_else(|| anyhow!("No release found"))?;
    let tag = v["tag_name"].as_str().unwrap_or_default();
    if !newer(tag, env!("CARGO_PKG_VERSION")) {
        bail!("You already have the latest version");
    }
    let installer = pick_installer(&v).ok_or_else(|| anyhow!("This release has no installer for Windows"))?;
    let path = download_installer(&installer)?;
    start_installer(&path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(newer("v0.2.0", "0.1.0"));
        assert!(newer("0.10.0", "0.9.5"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.0.9", "0.1.0"));
    }

    #[test]
    fn picks_the_windows_installer() {
        let rel = serde_json::json!({"assets":[
            {"name":"notes.txt","browser_download_url":"https://github.com/noxilith/Solar-Client/releases/download/v1/notes.txt"},
            {"name":"Evil-Setup.exe","browser_download_url":"https://evil.example/Evil-Setup.exe"},
            {"name":"Solar-Client-1.0.0-Setup.exe","size":123,"digest":"sha256:ABCDEF",
             "browser_download_url":"https://github.com/noxilith/Solar-Client/releases/download/v1.0.0/Solar-Client-1.0.0-Setup.exe"}]});
        let i = pick_installer(&rel).unwrap();
        assert_eq!((i.name.as_str(), i.size, i.sha256.as_deref()), ("Solar-Client-1.0.0-Setup.exe", 123, Some("abcdef")));
        assert!(pick_installer(&serde_json::json!({"assets":[]})).is_none());
    }
}
