//! Instances: separate game setups, each with its own version, settings and game directory.

use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};

use crate::launcher::data_root;

/// Per-instance overrides of the global settings. `None` = use the global value.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct InstanceSettings {
    pub fullscreen: Option<bool>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub optimized_jvm: Option<bool>,
    pub jvm_args: Option<String>,
    pub game_args: Option<String>,
    /// Shell command run before the game starts; the launch is cancelled if it fails.
    pub pre_launch: Option<String>,
    /// Shell command run after the game exits.
    pub post_exit: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub version_id: String,
    pub version_url: String,
    /// "fabric", "quilt", "forge", "neoforge" or "vanilla". Instances saved before loaders existed are vanilla.
    #[serde(default = "vanilla")]
    pub loader: String,
    /// Pinned Fabric loader version.
    #[serde(default)]
    pub loader_version: Option<String>,
    /// `None` uses the global memory setting.
    #[serde(default)]
    pub memory_mb: Option<u32>,
    pub created: u64,
    #[serde(default)]
    pub last_played: Option<u64>,
    /// User-made group for the library.
    #[serde(default)]
    pub group: Option<String>,
    /// Java executable for this instance only. `None` uses the global setting.
    #[serde(default)]
    pub java_path: Option<String>,
    /// Total time the game ran, in seconds.
    #[serde(default)]
    pub playtime_secs: u64,
    /// "preset:<name>" for a built-in glyph, "custom" for an uploaded image (`icon.png`), `None` for the default.
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub settings: InstanceSettings,
    /// Uses the one `options.txt` shared by all instances that have this switched on.
    #[serde(default)]
    pub shared_options: bool,
    /// Loads Solar Client's built-in Fabric mod (only takes effect where it is supported).
    #[serde(default = "yes")]
    pub solar_mod: bool,
}

fn yes() -> bool {
    true
}

fn vanilla() -> String {
    "vanilla".into()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn root() -> Result<PathBuf> {
    Ok(data_root()?.join("instances"))
}

fn check_id(id: &str) -> Result<()> {
    let ok = !id.is_empty()
        && id.len() <= 64
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if !ok {
        bail!("invalid instance id");
    }
    Ok(())
}

pub fn dir(id: &str) -> Result<PathBuf> {
    check_id(id)?;
    Ok(root()?.join(id))
}

pub fn game_dir(id: &str) -> Result<PathBuf> {
    check_id(id)?;
    Ok(root()?.join(id).join("game"))
}

fn file(id: &str) -> Result<PathBuf> {
    check_id(id)?;
    Ok(root()?.join(id).join("instance.json"))
}

fn slug(name: &str) -> String {
    let mut s: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { "instance".into() } else { s.chars().take(40).collect() }
}

fn validate(name: &str, memory_mb: Option<u32>) -> Result<String> {
    let name = name.trim().to_string();
    if name.is_empty() || name.chars().count() > 32 {
        bail!("Name must be 1-32 characters");
    }
    if let Some(m) = memory_mb {
        if !(512..=65536).contains(&m) {
            bail!("Memory must be between 512 MB and 64 GB");
        }
    }
    Ok(name)
}

pub fn get(id: &str) -> Result<Instance> {
    let path = file(id)?;
    serde_json::from_slice(&fs::read(&path).with_context(|| format!("instance '{id}' not found"))?)
        .with_context(|| format!("reading {}", path.display()))
}

fn save(inst: &Instance) -> Result<()> {
    let path = file(&inst.id)?;
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(path, serde_json::to_vec_pretty(inst)?)?;
    Ok(())
}

pub fn list() -> Result<Vec<Instance>> {
    let dir = root()?;
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            if let Some(id) = entry.file_name().to_str() {
                if let Ok(inst) = get(id) {
                    out.push(inst);
                }
            }
        }
    }
    out.sort_by(|a, b| {
        b.last_played.unwrap_or(0).cmp(&a.last_played.unwrap_or(0)).then(b.created.cmp(&a.created))
    });
    Ok(out)
}

/// Looks up the loader version to pin. Fabric needs the network once; vanilla needs nothing.
fn resolve_loader(loader: &str, version_id: &str) -> Result<(String, Option<String>)> {
    match loader {
        "vanilla" => Ok(("vanilla".into(), None)),
        l if crate::loaders::ALL.contains(&l) => Ok((l.into(), Some(crate::loaders::latest(l, version_id)?))),
        other => bail!("Unknown loader '{other}'"),
    }
}

pub fn create(
    name: &str,
    version_id: &str,
    version_url: &str,
    loader: &str,
    memory_mb: Option<u32>,
) -> Result<Instance> {
    create_with(name, version_id, version_url, loader, None, memory_mb)
}

/// Like `create`, but keeps a specific loader build (used when importing from other launchers).
pub fn create_with(
    name: &str,
    version_id: &str,
    version_url: &str,
    loader: &str,
    pinned_loader_version: Option<&str>,
    memory_mb: Option<u32>,
) -> Result<Instance> {
    let name = validate(name, memory_mb)?;
    if version_id.is_empty() || !version_url.starts_with("https://") {
        bail!("Pick a version");
    }
    let (loader, loader_version) = match (loader, pinned_loader_version.filter(|v| !v.is_empty())) {
        ("vanilla", _) => ("vanilla".to_string(), None),
        (l, Some(v)) if crate::loaders::ALL.contains(&l) => (l.to_string(), Some(v.to_string())),
        _ => resolve_loader(loader, version_id)?,
    };
    let base = slug(&name);
    let mut id = base.clone();
    let mut n = 2;
    while root()?.join(&id).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    let inst = Instance {
        id,
        name,
        version_id: version_id.into(),
        version_url: version_url.into(),
        loader,
        loader_version,
        memory_mb,
        created: now(),
        last_played: None,
        group: None,
        java_path: None,
        playtime_secs: 0,
        icon: None,
        settings: InstanceSettings::default(),
        shared_options: false,
        solar_mod: true,
    };
    save(&inst)?;
    fs::create_dir_all(game_dir(&inst.id)?)?;
    Ok(inst)
}

pub fn update(
    id: &str,
    name: &str,
    version_id: &str,
    version_url: &str,
    loader: &str,
    memory_mb: Option<u32>,
) -> Result<Instance> {
    let name = validate(name, memory_mb)?;
    let mut inst = get(id)?;
    if version_id.is_empty() || !version_url.starts_with("https://") {
        bail!("Pick a version");
    }
    if loader != inst.loader || version_id != inst.version_id {
        let (l, lv) = resolve_loader(loader, version_id)?;
        inst.loader = l;
        inst.loader_version = lv;
    }
    inst.name = name;
    inst.version_id = version_id.into();
    inst.version_url = version_url.into();
    inst.memory_mb = memory_mb;
    save(&inst)?;
    Ok(inst)
}

pub fn delete(id: &str) -> Result<()> {
    check_id(id)?;
    let dir = root()?.join(id);
    if !dir.exists() {
        return Err(anyhow!("instance '{id}' not found"));
    }
    fs::remove_dir_all(dir)?;
    Ok(())
}

/// Group and Java override. Empty strings clear them.
pub fn set_extras(id: &str, group: &str, java_path: &str, shared_options: bool, solar_mod: bool) -> Result<Instance> {
    let mut inst = get(id)?;
    let group = group.trim();
    if group.chars().count() > 32 {
        bail!("Group names can be at most 32 characters");
    }
    inst.group = (!group.is_empty()).then(|| group.to_string());
    let java = java_path.trim();
    if !java.is_empty() && !PathBuf::from(java).is_file() {
        bail!("Java path does not point to a file: {java}");
    }
    inst.java_path = (!java.is_empty()).then(|| java.to_string());
    inst.shared_options = shared_options;
    inst.solar_mod = solar_mod;
    save(&inst)?;
    Ok(inst)
}

const PRESETS: &[&str] = &["sword", "pick", "flame", "leaf", "bolt", "heart", "star", "ghost", "rocket", "tree"];

/// Picks a built-in glyph, or clears the icon with an empty string.
pub fn set_icon_preset(id: &str, preset: &str) -> Result<Instance> {
    let mut inst = get(id)?;
    if preset.is_empty() {
        inst.icon = None;
    } else if PRESETS.contains(&preset) {
        inst.icon = Some(format!("preset:{preset}"));
    } else {
        bail!("Unknown icon");
    }
    let _ = fs::remove_file(dir(id)?.join("icon.png"));
    save(&inst)?;
    Ok(inst)
}

/// Stores an uploaded PNG as the instance icon.
pub fn set_icon_image(id: &str, png_b64: &str) -> Result<Instance> {
    use base64::{Engine, engine::general_purpose::STANDARD as B64};
    let png = B64.decode(png_b64).map_err(|_| anyhow!("The image could not be read"))?;
    if png.len() > 2 * 1024 * 1024 {
        bail!("That image is too large");
    }
    if png.len() < 8 || &png[..8] != b"\x89PNG\r\n\x1a\n" {
        bail!("Icons must be PNG images");
    }
    let mut inst = get(id)?;
    fs::write(dir(id)?.join("icon.png"), png)?;
    inst.icon = Some("custom".into());
    save(&inst)?;
    Ok(inst)
}

/// id -> `data:` URL for every instance with an uploaded icon.
pub fn custom_icons() -> std::collections::HashMap<String, String> {
    use base64::{Engine, engine::general_purpose::STANDARD as B64};
    let mut out = std::collections::HashMap::new();
    for i in list().unwrap_or_default() {
        if i.icon.as_deref() == Some("custom") {
            if let Ok(bytes) = dir(&i.id).and_then(|d| Ok(fs::read(d.join("icon.png"))?)) {
                out.insert(i.id, format!("data:image/png;base64,{}", B64.encode(bytes)));
            }
        }
    }
    out
}

/// Validates and stores the per-instance overrides.
pub fn set_settings(id: &str, mut st: InstanceSettings) -> Result<Instance> {
    let clean = |o: Option<String>, max: usize, what: &str| -> Result<Option<String>> {
        let v = o.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        if v.as_ref().is_some_and(|s| s.len() > max) {
            bail!("{what} is too long");
        }
        Ok(v)
    };
    st.jvm_args = clean(st.jvm_args, 2000, "JVM arguments")?;
    st.game_args = clean(st.game_args, 2000, "Game arguments")?;
    st.pre_launch = clean(st.pre_launch, 1000, "The pre-launch command")?;
    st.post_exit = clean(st.post_exit, 1000, "The post-exit command")?;
    for d in [&mut st.width, &mut st.height] {
        if let Some(v) = d {
            if *v == 0 {
                *d = None;
            } else {
                *v = (*v).clamp(320, 8192);
            }
        }
    }
    let mut inst = get(id)?;
    inst.settings = st;
    save(&inst)?;
    Ok(inst)
}

pub fn add_playtime(id: &str, secs: u64) -> Result<()> {
    let mut inst = get(id)?;
    inst.playtime_secs += secs;
    save(&inst)
}

/// Copies an instance (game files included) under a new name.
pub fn duplicate(id: &str) -> Result<Instance> {
    let src = get(id)?;
    let name: String = format!("{} copy", src.name).chars().take(32).collect();
    let base = slug(&name);
    let mut new_id = base.clone();
    let mut n = 2;
    while root()?.join(&new_id).exists() {
        new_id = format!("{base}-{n}");
        n += 1;
    }
    copy_dir(&dir(id)?, &root()?.join(&new_id))?;
    let mut inst = src;
    inst.id = new_id;
    inst.name = name;
    inst.created = now();
    inst.last_played = None;
    inst.playtime_secs = 0;
    save(&inst)?;
    Ok(inst)
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        let ty = e.file_type()?;
        if ty.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else if ty.is_file() {
            fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// Zips the whole instance (settings + game folder) to `dest`.
pub fn export(id: &str, dest: &str) -> Result<()> {
    use std::io::Write;
    let base = dir(id)?;
    let dest = PathBuf::from(dest);
    if dest.extension().and_then(|e| e.to_str()) != Some("zip") {
        bail!("Choose a .zip file name");
    }
    let file = fs::File::create(&dest)?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    fn walk(zip: &mut zip::ZipWriter<fs::File>, opts: zip::write::SimpleFileOptions, base: &std::path::Path, cur: &std::path::Path) -> Result<()> {
        for e in fs::read_dir(cur)? {
            let e = e?;
            let path = e.path();
            let rel = path.strip_prefix(base)?.to_string_lossy().replace('\\', "/");
            if e.file_type()?.is_dir() {
                zip.add_directory(format!("{rel}/"), opts)?;
                walk(zip, opts, base, &path)?;
            } else if e.file_type()?.is_file() {
                zip.start_file(rel, opts)?;
                zip.write_all(&fs::read(&path)?)?;
            }
        }
        Ok(())
    }
    walk(&mut zip, opts, &base, &base)?;
    zip.finish()?;
    Ok(())
}

/// Imports a zip made by `export`.
pub fn import(src: &str) -> Result<Instance> {
    let file = fs::File::open(src).with_context(|| format!("opening {src}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|_| anyhow!("That is not a zip file"))?;
    let mut raw = Vec::new();
    {
        use std::io::Read;
        let mut f = archive.by_name("instance.json").map_err(|_| anyhow!("This zip is not a Solar Client instance"))?;
        f.read_to_end(&mut raw)?;
    }
    let mut inst: Instance = serde_json::from_slice(&raw).map_err(|_| anyhow!("instance.json is damaged"))?;
    let base = slug(&inst.name);
    let mut new_id = base.clone();
    let mut n = 2;
    while root()?.join(&new_id).exists() {
        new_id = format!("{base}-{n}");
        n += 1;
    }
    let target = root()?.join(&new_id);
    for i in 0..archive.len() {
        let mut f = archive.by_index(i)?;
        let Some(rel) = f.enclosed_name() else { continue }; // rejects ../ and absolute paths
        let out = target.join(rel);
        if f.is_dir() {
            fs::create_dir_all(&out)?;
        } else {
            fs::create_dir_all(out.parent().unwrap())?;
            let mut w = fs::File::create(&out)?;
            std::io::copy(&mut f, &mut w)?;
        }
    }
    inst.id = new_id;
    inst.created = now();
    inst.java_path = None; // a path from another computer is useless here
    // Never run commands or extra JVM/game arguments that arrived inside someone else's zip.
    inst.settings.pre_launch = None;
    inst.settings.post_exit = None;
    inst.settings.jvm_args = None;
    inst.settings.game_args = None;
    save(&inst)?;
    fs::create_dir_all(game_dir(&inst.id)?)?;
    Ok(inst)
}

// ------------------------------------------------------------------- trash

fn trash_root() -> Result<PathBuf> {
    Ok(data_root()?.join("trash"))
}

#[derive(Debug, Clone, Serialize)]
pub struct Trashed {
    /// Folder name inside the trash (`<id>__<unix time>`), used to restore it.
    pub entry: String,
    pub name: String,
    pub version_id: String,
    pub deleted: u64,
}

/// "Delete" from the UI: moves the instance to the trash so a mistake can be undone.
pub fn trash(id: &str) -> Result<()> {
    check_id(id)?;
    let src = root()?.join(id);
    if !src.exists() {
        return Err(anyhow!("instance '{id}' not found"));
    }
    let dest_root = trash_root()?;
    fs::create_dir_all(&dest_root)?;
    let dest = dest_root.join(format!("{id}__{}", now()));
    fs::rename(&src, &dest).or_else(|_| {
        // Different filesystem: copy, then remove.
        copy_dir(&src, &dest)?;
        fs::remove_dir_all(&src)?;
        Ok::<(), anyhow::Error>(())
    })?;
    Ok(())
}

pub fn trash_list() -> Vec<Trashed> {
    let mut out: Vec<Trashed> = fs::read_dir(trash_root().unwrap_or_default())
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let entry = e.file_name().to_string_lossy().to_string();
                    let (_, ts) = entry.rsplit_once("__")?;
                    let inst: Instance = serde_json::from_slice(&fs::read(e.path().join("instance.json")).ok()?).ok()?;
                    Some(Trashed { entry: entry.clone(), name: inst.name, version_id: inst.version_id, deleted: ts.parse().unwrap_or(0) })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| b.deleted.cmp(&a.deleted));
    out
}

pub fn trash_restore(entry: &str) -> Result<Instance> {
    let src = trash_root()?.join(plain_entry(entry)?);
    if !src.is_dir() {
        bail!("That item is no longer in the trash");
    }
    let (id, _) = entry.rsplit_once("__").ok_or_else(|| anyhow!("bad trash entry"))?;
    let mut new_id = id.to_string();
    let mut n = 2;
    while root()?.join(&new_id).exists() {
        new_id = format!("{id}-{n}");
        n += 1;
    }
    check_id(&new_id)?;
    fs::create_dir_all(root()?)?;
    fs::rename(&src, root()?.join(&new_id))?;
    let mut inst = get(&new_id)?;
    inst.id = new_id;
    save(&inst)?;
    Ok(inst)
}

fn plain_entry(e: &str) -> Result<&str> {
    if e.is_empty() || e.contains(['/', '\\']) || e.starts_with('.') {
        bail!("bad trash entry");
    }
    Ok(e)
}

/// Permanently removes one trashed item, or everything older than `older_than_days` when `entry` is empty.
pub fn trash_purge(entry: &str, older_than_days: u64) -> Result<()> {
    if !entry.is_empty() {
        let p = trash_root()?.join(plain_entry(entry)?);
        if p.is_dir() {
            fs::remove_dir_all(p)?;
        }
        return Ok(());
    }
    let cutoff = now().saturating_sub(older_than_days * 86400);
    for t in trash_list() {
        if t.deleted <= cutoff {
            let _ = fs::remove_dir_all(trash_root()?.join(&t.entry));
        }
    }
    Ok(())
}

pub fn touch_played(id: &str) -> Result<()> {
    let mut inst = get(id)?;
    inst.last_played = Some(now());
    save(&inst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(slug("My  Cool Instance!"), "my-cool-instance");
        assert_eq!(slug("!!!"), "instance");
    }

    #[test]
    fn rejects_bad_ids() {
        assert!(check_id("../etc").is_err());
        assert!(check_id("").is_err());
        assert!(check_id("ok-id_1").is_ok());
    }

    /// Creates, edits and deletes a real instance under the real data dir.
    #[test]
    #[ignore = "touches the real data dir"]
    fn crud_roundtrip() {
        let url = "https://piston-meta.mojang.com/v1/packages/x/1.21.4.json";
        let a = create("Test Roundtrip", "1.21.4", url, "vanilla", None).unwrap();
        let b = create("Test Roundtrip", "1.21.4", url, "vanilla", Some(2048)).unwrap();
        assert_ne!(a.id, b.id);
        assert!(game_dir(&a.id).unwrap().exists());
        let u = update(&a.id, "Renamed", "1.20.1", url, "vanilla", Some(4096)).unwrap();
        assert_eq!((u.name.as_str(), u.version_id.as_str(), u.memory_mb), ("Renamed", "1.20.1", Some(4096)));
        assert!(list().unwrap().iter().any(|i| i.id == a.id));
        assert!(create("   ", "1.21.4", url, "vanilla", None).is_err());
        assert!(create("x", "1.21.4", "http://insecure", "vanilla", None).is_err());
        delete(&a.id).unwrap();
        delete(&b.id).unwrap();
        assert!(get(&a.id).is_err());
    }

    #[test]
    #[ignore = "touches the real data dir"]
    fn manage_roundtrip() {
        let url = "https://piston-meta.mojang.com/v1/packages/x/1.21.4.json";
        let a = create("Mgmt Test", "1.21.4", url, "vanilla", None).unwrap();
        fs::write(game_dir(&a.id).unwrap().join("options.txt"), "hello").unwrap();
        let g = set_extras(&a.id, "Favorites", "", false, true).unwrap();
        assert_eq!(g.group.as_deref(), Some("Favorites"));
        assert!(set_extras(&a.id, "", "/no/such/java", false, true).is_err());
        let st = set_settings(&a.id, InstanceSettings { width: Some(100), pre_launch: Some("  echo hi ".into()), jvm_args: Some("-Dx=1".into()), ..Default::default() }).unwrap().settings;
        assert_eq!((st.width, st.pre_launch.as_deref()), (Some(320), Some("echo hi")));
        assert!(set_settings(&a.id, InstanceSettings { jvm_args: Some("x".repeat(3000)), ..Default::default() }).is_err());
        let d = duplicate(&a.id).unwrap();
        assert_eq!(d.settings.pre_launch.as_deref(), Some("echo hi"));
        assert_eq!(fs::read_to_string(game_dir(&d.id).unwrap().join("options.txt")).unwrap(), "hello");
        let zip = std::env::temp_dir().join("solar-mgmt-test.zip");
        export(&a.id, &zip.to_string_lossy()).unwrap();
        let i = import(&zip.to_string_lossy()).unwrap();
        assert_ne!(i.id, a.id);
        assert!(i.settings.pre_launch.is_none() && i.settings.jvm_args.is_none(), "imports must not carry commands");
        assert_eq!(i.settings.width, Some(320));
        assert_eq!(fs::read_to_string(game_dir(&i.id).unwrap().join("options.txt")).unwrap(), "hello");
        assert!(export(&a.id, "/tmp/not-a-zip.txt").is_err());
        let png = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b"\x89PNG\r\n\x1a\nxxxx");
        assert_eq!(set_icon_image(&a.id, &png).unwrap().icon.as_deref(), Some("custom"));
        assert!(custom_icons().contains_key(&a.id));
        assert!(set_icon_image(&a.id, "aGVsbG8gd29ybGQ=").is_err());
        assert_eq!(set_icon_preset(&a.id, "sword").unwrap().icon.as_deref(), Some("preset:sword"));
        assert!(!custom_icons().contains_key(&a.id));
        assert!(set_icon_preset(&a.id, "nope").is_err());
        add_playtime(&a.id, 90).unwrap();
        assert_eq!(get(&a.id).unwrap().playtime_secs, 90);
        let t = duplicate(&a.id).unwrap();
        trash(&t.id).unwrap();
        assert!(get(&t.id).is_err());
        let entry = trash_list().into_iter().find(|e| e.entry.starts_with(&t.id)).expect("in trash").entry;
        let back = trash_restore(&entry).unwrap();
        assert_eq!(back.id, t.id);
        assert_eq!(fs::read_to_string(game_dir(&back.id).unwrap().join("options.txt")).unwrap(), "hello");
        assert!(trash_restore("../x").is_err());
        trash(&t.id).unwrap();
        let entry = trash_list().into_iter().find(|e| e.entry.starts_with(&t.id)).unwrap().entry;
        trash_purge(&entry, 0).unwrap();
        assert!(!trash_list().iter().any(|e| e.entry == entry));
        for x in [&a.id, &d.id, &i.id] {
            delete(x).unwrap();
        }
        let _ = fs::remove_file(zip);
    }
}
