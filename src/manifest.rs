use anyhow::Result;
use serde::{Deserialize, Serialize};

pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub latest: Latest,
    pub versions: Vec<Version>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Latest {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Version {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: VersionKind,
    /// URL of the per-version JSON (libraries, assets, main class, args).
    pub url: String,
    #[serde(rename = "releaseTime")]
    pub release_time: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionKind {
    Release,
    Snapshot,
    OldBeta,
    OldAlpha,
}

impl VersionKind {
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            VersionKind::Release => "Release",
            VersionKind::Snapshot => "Snapshot",
            VersionKind::OldBeta => "Old beta",
            VersionKind::OldAlpha => "Old alpha",
        }
    }
}

/// Blocking fetch; call from a worker thread.
pub fn fetch() -> Result<Manifest> {
    let manifest = ureq::get(MANIFEST_URL).call()?.body_mut().read_json()?;
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "network"]
    fn fetches_real_manifest() {
        let m = super::fetch().unwrap();
        assert!(!m.versions.is_empty());
        assert!(m.versions.iter().any(|v| v.id == m.latest.release));
    }
}
