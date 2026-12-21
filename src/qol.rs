//! Quality-of-life tools per instance: crash/log viewer and sharing, worlds with backups,
//! screenshots, and Java detection.

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use anyhow::{Context, Result, anyhow, bail};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde::Serialize;

use crate::instances;

fn game(id: &str) -> Result<PathBuf> {
    Ok(instances::game_dir(id)?)
}

fn plain(name: &str) -> Result<String> {
    let base = Path::new(name).file_name().and_then(|n| n.to_str()).unwrap_or_default();
    if base.is_empty() || base != name || base.starts_with('.') || name.contains('\\') {
        bail!("Unexpected name '{name}'");
    }
    Ok(base.to_string())
}

fn modified(p: &Path) -> u64 {
    fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

fn dir_size(p: &Path) -> u64 {
    fs::read_dir(p)
        .map(|rd| {
            rd.flatten()
                .map(|e| match e.metadata() {
                    Ok(m) if m.is_dir() => dir_size(&e.path()),
                    Ok(m) => m.len(),
                    Err(_) => 0,
                })
                .sum()
        })
        .unwrap_or(0)
}

// ------------------------------------------------------------------- logs

#[derive(Debug, Serialize)]
pub struct LogFile {
    /// Path relative to the game folder, e.g. `crash-reports/crash-2026.txt`.
    pub path: String,
    pub label: String,
    pub modified: u64,
    pub crash: bool,
}

pub fn logs(id: &str) -> Result<Vec<LogFile>> {
    let g = game(id)?;
    let mut out = Vec::new();
    if g.join("logs/latest.log").is_file() {
        out.push(LogFile { path: "logs/latest.log".into(), label: "Latest log".into(), modified: modified(&g.join("logs/latest.log")), crash: false });
    }
    let mut crashes: Vec<LogFile> = fs::read_dir(g.join("crash-reports"))
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".txt"))
                .map(|e| LogFile {
                    path: format!("crash-reports/{}", e.file_name().to_string_lossy()),
                    label: format!("Crash: {}", e.file_name().to_string_lossy().trim_end_matches(".txt")),
                    modified: modified(&e.path()),
                    crash: true,
                })
                .collect()
        })
        .unwrap_or_default();
    crashes.sort_by(|a, b| b.modified.cmp(&a.modified));
    out.extend(crashes);
    Ok(out)
}

fn log_path(id: &str, rel: &str) -> Result<PathBuf> {
    let g = game(id)?;
    match rel.split_once('/') {
        Some(("logs", "latest.log")) => Ok(g.join("logs/latest.log")),
        Some(("crash-reports", name)) => Ok(g.join("crash-reports").join(plain(name)?)),
        _ => bail!("Unknown log"),
    }
}

pub fn read_log(id: &str, rel: &str) -> Result<String> {
    let p = log_path(id, rel)?;
    let mut f = fs::File::open(&p).with_context(|| "That log does not exist yet")?;
    let len = f.metadata()?.len();
    let max = 200_000;
    if len > max {
        use std::io::Seek;
        f.seek(std::io::SeekFrom::End(-(max as i64)))?;
    }
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// Uploads a log to mclo.gs (a public paste service for Minecraft logs) and returns its link.
pub fn share_log(id: &str, rel: &str) -> Result<String> {
    let text = read_log(id, rel)?;
    let body = format!("content={}", crate::auth::enc(&text));
    let mut resp = ureq::post("https://api.mclo.gs/1/log")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(body)
        .context("uploading to mclo.gs")?;
    let v: serde_json::Value = resp.body_mut().read_json()?;
    match (v["success"].as_bool(), v["url"].as_str()) {
        (Some(true), Some(url)) if url.starts_with("https://") => Ok(url.to_string()),
        _ => bail!("mclo.gs refused the upload: {}", v["error"].as_str().unwrap_or("unknown error")),
    }
}

// ----------------------------------------------------------------- worlds

#[derive(Debug, Serialize)]
pub struct World {
    pub name: String,
    pub size: u64,
    pub modified: u64,
}

#[derive(Debug, Serialize)]
pub struct Backup {
    pub file: String,
    pub world: String,
    pub size: u64,
    pub modified: u64,
}

#[derive(Debug, Serialize)]
pub struct Worlds {
    pub worlds: Vec<World>,
    pub backups: Vec<Backup>,
}

fn backups_dir(id: &str) -> Result<PathBuf> {
    Ok(instances::dir(id)?.join("backups"))
}

pub fn worlds(id: &str) -> Result<Worlds> {
    let saves = game(id)?.join("saves");
    let mut worlds: Vec<World> = fs::read_dir(&saves)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().is_dir())
                .map(|e| World {
                    name: e.file_name().to_string_lossy().to_string(),
                    size: dir_size(&e.path()),
                    modified: modified(&e.path().join("level.dat")).max(modified(&e.path())),
                })
                .collect()
        })
        .unwrap_or_default();
    worlds.sort_by(|a, b| b.modified.cmp(&a.modified));
    let mut backups: Vec<Backup> = fs::read_dir(backups_dir(id)?)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".zip"))
                .map(|e| {
                    let file = e.file_name().to_string_lossy().to_string();
                    let world = file.rsplit_once("__").map(|(w, _)| w.to_string()).unwrap_or_else(|| file.clone());
                    Backup { world, size: e.metadata().map(|m| m.len()).unwrap_or(0), modified: modified(&e.path()), file }
                })
                .collect()
        })
        .unwrap_or_default();
    backups.sort_by(|a, b| b.modified.cmp(&a.modified));
    Ok(Worlds { worlds, backups })
}

fn world_dir(id: &str, world: &str) -> Result<PathBuf> {
    let w = game(id)?.join("saves").join(plain(world)?);
    if !w.is_dir() {
        bail!("World '{world}' does not exist");
    }
    Ok(w)
}

fn zip_dir(dir: &Path, dest: &Path) -> Result<()> {
    fn walk(zip: &mut zip::ZipWriter<fs::File>, o: zip::write::SimpleFileOptions, base: &Path, cur: &Path) -> Result<()> {
        for e in fs::read_dir(cur)? {
            let e = e?;
            let path = e.path();
            let rel = path.strip_prefix(base)?.to_string_lossy().replace('\\', "/");
            if e.file_type()?.is_dir() {
                zip.add_directory(format!("{rel}/"), o)?;
                walk(zip, o, base, &path)?;
            } else if e.file_type()?.is_file() {
                if rel == "session.lock" {
                    continue;
                }
                zip.start_file(rel, o)?;
                zip.write_all(&fs::read(&path)?)?;
            }
        }
        Ok(())
    }
    let mut zip = zip::ZipWriter::new(fs::File::create(dest)?);
    let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    walk(&mut zip, o, dir, dir)?;
    zip.finish()?;
    Ok(())
}

pub fn backup_world(id: &str, world: &str) -> Result<String> {
    let src = world_dir(id, world)?;
    let dir = backups_dir(id)?;
    fs::create_dir_all(&dir)?;
    let stamp = std::time::SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let file = format!("{}__{stamp}.zip", plain(world)?);
    zip_dir(&src, &dir.join(&file))?;
    Ok(file)
}

/// Restores into a new world folder so the current world is never overwritten.
pub fn restore_backup(id: &str, file: &str) -> Result<String> {
    let file = plain(file)?;
    let zip_path = backups_dir(id)?.join(&file);
    let world = file.rsplit_once("__").map(|(w, _)| w).unwrap_or("World");
    let saves = game(id)?.join("saves");
    let mut name = format!("{world} (restored)");
    let mut n = 2;
    while saves.join(&name).exists() {
        name = format!("{world} (restored {n})");
        n += 1;
    }
    let target = saves.join(&name);
    let mut archive = zip::ZipArchive::new(fs::File::open(&zip_path)?)?;
    for i in 0..archive.len() {
        let mut f = archive.by_index(i)?;
        let Some(rel) = f.enclosed_name() else { continue };
        let out = target.join(rel);
        if f.is_dir() {
            fs::create_dir_all(&out)?;
        } else {
            fs::create_dir_all(out.parent().unwrap())?;
            std::io::copy(&mut f, &mut fs::File::create(&out)?)?;
        }
    }
    Ok(name)
}

/// Backs up every world of an instance (used before a version change). Returns how many.
pub fn backup_all(id: &str) -> Result<usize> {
    let names: Vec<String> = worlds(id)?.worlds.into_iter().map(|w| w.name).collect();
    for n in &names {
        backup_world(id, n)?;
    }
    Ok(names.len())
}

pub fn delete_world(id: &str, world: &str) -> Result<()> {
    fs::remove_dir_all(world_dir(id, world)?)?;
    Ok(())
}

pub fn delete_backup(id: &str, file: &str) -> Result<()> {
    let p = backups_dir(id)?.join(plain(file)?);
    if p.exists() {
        fs::remove_file(p)?;
    }
    Ok(())
}

// ------------------------------------------------------------- screenshots

#[derive(Debug, Serialize)]
pub struct Shot {
    pub name: String,
    pub modified: u64,
    pub size: u64,
}

pub fn screenshots(id: &str) -> Result<Vec<Shot>> {
    let mut out: Vec<Shot> = fs::read_dir(game(id)?.join("screenshots"))
        .map(|rd| {
            rd.flatten()
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().to_lowercase();
                    n.ends_with(".png") || n.ends_with(".jpg") || n.ends_with(".jpeg")
                })
                .map(|e| Shot { name: e.file_name().to_string_lossy().to_string(), modified: modified(&e.path()), size: e.metadata().map(|m| m.len()).unwrap_or(0) })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out.truncate(300);
    Ok(out)
}

fn shot_path(id: &str, name: &str) -> Result<PathBuf> {
    let p = game(id)?.join("screenshots").join(plain(name)?);
    if !p.is_file() {
        bail!("Screenshot not found");
    }
    Ok(p)
}

/// `data:` URL so the page can show it without file access.
pub fn screenshot_data(id: &str, name: &str) -> Result<String> {
    let p = shot_path(id, name)?;
    let bytes = fs::read(&p)?;
    if bytes.len() > 30 * 1024 * 1024 {
        bail!("Screenshot is too large to preview");
    }
    let mime = if name.to_lowercase().ends_with(".png") { "image/png" } else { "image/jpeg" };
    Ok(format!("data:{mime};base64,{}", B64.encode(bytes)))
}

pub fn screenshot_open(id: &str, name: &str) -> Result<()> {
    open::that_detached(shot_path(id, name)?).map_err(|e| anyhow!("Could not open it: {e}"))
}

pub fn screenshot_delete(id: &str, name: &str) -> Result<()> {
    fs::remove_file(shot_path(id, name)?)?;
    Ok(())
}

// -------------------------------------------------------------------- java

#[derive(Debug, Serialize)]
pub struct JavaInstall {
    pub path: String,
    pub label: String,
}

/// Java installs found in the usual places, with their version.
pub fn detect_java() -> Vec<JavaInstall> {
    use crate::launcher::JAVA_EXE;
    let exe = format!("bin/{JAVA_EXE}");
    let mut cands: Vec<PathBuf> = Vec::new();
    if let Ok(h) = std::env::var("JAVA_HOME") {
        cands.push(PathBuf::from(h).join(&exe));
    }
    let mut roots: Vec<PathBuf> = ["/usr/lib/jvm", "/usr/lib64/jvm", "/opt/java", "/opt/jdk"].iter().map(PathBuf::from).collect();
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Ok(base) = std::env::var(var) {
                let base = PathBuf::from(base);
                for vendor in ["Java", "Eclipse Adoptium", "Microsoft", "Zulu", "BellSoft", "Amazon Corretto", "Semeru", "Programs/Eclipse Adoptium"] {
                    roots.push(base.join(vendor));
                }
            }
        }
    }
    for root in roots {
        if let Ok(rd) = fs::read_dir(root) {
            cands.extend(rd.flatten().map(|e| e.path().join(&exe)));
        }
    }
    if let Some(home) = dirs::home_dir() {
        for root in [".sdkman/candidates/java", ".jdks", ".local/share/jdks", ".asdf/installs/java"] {
            if let Ok(rd) = fs::read_dir(home.join(root)) {
                cands.extend(rd.flatten().map(|e| e.path().join(&exe)));
            }
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        cands.extend(std::env::split_paths(&path).map(|p| p.join(JAVA_EXE)));
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for c in cands {
        let Ok(real) = c.canonicalize() else { continue };
        if !real.is_file() || !seen.insert(real.clone()) {
            continue;
        }
        let mut cmd = std::process::Command::new(&c);
        crate::launcher::no_console(&mut cmd);
        let version = cmd
            .arg("-version")
            .output()
            .ok()
            .and_then(|o| String::from_utf8_lossy(&o.stderr).lines().next().map(String::from))
            .and_then(|l| l.split('"').nth(1).map(String::from));
        let Some(v) = version else { continue };
        out.push(JavaInstall { path: c.to_string_lossy().to_string(), label: format!("Java {v}") });
    }
    out
}
