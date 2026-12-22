//! One `options.txt` that instances can share, so video, sound and key settings follow the player.
//!
//! Minecraft rewrites `options.txt` itself (replacing symlinks), so instead of linking, the shared
//! file is copied into the instance before launch and copied back after the game exits. A few keys
//! only make sense per instance (resource pack list, last server) and are never shared.

use std::{fs, path::{Path, PathBuf}};

use anyhow::Result;

use crate::launcher::data_root;

const DEFAULT_OPTIONS: &[u8] = include_bytes!("../assets/default-config/options.txt");

/// Keys that stay with each instance.
const LOCAL_KEYS: &[&str] = &["version", "resourcePacks", "incompatibleResourcePacks", "lastServer", "tutorialStep", "soundDevice"];

pub fn central_path() -> Result<PathBuf> {
    Ok(data_root()?.join("shared-options.txt"))
}

fn key_of(line: &str) -> &str {
    line.split_once(':').map(|(k, _)| k).unwrap_or(line)
}

fn is_local(line: &str) -> bool {
    LOCAL_KEYS.contains(&key_of(line))
}

/// `base` without its instance-only keys, plus the instance-only lines of `keep`.
pub fn merge(base: &str, keep: &str) -> String {
    let mut out: Vec<&str> = base.lines().filter(|l| !l.trim().is_empty() && !is_local(l)).collect();
    out.extend(keep.lines().filter(|l| !l.trim().is_empty() && is_local(l)));
    let mut s = out.join("\n");
    s.push('\n');
    s
}

/// Creates the shared file when missing: from the instance's own file if it has one, else the default.
fn ensure(central: &Path, game_options: &Path) -> Result<()> {
    if central.exists() {
        return Ok(());
    }
    let bytes = fs::read(game_options).unwrap_or_else(|_| DEFAULT_OPTIONS.to_vec());
    fs::write(central, bytes)?;
    Ok(())
}

/// Before launch: shared settings into the instance (its own pack list and server stay).
pub fn pull_with(central: &Path, game_dir: &Path) -> Result<()> {
    let own = game_dir.join("options.txt");
    ensure(central, &own)?;
    let shared = fs::read_to_string(central)?;
    let mine = fs::read_to_string(&own).unwrap_or_default();
    fs::create_dir_all(game_dir)?;
    fs::write(own, merge(&shared, &mine))?;
    Ok(())
}

/// After the game closes: this instance's settings into the shared file.
pub fn push_with(central: &Path, game_dir: &Path) -> Result<()> {
    let Ok(mine) = fs::read_to_string(game_dir.join("options.txt")) else { return Ok(()) };
    let shared = fs::read_to_string(central).unwrap_or_default();
    fs::write(central, merge(&mine, &shared))?;
    Ok(())
}

pub fn pull(game_dir: &Path) -> Result<()> {
    pull_with(&central_path()?, game_dir)
}

pub fn push(game_dir: &Path) -> Result<()> {
    push_with(&central_path()?, game_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_keys_stay_put() {
        let shared = "fov:0.9\nresourcePacks:[\"a\"]\nlastServer:x\nmaxFps:260\n";
        let mine = "fov:0.1\nresourcePacks:[\"mine\"]\nlastServer:\nversion:4189\n";
        let merged = merge(shared, mine);
        assert!(merged.contains("fov:0.9") && merged.contains("maxFps:260"));
        assert!(merged.contains("resourcePacks:[\"mine\"]") && merged.contains("version:4189"));
        assert!(!merged.contains("resourcePacks:[\"a\"]") && !merged.contains("lastServer:x"));
    }

    #[test]
    fn settings_travel_between_instances() {
        let root = std::env::temp_dir().join("solar-shared-options-test");
        let _ = fs::remove_dir_all(&root);
        let (a, b, central) = (root.join("a"), root.join("b"), root.join("shared.txt"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        // first instance has its own file, so the shared one starts from it
        fs::write(a.join("options.txt"), "fov:0.5\nresourcePacks:[\"packA\"]\n").unwrap();
        pull_with(&central, &a).unwrap();
        // the player changes a setting in A, and A closes
        fs::write(a.join("options.txt"), "fov:0.9\nresourcePacks:[\"packA\"]\n").unwrap();
        push_with(&central, &a).unwrap();
        // B has no file yet and gets the shared settings
        pull_with(&central, &b).unwrap();
        let got = fs::read_to_string(b.join("options.txt")).unwrap();
        assert!(got.contains("fov:0.9"), "{got}");
        assert!(!got.contains("packA"), "{got}");
        let _ = fs::remove_dir_all(&root);
    }
}
