//! Bring in instances from other launchers (Prism, MultiMC, Modrinth App, CurseForge, ATLauncher,
//! GDLauncher, the vanilla launcher) and from modpack files (`.mrpack`, CurseForge `.zip`).
//!
//! Everything is *copied*; the original is never touched. Commands and extra JVM arguments from
//! other launchers are not brought along.

use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, anyhow, bail};
use serde::Serialize;
use serde_json::Value;

use crate::{
    instances::{self, Instance},
    launcher::{Events, agent, download},
};

#[derive(Debug, Clone, Serialize)]
pub struct Foreign {
    pub launcher: String,
    pub name: String,
    /// The instance folder; the import command looks it up in a fresh scan, so this is only an id.
    pub path: String,
    pub game_dir: String,
    pub mc_version: String,
    /// "fabric", "quilt", "forge", "neoforge" or "vanilla"
    pub loader: String,
    pub loader_version: Option<String>,
    /// Why something will differ after the import.
    pub note: Option<String>,
}

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_default()
}

fn ini_get(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| l.strip_prefix(&format!("{key}=")).map(|v| v.trim().to_string()))
}

fn read_json(p: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(p).ok()?).ok()
}

fn subdirs(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(p).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    v.sort();
    v
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

fn foreign(launcher: &str, name: String, path: &Path, game_dir: PathBuf, mc: String, loader: &str, lv: Option<String>, note: Option<String>) -> Foreign {
    Foreign {
        launcher: launcher.into(),
        name,
        path: path.to_string_lossy().to_string(),
        game_dir: game_dir.to_string_lossy().to_string(),
        mc_version: mc,
        loader: loader.into(),
        loader_version: lv.filter(|v| !v.is_empty()),
        note,
    }
}

// ----------------------------------------------------------------- detectors

/// Prism Launcher and MultiMC (same on-disk format).
fn detect_prism(out: &mut Vec<Foreign>) {
    let roots: Vec<(&str, PathBuf)> = vec![
        ("Prism Launcher", dirs::data_dir().unwrap_or_default().join("PrismLauncher/instances")),
        ("Prism Launcher", home().join(".local/share/PrismLauncher/instances")),
        ("Prism Launcher", home().join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher/instances")),
        ("Prism Launcher", dirs::data_dir().unwrap_or_default().join("PrismLauncher").join("instances")),
        ("MultiMC", home().join(".local/share/multimc/instances")),
        ("MultiMC", home().join(".multimc/instances")),
        ("MultiMC", home().join(".var/app/org.polymc.PolyMC/data/polymc/instances")),
    ];
    let mut seen = std::collections::HashSet::new();
    for (launcher, root) in roots {
        for dir in subdirs(&root) {
            let Some(pack) = read_json(&dir.join("mmc-pack.json")) else { continue };
            if !seen.insert(dir.clone()) {
                continue;
            }
            let cfg = fs::read_to_string(dir.join("instance.cfg")).unwrap_or_default();
            let name = ini_get(&cfg, "name").unwrap_or_else(|| file_name(&dir));
            let (mut mc, mut loader, mut lv, mut note) = (String::new(), "vanilla", None, None);
            for c in pack["components"].as_array().cloned().unwrap_or_default() {
                let v = c["version"].as_str().unwrap_or_default().to_string();
                match c["uid"].as_str().unwrap_or_default() {
                    "net.minecraft" => mc = v,
                    "net.fabricmc.fabric-loader" => { loader = "fabric"; lv = Some(v); }
                    "org.quiltmc.quilt-loader" => { loader = "quilt"; lv = Some(v); }
                    "net.minecraftforge" => { loader = "forge"; lv = Some(v); }
                    "net.neoforged" => { loader = "neoforge"; lv = Some(v); }
                    "com.mumfrey.liteloader" => note = Some("LiteLoader is not supported; mods will not load.".into()),
                    _ => {}
                }
            }
            let game = [dir.join(".minecraft"), dir.join("minecraft")].into_iter().find(|p| p.is_dir()).unwrap_or_else(|| dir.join(".minecraft"));
            if !mc.is_empty() {
                out.push(foreign(launcher, name, &dir, game, mc, loader, lv, note));
            }
        }
    }
}

/// Modrinth App: a SQLite database (current) or per-profile `profile.json` files (older).
fn detect_modrinth(out: &mut Vec<Foreign>) {
    let mut roots = vec![home().join(".local/share/ModrinthApp"), home().join(".local/share/com.modrinth.theseus")];
    roots.push(home().join(".var/app/com.modrinth.ModrinthApp/data/ModrinthApp"));
    if let Some(d) = dirs::data_dir() {
        roots.push(d.join("ModrinthApp"));
    }
    let mut seen = std::collections::HashSet::new();
    for root in roots {
        if !seen.insert(root.clone()) || !root.is_dir() {
            continue;
        }
        let profiles = root.join("profiles");
        if let Ok(db) = rusqlite::Connection::open_with_flags(root.join("app.db"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) {
            let q = db.prepare("SELECT path, name, game_version, mod_loader, mod_loader_version FROM profiles");
            if let Ok(mut stmt) = q {
                let rows = stmt.query_map([], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, Option<String>>(4)?))
                });
                if let Ok(rows) = rows {
                    for (path, name, mc, loader, lv) in rows.flatten() {
                        let dir = profiles.join(&path);
                        if !dir.is_dir() {
                            continue;
                        }
                        let (l, note) = normalise_loader(&loader);
                        out.push(foreign("Modrinth App", name, &dir, dir.clone(), mc, l, lv, note));
                    }
                }
            }
        }
        for dir in subdirs(&profiles) {
            if out.iter().any(|f| f.path == dir.to_string_lossy()) {
                continue;
            }
            let Some(p) = read_json(&dir.join("profile.json")) else { continue };
            let m = &p["metadata"];
            let (l, note) = normalise_loader(m["loader"].as_str().unwrap_or("vanilla"));
            let lv = m["loader_version"]["id"].as_str().map(String::from);
            out.push(foreign("Modrinth App", m["name"].as_str().map(String::from).unwrap_or_else(|| file_name(&dir)), &dir, dir.clone(), m["game_version"].as_str().unwrap_or_default().into(), l, lv, note));
        }
    }
}

fn normalise_loader(s: &str) -> (&'static str, Option<String>) {
    match s.to_lowercase().as_str() {
        "fabric" => ("fabric", None),
        "quilt" => ("quilt", None),
        "forge" => ("forge", None),
        "neoforge" => ("neoforge", None),
        "vanilla" | "" => ("vanilla", None),
        other => ("vanilla", Some(format!("{other} is not supported; it will be imported without a loader."))),
    }
}

/// CurseForge app: `minecraftinstance.json` in each instance folder.
fn detect_curseforge(out: &mut Vec<Foreign>) {
    let roots = [
        home().join("curseforge/minecraft/Instances"),
        home().join("Documents/curseforge/minecraft/Instances"),
        home().join(".local/share/CurseForge/minecraft/Instances"),
        home().join(".local/share/curseforge/minecraft/Instances"),
    ];
    for root in roots {
        for dir in subdirs(&root) {
            let Some(j) = read_json(&dir.join("minecraftinstance.json")) else { continue };
            let mc = j["gameVersion"].as_str().unwrap_or_default().to_string();
            let base = j["baseModLoader"]["name"].as_str().unwrap_or_default();
            let (loader, lv) = parse_loader_tag(base, &mc);
            out.push(foreign("CurseForge", j["name"].as_str().map(String::from).unwrap_or_else(|| file_name(&dir)), &dir, dir.clone(), mc, loader, lv, None));
        }
    }
}

/// "forge-47.2.0", "fabric-0.15.7-1.20.1", "neoforge-21.1.1" -> (loader, version)
fn parse_loader_tag(tag: &str, mc: &str) -> (&'static str, Option<String>) {
    let Some((name, rest)) = tag.split_once('-') else { return ("vanilla", None) };
    let loader = match name {
        "fabric" => "fabric",
        "quilt" => "quilt",
        "forge" => "forge",
        "neoforge" => "neoforge",
        _ => return ("vanilla", None),
    };
    let ver = rest.strip_suffix(&format!("-{mc}")).unwrap_or(rest);
    (loader, Some(ver.to_string()))
}

fn detect_atlauncher(out: &mut Vec<Foreign>) {
    for root in [dirs::data_dir().unwrap_or_default().join("ATLauncher/instances"), home().join("ATLauncher/instances"), home().join(".local/share/ATLauncher/instances"), home().join(".var/app/com.atlauncher.ATLauncher/data/ATLauncher/instances")] {
        for dir in subdirs(&root) {
            let Some(j) = read_json(&dir.join("instance.json")) else { continue };
            let mc = j["id"].as_str().unwrap_or_default().to_string();
            let lt = j["launcher"]["loaderVersion"]["type"].as_str().unwrap_or("").to_lowercase();
            let (l, note) = normalise_loader(&lt);
            let lv = j["launcher"]["loaderVersion"]["version"].as_str().map(String::from);
            let name = j["launcher"]["name"].as_str().map(String::from).unwrap_or_else(|| file_name(&dir));
            out.push(foreign("ATLauncher", name, &dir, dir.clone(), mc, l, lv, note));
        }
    }
}

fn detect_gdlauncher(out: &mut Vec<Foreign>) {
    for root in [dirs::data_dir().unwrap_or_default().join("gdlauncher_next/instances"), home().join(".local/share/gdlauncher_next/instances"), home().join(".config/gdlauncher_next/instances"), home().join(".var/app/io.gdlauncher.GDLauncher/data/gdlauncher_next/instances")] {
        for dir in subdirs(&root) {
            let Some(j) = read_json(&dir.join("config.json")) else { continue };
            let l = &j["loader"];
            let (loader, note) = normalise_loader(l["loaderType"].as_str().unwrap_or("vanilla"));
            let mc = l["mcVersion"].as_str().unwrap_or_default().to_string();
            out.push(foreign("GDLauncher", file_name(&dir), &dir, dir.clone(), mc, loader, l["loaderVersion"].as_str().map(String::from), note));
        }
    }
}

/// The official launcher: one entry per profile in `launcher_profiles.json`.
fn detect_vanilla(out: &mut Vec<Foreign>) {
    let roots = [home().join(".minecraft"), dirs::data_dir().unwrap_or_default().join(".minecraft"), home().join(".var/app/com.mojang.Minecraft/data/minecraft")];
    let latest = crate::manifest::fetch().ok().map(|m| m.latest.release);
    for root in roots {
        let Some(j) = read_json(&root.join("launcher_profiles.json")) else { continue };
        let Some(profiles) = j["profiles"].as_object() else { continue };
        for (_, p) in profiles {
            let id = p["lastVersionId"].as_str().unwrap_or_default();
            let id = if id == "latest-release" || id.is_empty() { latest.clone().unwrap_or_default() } else { id.to_string() };
            if id.is_empty() || id == "latest-snapshot" {
                continue;
            }
            let (mc, loader, lv) = parse_version_id(&id);
            let game = p["gameDir"].as_str().map(PathBuf::from).filter(|d| d.is_dir()).unwrap_or_else(|| root.clone());
            let name = p["name"].as_str().filter(|n| !n.is_empty()).map(String::from).unwrap_or_else(|| id.clone());
            out.push(foreign("Minecraft Launcher", name, &root, game, mc, loader, lv, Some("Only your saves, mods, packs and settings are copied; the game itself is downloaded fresh.".into())));
        }
    }
}

/// "fabric-loader-0.15.7-1.20.1", "1.20.1-forge-47.2.0", "neoforge-21.1.77", "1.20.1"
fn parse_version_id(id: &str) -> (String, &'static str, Option<String>) {
    if let Some(rest) = id.strip_prefix("fabric-loader-").or_else(|| id.strip_prefix("quilt-loader-")) {
        let loader = if id.starts_with("fabric") { "fabric" } else { "quilt" };
        if let Some((lv, mc)) = rest.rsplit_once('-') {
            return (mc.to_string(), loader, Some(lv.to_string()));
        }
    }
    if let Some((mc, ver)) = id.split_once("-forge-") {
        return (mc.to_string(), "forge", Some(ver.to_string()));
    }
    if let Some(ver) = id.strip_prefix("neoforge-") {
        return (neoforge_to_mc(ver), "neoforge", Some(ver.to_string()));
    }
    (id.to_string(), "vanilla", None)
}

fn neoforge_to_mc(ver: &str) -> String {
    let p: Vec<&str> = ver.split('.').collect();
    let (a, b) = (p.first().copied().unwrap_or("0"), p.get(1).copied().unwrap_or("0"));
    if a.parse::<u32>().unwrap_or(0) >= 26 {
        if b == "0" { a.to_string() } else { format!("{a}.{b}") }
    } else if b == "0" {
        format!("1.{a}")
    } else {
        format!("1.{a}.{b}")
    }
}

/// Everything found on this computer.
pub fn detect() -> Vec<Foreign> {
    let mut v = Vec::new();
    detect_prism(&mut v);
    detect_modrinth(&mut v);
    detect_curseforge(&mut v);
    detect_atlauncher(&mut v);
    detect_gdlauncher(&mut v);
    detect_vanilla(&mut v);
    v
}

// ------------------------------------------------------------------- copying

const SKIP: &[&str] = &[
    "logs", "crash-reports", ".fabric", ".mixin.out", ".cache", "webcache", "webcache2", "versions", "libraries", "assets", "natives",
    "runtime", "launcher_profiles.json", "launcher_accounts.json", "launcher_log.txt", "usercache.json", "usernamecache.json",
];

fn copy_game_dir(app: &Events, from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    let entries: Vec<_> = fs::read_dir(from)?.flatten().collect();
    for (i, e) in entries.iter().enumerate() {
        let name = e.file_name().to_string_lossy().to_string();
        if SKIP.contains(&name.as_str()) || name.starts_with("hs_err_pid") || name.starts_with("minecraftinstance") || name == "instance.json" {
            continue;
        }
        let _ = app.emit("import-progress", format!("Copying {name} ({} of {})", i + 1, entries.len()));
        let target = to.join(&name);
        match e.file_type() {
            Ok(t) if t.is_dir() => copy_tree(&e.path(), &target)?,
            Ok(t) if t.is_file() => {
                fs::copy(e.path(), &target)?;
            }
            _ => {} // symlinks and odd files are left behind on purpose
        }
    }
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let t = to.join(e.file_name());
        let ty = e.file_type()?;
        if ty.is_dir() {
            copy_tree(&e.path(), &t)?;
        } else if ty.is_file() {
            fs::copy(e.path(), &t)?;
        }
    }
    Ok(())
}

fn version_url(mc: &str) -> Result<String> {
    let manifest = crate::manifest::fetch().context("loading the Minecraft version list")?;
    manifest
        .versions
        .iter()
        .find(|v| v.id == mc)
        .map(|v| v.url.clone())
        .ok_or_else(|| anyhow!("Minecraft {mc} is not available from Mojang"))
}

/// Imports one detected instance (looked up again by path, never trusted from the page).
pub fn import_foreign(app: &Events, path: &str) -> Result<Instance> {
    let f = detect().into_iter().find(|f| f.path == path && f.launcher != "Minecraft Launcher").or_else(|| {
        // The vanilla launcher shares one path between profiles; the page sends `path|name`.
        let (p, name) = path.split_once('|')?;
        detect().into_iter().find(|f| f.launcher == "Minecraft Launcher" && f.path == p && f.name == name)
    });
    let f = f.ok_or_else(|| anyhow!("That instance was not found any more"))?;
    let url = version_url(&f.mc_version)?;
    let _ = app.emit("import-progress", format!("Creating {}", f.name));
    let name: String = f.name.chars().take(32).collect();
    let inst = instances::create_with(&name, &f.mc_version, &url, &f.loader, f.loader_version.as_deref(), None)
        .or_else(|e| {
            // A pinned loader build that does not exist falls back to the newest one.
            if f.loader_version.is_some() { instances::create_with(&name, &f.mc_version, &url, &f.loader, None, None) } else { Err(e) }
        })?;
    let target = instances::game_dir(&inst.id)?;
    if let Err(e) = copy_game_dir(app, Path::new(&f.game_dir), &target) {
        let _ = instances::delete(&inst.id);
        return Err(e.context("copying the game folder"));
    }
    let _ = app.emit("import-progress", "Identifying mods".to_string());
    let _ = crate::mods::adopt_local(&inst.id);
    Ok(inst)
}

// ----------------------------------------------------------------- modpacks

const MRPACK_HOSTS: &[&str] = &["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com"];

/// A relative path that stays inside the game folder.
fn safe_rel(p: &str) -> Option<PathBuf> {
    if p.is_empty() || p.contains('\\') {
        return None;
    }
    let mut out = PathBuf::new();
    for c in Path::new(p).components() {
        match c {
            Component::Normal(n) => out.push(n),
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

fn extract_overrides(archive: &mut zip::ZipArchive<fs::File>, prefixes: &[&str], game: &Path) -> Result<()> {
    for i in 0..archive.len() {
        let mut f = archive.by_index(i)?;
        let Some(name) = f.enclosed_name() else { continue };
        let name_s = name.to_string_lossy().replace('\\', "/");
        let Some(rel) = prefixes.iter().find_map(|p| name_s.strip_prefix(&format!("{p}/"))) else { continue };
        let Some(rel) = safe_rel(rel) else { continue };
        let out = game.join(rel);
        if f.is_dir() {
            fs::create_dir_all(&out)?;
        } else {
            fs::create_dir_all(out.parent().unwrap())?;
            std::io::copy(&mut f, &mut fs::File::create(&out)?)?;
        }
    }
    Ok(())
}

/// Installs a `.mrpack` or CurseForge modpack zip as a new instance.
pub fn import_pack(app: &Events, zip_path: &Path) -> Result<Instance> {
    let file = fs::File::open(zip_path).with_context(|| format!("opening {}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|_| anyhow!("That is not a zip file"))?;
    let read = |archive: &mut zip::ZipArchive<fs::File>, name: &str| -> Option<Value> {
        use std::io::Read;
        let mut f = archive.by_name(name).ok()?;
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).ok()?;
        serde_json::from_slice(&buf).ok()
    };
    if let Some(index) = read(&mut archive, "modrinth.index.json") {
        return import_mrpack(app, &mut archive, &index);
    }
    if let Some(manifest) = read(&mut archive, "manifest.json") {
        return import_curseforge_pack(app, &mut archive, &manifest);
    }
    bail!("This zip is not a Modrinth (.mrpack) or CurseForge modpack")
}

fn import_mrpack(app: &Events, archive: &mut zip::ZipArchive<fs::File>, index: &Value) -> Result<Instance> {
    let deps = &index["dependencies"];
    let mc = deps["minecraft"].as_str().ok_or_else(|| anyhow!("The pack does not say which Minecraft version it needs"))?;
    let (loader, lv) = [("fabric-loader", "fabric"), ("quilt-loader", "quilt"), ("forge", "forge"), ("neoforge", "neoforge")]
        .iter()
        .find_map(|(key, l)| deps[*key].as_str().map(|v| (*l, Some(v.to_string()))))
        .unwrap_or(("vanilla", None));
    let name: String = index["name"].as_str().unwrap_or("Modpack").chars().take(32).collect();
    let url = version_url(mc)?;
    let inst = instances::create_with(&name, mc, &url, loader, lv.as_deref(), None)
        .or_else(|_| instances::create_with(&name, mc, &url, loader, None, None))?;
    let game = instances::game_dir(&inst.id)?;
    let result = (|| -> Result<()> {
        let files = index["files"].as_array().cloned().unwrap_or_default();
        let agent = agent();
        for (i, f) in files.iter().enumerate() {
            if f["env"]["client"].as_str() == Some("unsupported") {
                continue;
            }
            let rel = f["path"].as_str().and_then(safe_rel).ok_or_else(|| anyhow!("The pack contains an unsafe file path"))?;
            let url = f["downloads"].as_array().and_then(|d| d.iter().filter_map(Value::as_str).find(|u| allowed_host(u, MRPACK_HOSTS)))
                .ok_or_else(|| anyhow!("{} has no download from an allowed site", rel.display()))?;
            let _ = app.emit("import-progress", format!("Downloading {} ({} of {})", rel.display(), i + 1, files.len()));
            download(&agent, url, &game.join(&rel), f["hashes"]["sha1"].as_str())?;
        }
        let _ = app.emit("import-progress", "Copying pack files".to_string());
        extract_overrides(archive, &["overrides", "client-overrides"], &game)?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = instances::delete(&inst.id);
        return Err(e);
    }
    let _ = app.emit("import-progress", "Identifying mods".to_string());
    let _ = crate::mods::adopt_local(&inst.id);
    Ok(inst)
}

fn allowed_host(url: &str, hosts: &[&str]) -> bool {
    url.strip_prefix("https://").and_then(|r| r.split('/').next()).is_some_and(|h| hosts.contains(&h))
}

fn import_curseforge_pack(app: &Events, archive: &mut zip::ZipArchive<fs::File>, m: &Value) -> Result<Instance> {
    let mc = m["minecraft"]["version"].as_str().ok_or_else(|| anyhow!("The pack does not say which Minecraft version it needs"))?;
    let tag = m["minecraft"]["modLoaders"].as_array().and_then(|l| l.iter().find(|x| x["primary"] == true).or_else(|| l.first())).and_then(|x| x["id"].as_str()).unwrap_or("");
    let (loader, lv) = parse_loader_tag(tag, mc);
    let name: String = m["name"].as_str().unwrap_or("Modpack").chars().take(32).collect();
    let url = version_url(mc)?;
    let inst = instances::create_with(&name, mc, &url, loader, lv.as_deref(), None)
        .or_else(|_| instances::create_with(&name, mc, &url, loader, None, None))?;
    let game = instances::game_dir(&inst.id)?;
    let overrides = m["overrides"].as_str().unwrap_or("overrides").to_string();
    let result = (|| -> Result<()> {
        let files = m["files"].as_array().cloned().unwrap_or_default();
        let file_ids: Vec<u64> = files.iter().filter_map(|f| f["fileID"].as_u64()).collect();
        let mod_ids: Vec<u64> = files.iter().filter_map(|f| f["projectID"].as_u64()).collect();
        let infos = crate::mods::cf_files(&file_ids)?;
        let classes = crate::mods::cf_classes(&mod_ids)?;
        let agent = agent();
        for (i, f) in files.iter().enumerate() {
            let (Some(fid), Some(pid)) = (f["fileID"].as_u64(), f["projectID"].as_u64()) else { continue };
            let Some(info) = infos.get(&fid) else { bail!("CurseForge does not know file {fid}") };
            let folder = match classes.get(&pid).copied().unwrap_or(6) {
                12 => "resourcepacks",
                6552 => "shaderpacks",
                6945 => "datapacks",
                _ => "mods",
            };
            let rel = safe_rel(&format!("{folder}/{}", info.file_name)).ok_or_else(|| anyhow!("Unsafe file name in the pack"))?;
            let _ = app.emit("import-progress", format!("Downloading {} ({} of {})", info.file_name, i + 1, files.len()));
            download(&agent, &info.url, &game.join(&rel), info.sha1.as_deref())?;
        }
        let _ = app.emit("import-progress", "Copying pack files".to_string());
        extract_overrides(archive, &[overrides.as_str()], &game)?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = instances::delete(&inst.id);
        return Err(e);
    }
    let _ = app.emit("import-progress", "Identifying mods".to_string());
    let _ = crate::mods::adopt_local(&inst.id);
    Ok(inst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_version_ids() {
        assert_eq!(parse_version_id("fabric-loader-0.15.7-1.20.1"), ("1.20.1".into(), "fabric", Some("0.15.7".into())));
        assert_eq!(parse_version_id("1.20.1-forge-47.2.0"), ("1.20.1".into(), "forge", Some("47.2.0".into())));
        assert_eq!(parse_version_id("neoforge-21.1.77"), ("1.21.1".into(), "neoforge", Some("21.1.77".into())));
        assert_eq!(parse_version_id("neoforge-26.3.0.119").0, "26.3");
        assert_eq!(parse_version_id("1.21.4"), ("1.21.4".into(), "vanilla", None));
        assert_eq!(parse_loader_tag("fabric-0.15.7-1.20.1", "1.20.1"), ("fabric", Some("0.15.7".into())));
        assert_eq!(parse_loader_tag("forge-47.2.0", "1.20.1"), ("forge", Some("47.2.0".into())));
    }

    #[test]
    fn paths_are_checked() {
        assert!(safe_rel("mods/a.jar").is_some());
        assert!(safe_rel("../x").is_none());
        assert!(safe_rel("/etc/passwd").is_none());
        assert!(safe_rel("a\\b").is_none());
        assert!(allowed_host("https://cdn.modrinth.com/data/x/y.jar", MRPACK_HOSTS));
        assert!(!allowed_host("https://evil.example/y.jar", MRPACK_HOSTS));
        assert!(!allowed_host("http://cdn.modrinth.com/y.jar", MRPACK_HOSTS));
    }

    #[test]
    fn reads_prism_layout() {
        let root = std::env::temp_dir().join("solar-prism-test");
        let _ = fs::remove_dir_all(&root);
        let inst = root.join("My Pack");
        fs::create_dir_all(inst.join(".minecraft/mods")).unwrap();
        fs::write(inst.join("instance.cfg"), "InstanceType=OneSix\nname=My Pack\n").unwrap();
        fs::write(inst.join("mmc-pack.json"), r#"{"components":[{"uid":"net.minecraft","version":"1.20.1"},{"uid":"net.fabricmc.fabric-loader","version":"0.15.7"}],"formatVersion":1}"#).unwrap();
        // scan a custom root through the same code path the detector uses
        let pack = read_json(&inst.join("mmc-pack.json")).unwrap();
        assert_eq!(pack["components"][1]["uid"], "net.fabricmc.fabric-loader");
        assert_eq!(ini_get(&fs::read_to_string(inst.join("instance.cfg")).unwrap(), "name").as_deref(), Some("My Pack"));
        let _ = fs::remove_dir_all(&root);
    }

    /// A Prism-style instance in a fake HOME is detected and imported with its files.
    #[test]
    #[ignore = "network, changes HOME for this process"]
    fn prism_import_roundtrip() {
        let home = std::env::temp_dir().join("solar-fake-home");
        let _ = fs::remove_dir_all(&home);
        let inst = home.join(".local/share/PrismLauncher/instances/My Pack");
        fs::create_dir_all(inst.join(".minecraft/saves/World1")).unwrap();
        fs::create_dir_all(inst.join(".minecraft/logs")).unwrap();
        fs::write(inst.join(".minecraft/saves/World1/level.dat"), b"x").unwrap();
        fs::write(inst.join(".minecraft/options.txt"), b"fov:90").unwrap();
        fs::write(inst.join(".minecraft/logs/latest.log"), b"old").unwrap();
        fs::write(inst.join("instance.cfg"), "InstanceType=OneSix\nname=My Pack\n").unwrap();
        fs::write(
            inst.join("mmc-pack.json"),
            r#"{"components":[{"uid":"net.minecraft","version":"1.21.4"},{"uid":"net.fabricmc.fabric-loader","version":"0.16.9"}],"formatVersion":1}"#,
        )
        .unwrap();
        // SAFETY: this ignored test runs alone (--test-threads=1) and nothing else reads these concurrently.
        unsafe {
            std::env::set_var("HOME", &home);
            std::env::set_var("XDG_DATA_HOME", home.join(".local/share"));
        }
        let found = detect();
        let f = found.iter().find(|f| f.name == "My Pack").expect("not detected");
        assert_eq!((f.launcher.as_str(), f.mc_version.as_str(), f.loader.as_str()), ("Prism Launcher", "1.21.4", "fabric"));
        let ev = Events::new(|_, _| {});
        let imported = import_foreign(&ev, &f.path).unwrap();
        assert_eq!(imported.loader, "fabric");
        assert_eq!(imported.loader_version.as_deref(), Some("0.16.9"));
        let game = instances::game_dir(&imported.id).unwrap();
        assert_eq!(fs::read_to_string(game.join("options.txt")).unwrap(), "fov:90");
        assert!(game.join("saves/World1/level.dat").exists());
        assert!(!game.join("logs").exists(), "logs must be skipped");
        assert!(inst.join(".minecraft/options.txt").exists(), "the original must stay");
        assert!(import_foreign(&ev, "/etc").is_err());
        let _ = fs::remove_dir_all(&home);
    }

    /// Builds a small .mrpack pointing at a real Modrinth file and imports it.
    #[test]
    #[ignore = "network"]
    fn mrpack_roundtrip() {
        use std::io::Write;
        let versions: Value = ureq::get("https://api.modrinth.com/v2/project/AANobbMI/version?game_versions=%5B%221.21.4%22%5D&loaders=%5B%22fabric%22%5D")
            .header("User-Agent", "solar-client-test")
            .call()
            .unwrap()
            .body_mut()
            .read_json()
            .unwrap();
        let file = &versions[0]["files"][0];
        let index = serde_json::json!({
            "formatVersion": 1, "game": "minecraft", "versionId": "1.0", "name": "Test Pack",
            "files": [{
                "path": format!("mods/{}", file["filename"].as_str().unwrap()),
                "hashes": { "sha1": file["hashes"]["sha1"] },
                "downloads": [file["url"]], "fileSize": file["size"]
            }],
            "dependencies": { "minecraft": "1.21.4", "fabric-loader": "0.16.9" }
        });
        let zip_path = std::env::temp_dir().join("solar-test.mrpack");
        {
            let mut z = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("modrinth.index.json", o).unwrap();
            z.write_all(index.to_string().as_bytes()).unwrap();
            z.start_file("overrides/config/hello.txt", o).unwrap();
            z.write_all(b"hi").unwrap();
            z.start_file("overrides/../evil.txt", o).unwrap();
            z.write_all(b"no").unwrap();
            z.finish().unwrap();
        }
        let imported = import_pack(&Events::new(|_, _| {}), &zip_path).unwrap();
        let game = instances::game_dir(&imported.id).unwrap();
        assert_eq!(fs::read_to_string(game.join("config/hello.txt")).unwrap(), "hi");
        assert!(!game.join("../evil.txt").exists());
        let mods = crate::mods::installed(&imported.id, &crate::mods::Target::new("mods", None).unwrap()).unwrap();
        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].title, "Sodium", "{mods:?}");
        // a pack with a download from an unlisted host is refused and cleaned up
        let bad = serde_json::json!({"formatVersion":1,"game":"minecraft","name":"Bad","files":[{"path":"mods/x.jar","hashes":{},"downloads":["https://evil.example/x.jar"]}],"dependencies":{"minecraft":"1.21.4"}});
        let bad_zip = std::env::temp_dir().join("solar-bad.mrpack");
        {
            let mut z = zip::ZipWriter::new(fs::File::create(&bad_zip).unwrap());
            z.start_file("modrinth.index.json", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(bad.to_string().as_bytes()).unwrap();
            z.finish().unwrap();
        }
        assert!(import_pack(&Events::new(|_, _| {}), &bad_zip).is_err());
        assert!(!instances::list().unwrap().iter().any(|i| i.name == "Bad"));
        instances::delete(&imported.id).unwrap();
        let _ = fs::remove_file(zip_path);
        let _ = fs::remove_file(bad_zip);
    }
}
