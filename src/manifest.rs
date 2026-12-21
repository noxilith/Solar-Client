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
    let cache = crate::launcher::data_root().ok().map(|r| r.join("manifest-cache.json"));
    let online: Result<Manifest> = ureq::get(MANIFEST_URL).call().map_err(Into::into).and_then(|mut r| r.body_mut().read_json().map_err(Into::into));
    match online {
        Ok(m) => {
            OFFLINE.store(false, std::sync::atomic::Ordering::Relaxed);
            if let Some(p) = &cache {
                let _ = std::fs::write(p, serde_json::to_vec(&m).unwrap_or_default());
            }
            Ok(m)
        }
        Err(e) => {
            // No network: fall back to the last list we saw so installed versions still launch.
            let cached = cache.and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice::<Manifest>(&b).ok());
            match cached {
                Some(m) => {
                    OFFLINE.store(true, std::sync::atomic::Ordering::Relaxed);
                    Ok(m)
                }
                None => Err(e),
            }
        }
    }
}

/// True when the last manifest came from the cache because the network was unreachable.
pub static OFFLINE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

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
