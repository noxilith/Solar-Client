//! Solar Client's built-in Fabric mod and the JVM agent that loads it.
//!
//! Both jars are embedded in the launcher (built by `scripts/build-solar-mod.sh`). Before a launch
//! they are written under the data folder, and the game gets `-javaagent:<agent>=<mod jar>`; the
//! agent hands the mod to Fabric Loader, so nothing is added to the instance's mods folder.

use std::{fs, path::PathBuf};

use anyhow::Result;

use crate::launcher::data_root;

static AGENT: &[u8] = include_bytes!("../assets/solar-mod/solar-agent.jar");
static MOD: &[u8] = include_bytes!("../assets/solar-mod/solarclient-mod.jar");

/// The mod is built for Minecraft 26.3 on Fabric only, for now.
pub fn supported(loader: &str, version_id: &str) -> bool {
    loader == "fabric" && (version_id == "26.3" || version_id.starts_with("26.3."))
}

fn write_if_changed(path: &PathBuf, bytes: &[u8]) -> Result<()> {
    if fs::read(path).map(|b| b == bytes).unwrap_or(false) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, bytes)?;
    Ok(())
}

/// Writes the jars out and returns (agent, mod). `None` when this build shipped without them or
/// they cannot be written; the game then just starts without the mod.
pub fn prepare() -> Option<(PathBuf, PathBuf)> {
    if AGENT.is_empty() || MOD.is_empty() {
        return None;
    }
    let run = || -> Result<(PathBuf, PathBuf)> {
        let dir = data_root()?.join("solar-mod");
        let agent = dir.join("solar-agent.jar");
        let modjar = dir.join("solarclient-mod.jar");
        write_if_changed(&agent, AGENT)?;
        write_if_changed(&modjar, MOD)?;
        Ok((agent, modjar))
    };
    match run() {
        Ok(p) => Some(p),
        Err(e) => {
            eprintln!("solar mod: {e:#}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::supported;

    #[test]
    fn only_fabric_26_3() {
        assert!(supported("fabric", "26.3"));
        assert!(supported("fabric", "26.3.1"));
        assert!(!supported("fabric", "26.4"));
        assert!(!supported("fabric", "26.30"));
        assert!(!supported("forge", "26.3"));
        assert!(!supported("fabric", "1.21.4"));
    }
}
