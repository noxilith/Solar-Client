//! Instance content and files: resource packs, shaders, uploads, the file browser and logs.

use std::{
    fs,
    path::{Component, Path, PathBuf},
    time::UNIX_EPOCH,
};

use anyhow::{Result, anyhow, bail};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde::Serialize;

use crate::{instances, mods};

const MAX_UPLOAD: usize = 300 * 1024 * 1024;

#[derive(Debug, Serialize)]
pub struct Summary {
    pub mods: Vec<mods::InstalledMod>,
    pub resourcepacks: Vec<mods::InstalledMod>,
    pub shaderpacks: Vec<mods::InstalledMod>,
    pub datapacks: Vec<mods::InstalledMod>,
}

#[derive(Debug, Serialize)]
pub struct FileEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: u64,
}

fn game(id: &str) -> Result<PathBuf> {
    let dir = instances::game_dir(id)?;
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn pack_dir(id: &str, kind: &str) -> Result<PathBuf> {
    match kind {
        "mods" | "resourcepacks" | "shaderpacks" => Ok(game(id)?.join(kind)),
        _ => bail!("Unknown content type '{kind}'"),
    }
}

/// A plain file name only: no folders, no hidden files.
fn plain_name(name: &str) -> Result<String> {
    let base = Path::new(name).file_name().and_then(|n| n.to_str()).unwrap_or_default();
    if base.is_empty() || base != name || base.starts_with('.') || name.contains('\\') {
        bail!("Unexpected file name '{name}'");
    }
    Ok(base.to_string())
}

/// A relative path inside the game folder. Rejects `..`, absolute paths and symlink escapes.
fn inside(id: &str, rel: &str) -> Result<PathBuf> {
    let root = game(id)?.canonicalize()?;
    let mut path = root.clone();
    for comp in Path::new(rel).components() {
        match comp {
            Component::Normal(c) => path.push(c),
            Component::CurDir => {}
            _ => bail!("Invalid path"),
        }
    }
    if path.exists() {
        let real = path.canonicalize()?;
        if !real.starts_with(&root) {
            bail!("Invalid path");
        }
        return Ok(real);
    }
    Ok(path)
}

pub fn list(id: &str) -> Result<Summary> {
    let t = |k: &str| mods::Target::new(k, None);
    Ok(Summary {
        mods: mods::installed(id, &t("mods")?)?,
        resourcepacks: mods::installed(id, &t("resourcepacks")?)?,
        shaderpacks: mods::installed(id, &t("shaderpacks")?)?,
        datapacks: mods::installed(id, &t("datapacks")?)?,
    })
}

pub fn add(id: &str, kind: &str, file_name: &str, data_b64: &str) -> Result<()> {
    let name = plain_name(file_name)?;
    let lower = name.to_lowercase();
    let ok = match kind {
        "mods" => lower.ends_with(".jar"),
        _ => lower.ends_with(".zip"),
    };
    if !ok {
        bail!("{} must be a {} file", if kind == "mods" { "Mods" } else { "Packs" }, if kind == "mods" { ".jar" } else { ".zip" });
    }
    let bytes = B64.decode(data_b64).map_err(|_| anyhow!("The file could not be read"))?;
    if bytes.len() > MAX_UPLOAD {
        bail!("That file is too large");
    }
    let dir = pack_dir(id, kind)?;
    fs::create_dir_all(&dir)?;
    fs::write(dir.join(name), bytes)?;
    Ok(())
}

pub fn remove(id: &str, kind: &str, world: Option<&str>, file_name: &str) -> Result<()> {
    mods::remove(id, &mods::Target::new(kind, world)?, file_name)
}

pub fn files(id: &str, rel: &str) -> Result<Vec<FileEntry>> {
    let dir = inside(id, rel)?;
    if !dir.is_dir() {
        return Ok(vec![]);
    }
    let mut out: Vec<FileEntry> = fs::read_dir(dir)?
        .flatten()
        .map(|e| {
            let meta = e.metadata().ok();
            FileEntry {
                name: e.file_name().to_string_lossy().to_string(),
                is_dir: meta.as_ref().map(|m| m.is_dir()).unwrap_or(false),
                size: meta.as_ref().map(|m| if m.is_dir() { 0 } else { m.len() }).unwrap_or(0),
                modified: meta
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0),
            }
        })
        .collect();
    out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(out)
}

/// The end of the game's `latest.log` (up to 300 KB).
pub fn read_log(id: &str) -> Result<String> {
    let path = game(id)?.join("logs").join("latest.log");
    let Ok(bytes) = fs::read(&path) else {
        return Ok(String::new());
    };
    let start = bytes.len().saturating_sub(300 * 1024);
    Ok(String::from_utf8_lossy(&bytes[start..]).to_string())
}

pub fn open_folder(id: &str, rel: &str) -> Result<()> {
    let dir = inside(id, rel)?;
    fs::create_dir_all(&dir)?;
    open::that(dir)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_paths_are_checked() {
        assert!(plain_name("pack.zip").is_ok());
        assert!(plain_name("../pack.zip").is_err());
        assert!(plain_name("a/b.zip").is_err());
        assert!(plain_name(".hidden").is_err());
    }

    #[test]
    #[ignore = "touches the real data dir"]
    fn content_roundtrip() {
        let inst = instances::create("Content Test", "1.21.4", "https://x.test/a.json", "vanilla", None).unwrap();
        let res = (|| -> Result<()> {
            let data = B64.encode(b"PK-not-really-a-zip");
            add(&inst.id, "resourcepacks", "faithful.zip", &data)?;
            assert!(add(&inst.id, "resourcepacks", "evil.exe", &data).is_err());
            assert!(add(&inst.id, "mods", "../x.jar", &data).is_err());
            add(&inst.id, "mods", "hand.jar", &data)?;
            let s = list(&inst.id)?;
            assert_eq!(s.resourcepacks.len(), 1);
            assert!(s.mods.iter().any(|m| m.file_name == "hand.jar"));
            assert!(files(&inst.id, "")?.iter().any(|f| f.name == "resourcepacks" && f.is_dir));
            assert!(files(&inst.id, "../..").is_err());
            remove(&inst.id, "resourcepacks", None, "faithful.zip")?;
            remove(&inst.id, "mods", None, "hand.jar")?;
            assert!(list(&inst.id)?.resourcepacks.is_empty());
            Ok(())
        })();
        instances::delete(&inst.id).unwrap();
        res.unwrap();
    }
}
