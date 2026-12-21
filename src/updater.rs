//! Looks for a newer Solar Client release on GitHub. Installers come later, so this only tells
//! the player and links to the release page.

use anyhow::Result;
use serde::Serialize;
use serde_json::Value;

const LATEST: &str = "https://api.github.com/repos/noxilith/Solar-Client/releases/latest";

#[derive(Debug, Serialize)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub notes: String,
    pub current: String,
}

fn parts(v: &str) -> Vec<u64> {
    v.trim_start_matches('v').split(['.', '-', '+']).map_while(|p| p.parse().ok()).collect()
}

pub fn newer(latest: &str, current: &str) -> bool {
    parts(latest) > parts(current)
}

/// `Ok(None)` when up to date, or when no release has been published yet.
pub fn check() -> Result<Option<Release>> {
    let current = env!("CARGO_PKG_VERSION");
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
    let v: Value = resp.body_mut().read_json()?;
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
    }))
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
}
