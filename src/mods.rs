//! Mod browser: search and install mods from Modrinth (default) and CurseForge into an instance.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    auth::enc,
    instances::{self, Instance},
    launcher::{agent, download},
};

const MODRINTH: &str = "https://api.modrinth.com/v2";
const CURSEFORGE: &str = "https://api.curseforge.com/v1";
const USER_AGENT: &str = concat!("noxilith/Solar-Client/", env!("CARGO_PKG_VERSION"));
const CF_MINECRAFT: u32 = 432;
const CF_MODS_CLASS: u32 = 6;
const CF_FABRIC: u32 = 4;
const PAGE: u32 = 20;

#[derive(Debug, Clone, Serialize)]
pub struct ModHit {
    pub source: String,
    pub id: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub url: String,
}

#[derive(Debug, Serialize)]
pub struct SearchResult {
    pub hits: Vec<ModHit>,
    pub total: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InstalledMod {
    /// "modrinth", "curseforge" or "local" (a jar that was put there by hand)
    pub source: String,
    pub project_id: String,
    pub title: String,
    pub icon_url: Option<String>,
    pub file_name: String,
    pub version: String,
    /// Installed automatically because another mod needs it.
    #[serde(default)]
    pub dependency: bool,
    /// Data packs live inside a world.
    #[serde(default)]
    pub world: Option<String>,
    /// Id of the installed version at the source (to tell whether an update exists).
    #[serde(default)]
    pub file_id: Option<String>,
    /// Project page.
    #[serde(default)]
    pub url: Option<String>,
    /// Never offer updates for this one.
    #[serde(default)]
    pub frozen: bool,
    /// Switched off: the file is renamed to `<name>.disabled` so the game ignores it.
    #[serde(default)]
    pub disabled: bool,
    /// Project ids of the installed items that pulled this one in as a dependency.
    #[serde(default)]
    pub needed_by: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VersionInfo {
    pub id: String,
    pub name: String,
    pub number: String,
    /// "release", "beta" or "alpha"
    pub kind: String,
    pub date: String,
}

#[derive(Debug, Serialize)]
pub struct Update {
    pub file_name: String,
    pub world: Option<String>,
    pub version_id: String,
    pub number: String,
}

/// What is being installed: mods, resource packs, shader packs or data packs (inside one world).
#[derive(Debug, Clone)]
pub struct Target {
    pub kind: &'static str,
    pub world: Option<String>,
}

impl Target {
    pub fn new(kind: &str, world: Option<&str>) -> Result<Target> {
        let kind = match kind {
            "mods" => "mods",
            "resourcepacks" => "resourcepacks",
            "shaderpacks" => "shaderpacks",
            "datapacks" => "datapacks",
            other => bail!("Unknown content type '{other}'"),
        };
        let world = world.filter(|w| !w.is_empty()).map(String::from);
        if let Some(w) = &world {
            if w.contains(['/', '\\']) || w.starts_with('.') {
                bail!("Invalid world name");
            }
        }
        Ok(Target { kind, world })
    }

    fn is_mods(&self) -> bool {
        self.kind == "mods"
    }

    fn ext(&self) -> &'static str {
        if self.is_mods() { ".jar" } else { ".zip" }
    }

    fn modrinth_type(&self) -> &'static str {
        match self.kind {
            "mods" => "mod",
            "resourcepacks" => "resourcepack",
            "shaderpacks" => "shader",
            _ => "datapack",
        }
    }

    /// Modrinth loader names as a JSON array. Quilt also runs most Fabric mods.
    fn modrinth_loaders(&self, inst: &Instance) -> String {
        let s = match self.kind {
            "mods" => match inst.loader.as_str() {
                "quilt" => r#"["quilt","fabric"]"#,
                "forge" => r#"["forge"]"#,
                "neoforge" => r#"["neoforge"]"#,
                _ => r#"["fabric"]"#,
            },
            "resourcepacks" => r#"["minecraft"]"#,
            "shaderpacks" => r#"["iris","optifine","canvas","vanilla"]"#,
            _ => r#"["datapack"]"#,
        };
        s.to_string()
    }

    /// The same as a Modrinth search facet group.
    fn modrinth_facet(&self, inst: &Instance) -> String {
        if !self.is_mods() {
            return String::new();
        }
        let cats = match inst.loader.as_str() {
            "quilt" => r#""categories:quilt","categories:fabric""#,
            "forge" => r#""categories:forge""#,
            "neoforge" => r#""categories:neoforge""#,
            _ => r#""categories:fabric""#,
        };
        format!(",[{cats}]")
    }

    /// CurseForge `modLoaderType` query part (mods only).
    fn cf_loader(&self, inst: &Instance) -> String {
        if !self.is_mods() {
            return String::new();
        }
        let n = match inst.loader.as_str() {
            "forge" => 1,
            "quilt" => 5,
            "neoforge" => 6,
            _ => CF_FABRIC,
        };
        format!("&modLoaderType={n}")
    }

    fn cf_class(&self) -> u32 {
        match self.kind {
            "mods" => CF_MODS_CLASS,
            "resourcepacks" => 12,
            "shaderpacks" => 6552,
            _ => 6945,
        }
    }

    fn site_path(&self) -> &'static str {
        match self.kind {
            "mods" => "mod",
            "resourcepacks" => "resourcepack",
            "shaderpacks" => "shader",
            _ => "datapack",
        }
    }

    /// The folder files go into.
    pub fn dir(&self, inst: &Instance) -> Result<PathBuf> {
        let game = instances::game_dir(&inst.id)?;
        let dir = if self.kind == "datapacks" {
            let world = self.world.as_deref().ok_or_else(|| anyhow!("Pick a world for data packs"))?;
            let w = game.join("saves").join(world);
            if !w.is_dir() {
                bail!("World '{world}' does not exist");
            }
            w.join("datapacks")
        } else {
            game.join(self.kind)
        };
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }
}

/// Worlds (save folders) of an instance.
pub fn worlds(instance_id: &str) -> Result<Vec<String>> {
    let saves = instances::game_dir(instance_id)?.join("saves");
    let mut out: Vec<String> = fs::read_dir(saves)
        .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().to_string()).collect())
        .unwrap_or_default();
    out.sort_by_key(|w| w.to_lowercase());
    Ok(out)
}

// ------------------------------------------------------------------ helpers

fn get_json(url: &str, headers: &[(&str, &str)]) -> Result<Value> {
    let mut req = agent().get(url).header("User-Agent", USER_AGENT).header("Accept", "application/json");
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let mut resp = req.call().with_context(|| format!("GET {url}"))?;
    Ok(resp.body_mut().read_json()?)
}

/// Key embedded at build time (see build.rs), if this build has one.
pub fn builtin_key() -> Option<&'static str> {
    option_env!("SOLAR_CF_BUILTIN").filter(|k| !k.is_empty())
}

/// The player's own key (Settings or environment) wins over the built-in one.
fn curseforge_key() -> Result<String> {
    if let Ok(k) = std::env::var("SOLAR_CF_KEY") {
        if !k.trim().is_empty() {
            return Ok(k.trim().to_string());
        }
    }
    let k = crate::settings::load().curseforge_key;
    if !k.is_empty() {
        return Ok(k);
    }
    builtin_key()
        .map(String::from)
        .ok_or_else(|| anyhow!("CurseForge needs an API key. Add yours in Settings > Mods."))
}

fn cf_get(path: &str) -> Result<Value> {
    let key = curseforge_key()?;
    get_json(&format!("{CURSEFORGE}{path}"), &[("x-api-key", &key)])
}

fn str_of(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// The instance, which must have a mod loader when installing mods.
fn mod_instance(id: &str, t: &Target) -> Result<Instance> {
    let inst = instances::get(id)?;
    if t.is_mods() && inst.loader == "vanilla" {
        bail!("This instance has no mod loader. Edit it and choose a loader (Fabric, Quilt, Forge or NeoForge) to install mods.");
    }
    Ok(inst)
}

fn records_path(inst: &Instance, t: &Target) -> Result<PathBuf> {
    Ok(instances::dir(&inst.id)?.join(format!("{}.json", t.kind)))
}

fn load_records(inst: &Instance, t: &Target) -> Vec<InstalledMod> {
    records_path(inst, t)
        .ok()
        .and_then(|p| fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_records(inst: &Instance, t: &Target, recs: &[InstalledMod]) -> Result<()> {
    fs::write(records_path(inst, t)?, serde_json::to_vec_pretty(recs)?)?;
    Ok(())
}

/// Only a plain file name, never a path.
fn safe_file_name(name: &str, ext: &str) -> Result<String> {
    let base = Path::new(name).file_name().and_then(|n| n.to_str()).unwrap_or_default();
    if base.is_empty() || base != name || base.starts_with('.') || !base.to_lowercase().ends_with(ext) {
        bail!("Unexpected file name '{name}'");
    }
    Ok(base.to_string())
}

/// A plain name only (any extension).
fn safe_file_name_any(name: &str) -> Result<String> {
    let base = Path::new(name).file_name().and_then(|n| n.to_str()).unwrap_or_default();
    if base.is_empty() || base != name || base.starts_with('.') || name.contains('\\') {
        bail!("Unexpected file name '{name}'");
    }
    Ok(base.to_string())
}

// ------------------------------------------------------------------- search

pub fn search(source: &str, instance_id: &str, t: &Target, query: &str, offset: u32, sort: &str) -> Result<SearchResult> {
    let inst = mod_instance(instance_id, t)?;
    match source {
        "modrinth" => search_modrinth(&inst, t, query, offset, sort),
        "curseforge" => search_curseforge(&inst, t, query, offset, sort),
        other => bail!("Unknown source '{other}'"),
    }
}

fn search_modrinth(inst: &Instance, t: &Target, query: &str, offset: u32, sort: &str) -> Result<SearchResult> {
    let facets = format!(r#"[["project_type:{}"],["versions:{}"]{}]"#, t.modrinth_type(), inst.version_id, t.modrinth_facet(inst));
    let index = if sort == "downloads" { "downloads" } else { "relevance" };
    let url = format!(
        "{MODRINTH}/search?query={}&facets={}&limit={PAGE}&offset={offset}&index={index}",
        enc(query),
        enc(&facets)
    );
    let v = get_json(&url, &[])?;
    let hits = v["hits"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|h| ModHit {
                    source: "modrinth".into(),
                    id: str_of(&h["project_id"]),
                    title: str_of(&h["title"]),
                    author: str_of(&h["author"]),
                    description: str_of(&h["description"]),
                    icon_url: h["icon_url"].as_str().filter(|s| !s.is_empty()).map(String::from),
                    downloads: h["downloads"].as_u64().unwrap_or(0),
                    url: format!("https://modrinth.com/{}/{}", t.site_path(), str_of(&h["slug"])),
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(SearchResult { hits, total: v["total_hits"].as_u64().unwrap_or(0) })
}

fn search_curseforge(inst: &Instance, t: &Target, query: &str, offset: u32, sort: &str) -> Result<SearchResult> {
    let loader = t.cf_loader(inst);
    let sort_field = if sort == "downloads" || query.is_empty() { 2 } else { 1 };
    let path = format!(
        "/mods/search?gameId={CF_MINECRAFT}&classId={}&searchFilter={}&gameVersion={}{loader}&sortField={sort_field}&sortOrder=desc&pageSize={PAGE}&index={offset}",
        t.cf_class(),
        enc(query),
        enc(&inst.version_id)
    );
    let v = cf_get(&path)?;
    let hits = v["data"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|m| ModHit {
                    source: "curseforge".into(),
                    id: m["id"].as_u64().unwrap_or(0).to_string(),
                    title: str_of(&m["name"]),
                    author: str_of(&m["authors"][0]["name"]),
                    description: str_of(&m["summary"]),
                    icon_url: m["logo"]["thumbnailUrl"].as_str().filter(|s| !s.is_empty()).map(String::from),
                    downloads: m["downloadCount"].as_f64().unwrap_or(0.0) as u64,
                    url: str_of(&m["links"]["websiteUrl"]),
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(SearchResult { hits, total: v["pagination"]["totalCount"].as_u64().unwrap_or(0) })
}

// ------------------------------------------------------------------ install

/// Installs a mod and its required dependencies. Returns everything that was added.
pub fn install(source: &str, instance_id: &str, t: &Target, project_id: &str) -> Result<Vec<InstalledMod>> {
    let inst = mod_instance(instance_id, t)?;
    let dir = t.dir(&inst)?;
    let mut records = load_records(&inst, t);
    if records.iter().any(|r| r.source == source && r.project_id == project_id && r.world == t.world) {
        bail!("Already installed");
    }
    let mut added = Vec::new();
    let mut seen = HashSet::new();
    install_one(source, &inst, t, &dir, project_id, false, None, &mut records, &mut added, &mut seen, 0)?;
    save_records(&inst, t, &records)?;
    Ok(added)
}

#[allow(clippy::too_many_arguments)]
fn install_one(
    source: &str,
    inst: &Instance,
    t: &Target,
    dir: &Path,
    project_id: &str,
    dependency: bool,
    parent: Option<&str>,
    records: &mut Vec<InstalledMod>,
    added: &mut Vec<InstalledMod>,
    seen: &mut HashSet<String>,
    depth: u32,
) -> Result<()> {
    if depth > 8 || !seen.insert(format!("{source}:{project_id}")) {
        return Ok(());
    }
    if let Some(existing) = records.iter_mut().find(|r| r.source == source && r.project_id == project_id && r.world == t.world) {
        // Already there: just remember that one more item needs it.
        if let Some(p) = parent {
            if !existing.needed_by.iter().any(|x| x == p) {
                existing.needed_by.push(p.to_string());
            }
        }
        return Ok(());
    }
    let meta = meta(source, t, project_id)?;
    let cands = candidates(source, inst, t, project_id)?;
    let c = cands
        .iter()
        .find(|c| c.info.kind == "release")
        .or_else(|| cands.first())
        .ok_or_else(|| anyhow!("No {} build for Minecraft {}", if t.is_mods() { crate::loaders::pretty(&inst.loader) } else { "compatible" }, inst.version_id))?;
    let url = c.url.clone().ok_or_else(|| {
        anyhow!(
            "The author of this mod disabled downloads from other apps. Get it from {}",
            meta.url.as_deref().unwrap_or("curseforge.com")
        )
    })?;
    let deps = c.deps.clone();
    let rec = InstalledMod {
        source: source.into(),
        project_id: project_id.into(),
        title: meta.title,
        icon_url: meta.icon_url,
        file_name: safe_file_name(&c.file_name, t.ext())?,
        version: c.info.number.clone(),
        dependency,
        world: t.world.clone(),
        file_id: Some(c.info.id.clone()),
        url: meta.url,
        needed_by: parent.map(|p| vec![p.to_string()]).unwrap_or_default(),
        ..Default::default()
    };
    download(&agent(), &url, &dir.join(&rec.file_name), c.sha1.as_deref())
        .with_context(|| format!("downloading {}", rec.title))?;
    records.push(rec.clone());
    added.push(rec);
    for dep in deps {
        // A missing optional-looking dependency should not fail the whole install.
        if let Err(e) = install_one(source, inst, t, dir, &dep, true, Some(project_id), records, added, seen, depth + 1) {
            if depth == 0 {
                return Err(e.context("installing a required dependency"));
            }
        }
    }
    Ok(())
}

struct Meta {
    title: String,
    icon_url: Option<String>,
    url: Option<String>,
}

#[derive(Clone)]
struct Candidate {
    info: VersionInfo,
    url: Option<String>,
    file_name: String,
    sha1: Option<String>,
    deps: Vec<String>,
}

fn meta(source: &str, t: &Target, project_id: &str) -> Result<Meta> {
    match source {
        "modrinth" => {
            let p = get_json(&format!("{MODRINTH}/project/{}", enc(project_id)), &[])?;
            Ok(Meta {
                title: str_of(&p["title"]),
                icon_url: p["icon_url"].as_str().filter(|s| !s.is_empty()).map(String::from),
                url: Some(format!("https://modrinth.com/{}/{}", t.site_path(), str_of(&p["slug"]))),
            })
        }
        "curseforge" => {
            let id: u64 = project_id.parse().map_err(|_| anyhow!("bad CurseForge id"))?;
            let p = cf_get(&format!("/mods/{id}"))?;
            Ok(Meta {
                title: str_of(&p["data"]["name"]),
                icon_url: p["data"]["logo"]["thumbnailUrl"].as_str().filter(|s| !s.is_empty()).map(String::from),
                url: p["data"]["links"]["websiteUrl"].as_str().filter(|s| !s.is_empty()).map(String::from),
            })
        }
        other => bail!("Unknown source '{other}'"),
    }
}

/// Every build that fits this instance, newest first.
fn candidates(source: &str, inst: &Instance, t: &Target, project_id: &str) -> Result<Vec<Candidate>> {
    let mut out = Vec::new();
    match source {
        "modrinth" => {
            let url = format!(
                "{MODRINTH}/project/{}/version?game_versions={}&loaders={}",
                enc(project_id),
                enc(&format!("[\"{}\"]", inst.version_id)),
                enc(&t.modrinth_loaders(inst))
            );
            for v in get_json(&url, &[])?.as_array().cloned().unwrap_or_default() {
                let files = v["files"].as_array().cloned().unwrap_or_default();
                let Some(file) = files.iter().find(|f| f["primary"] == true).or_else(|| files.first()) else { continue };
                out.push(Candidate {
                    info: VersionInfo {
                        id: str_of(&v["id"]),
                        name: str_of(&v["name"]),
                        number: str_of(&v["version_number"]),
                        kind: str_of(&v["version_type"]),
                        date: str_of(&v["date_published"]),
                    },
                    url: file["url"].as_str().map(String::from),
                    file_name: str_of(&file["filename"]),
                    sha1: file["hashes"]["sha1"].as_str().map(String::from),
                    deps: v["dependencies"]
                        .as_array()
                        .map(|d| {
                            d.iter()
                                .filter(|x| x["dependency_type"] == "required")
                                .filter_map(|x| x["project_id"].as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default(),
                });
            }
        }
        "curseforge" => {
            let id: u64 = project_id.parse().map_err(|_| anyhow!("bad CurseForge id"))?;
            let loader = t.cf_loader(inst);
            let files = cf_get(&format!("/mods/{id}/files?gameVersion={}{loader}&pageSize=50", enc(&inst.version_id)))?;
            for f in files["data"].as_array().cloned().unwrap_or_default() {
                out.push(Candidate {
                    info: VersionInfo {
                        id: f["id"].as_u64().unwrap_or(0).to_string(),
                        name: str_of(&f["displayName"]),
                        number: str_of(&f["displayName"]),
                        kind: match f["releaseType"].as_u64() {
                            Some(1) => "release",
                            Some(2) => "beta",
                            _ => "alpha",
                        }
                        .into(),
                        date: str_of(&f["fileDate"]),
                    },
                    url: f["downloadUrl"].as_str().filter(|u| !u.is_empty()).map(String::from),
                    file_name: str_of(&f["fileName"]),
                    sha1: f["hashes"]
                        .as_array()
                        .and_then(|h| h.iter().find(|x| x["algo"] == 1))
                        .and_then(|x| x["value"].as_str())
                        .map(String::from),
                    deps: f["dependencies"]
                        .as_array()
                        .map(|d| {
                            d.iter()
                                .filter(|x| x["relationType"] == 3)
                                .filter_map(|x| x["modId"].as_u64().map(|i| i.to_string()))
                                .collect()
                        })
                        .unwrap_or_default(),
                });
            }
        }
        other => bail!("Unknown source '{other}'"),
    }
    out.sort_by(|a, b| b.info.date.cmp(&a.info.date));
    Ok(out)
}

fn latest(c: &[Candidate]) -> Option<&Candidate> {
    c.iter().find(|c| c.info.kind == "release").or_else(|| c.first())
}

/// Applies every available update (frozen items are skipped). Returns how many were updated.
pub fn update_all(instance_id: &str) -> Result<usize> {
    let mut n = 0;
    for kind in ["mods", "resourcepacks", "shaderpacks", "datapacks"] {
        let t = Target::new(kind, None)?;
        for u in check_updates(instance_id, &t)? {
            let tw = Target { kind: t.kind, world: u.world.clone() };
            if set_version(instance_id, &tw, &u.file_name, &u.version_id).is_ok() {
                n += 1;
            }
        }
    }
    Ok(n)
}

// ------------------------------------------------- CurseForge pack helpers

pub struct CfFile {
    pub file_name: String,
    pub url: String,
    pub sha1: Option<String>,
}

fn cf_post(path: &str, body: &Value) -> Result<Value> {
    let key = curseforge_key()?;
    let mut resp = agent()
        .post(format!("{CURSEFORGE}{path}"))
        .header("x-api-key", key)
        .header("User-Agent", USER_AGENT)
        .send_json(body)
        .with_context(|| format!("POST {path}"))?;
    Ok(resp.body_mut().read_json()?)
}

/// File id -> where to download it. Files whose authors block third-party downloads fall back to
/// the public CDN path, which still serves them.
pub fn cf_files(ids: &[u64]) -> Result<std::collections::HashMap<u64, CfFile>> {
    let mut out = std::collections::HashMap::new();
    for chunk in ids.chunks(200) {
        let v = cf_post("/mods/files", &serde_json::json!({ "fileIds": chunk }))?;
        for f in v["data"].as_array().cloned().unwrap_or_default() {
            let Some(id) = f["id"].as_u64() else { continue };
            let name = str_of(&f["fileName"]);
            let url = f["downloadUrl"].as_str().filter(|u| !u.is_empty()).map(String::from).unwrap_or_else(|| {
                format!("https://edge.forgecdn.net/files/{}/{}/{}", id / 1000, id % 1000, name)
            });
            let sha1 = f["hashes"].as_array().and_then(|h| h.iter().find(|x| x["algo"] == 1)).and_then(|x| x["value"].as_str()).map(String::from);
            out.insert(id, CfFile { file_name: name, url, sha1 });
        }
    }
    Ok(out)
}

/// Project id -> CurseForge class id (6 mods, 12 resource packs, 6552 shaders, 6945 data packs).
pub fn cf_classes(ids: &[u64]) -> Result<std::collections::HashMap<u64, u64>> {
    let mut out = std::collections::HashMap::new();
    for chunk in ids.chunks(200) {
        let v = cf_post("/mods", &serde_json::json!({ "modIds": chunk }))?;
        for m in v["data"].as_array().cloned().unwrap_or_default() {
            if let (Some(id), Some(class)) = (m["id"].as_u64(), m["classId"].as_u64()) {
                out.insert(id, class);
            }
        }
    }
    Ok(out)
}

// -------------------------------------------------------- dependency safety

/// Titles of installed items that still need this file (so deleting it would break them).
pub fn dependents(instance_id: &str, t: &Target, file_name: &str) -> Result<Vec<String>> {
    let inst = instances::get(instance_id)?;
    let recs = load_records(&inst, t);
    let Some(me) = recs.iter().find(|r| r.file_name == file_name && r.world == t.world) else { return Ok(Vec::new()) };
    let dir = t.dir(&inst)?;
    Ok(me
        .needed_by
        .iter()
        .filter_map(|pid| recs.iter().find(|r| &r.project_id == pid && r.world == t.world))
        .filter(|r| on_disk(&dir, &r.file_name).is_some_and(|p| !p.to_string_lossy().ends_with(".disabled")))
        .map(|r| r.title.clone())
        .collect())
}

/// Dependencies that nothing installed needs any more.
pub fn unused_dependencies(instance_id: &str, t: &Target) -> Result<Vec<InstalledMod>> {
    let inst = instances::get(instance_id)?;
    let recs = load_records(&inst, t);
    let dir = t.dir(&inst).ok();
    Ok(recs
        .iter()
        .filter(|r| r.dependency && !r.needed_by.is_empty())
        .filter(|r| {
            !r.needed_by.iter().any(|pid| {
                recs.iter().any(|p| &p.project_id == pid && p.world == r.world && dir.as_ref().is_some_and(|d| on_disk(d, &p.file_name).is_some()))
            })
        })
        .cloned()
        .collect())
}

// ------------------------------------------------- version / loader changes

#[derive(Debug, Serialize)]
pub struct Incompatible {
    pub kind: String,
    pub title: String,
    pub file_name: String,
    pub world: Option<String>,
}

#[derive(Debug, Serialize, Default)]
pub struct Migration {
    pub updated: usize,
    /// Switched off because no build exists for the new version or loader.
    pub disabled: Vec<String>,
    /// Files added by hand that could not be checked.
    pub untracked: usize,
    pub failed: Vec<String>,
}

const KINDS: [&str; 4] = ["mods", "resourcepacks", "shaderpacks", "datapacks"];

fn retarget(inst: &Instance, version: &str, loader: &str) -> Instance {
    let mut i = inst.clone();
    i.version_id = version.into();
    i.loader = loader.into();
    i
}

/// Best build of a tracked item for another version/loader. Mods have none without a loader.
fn best_for(inst: &Instance, t: &Target, rec: &InstalledMod) -> Option<Candidate> {
    if t.is_mods() && inst.loader == "vanilla" {
        return None;
    }
    let c = candidates(&rec.source, inst, t, &rec.project_id).ok()?;
    latest(&c).filter(|c| c.url.is_some()).cloned()
}

/// Which tracked items have no build for `version` + `loader`. Runs the lookups in parallel.
pub fn compat_check(instance_id: &str, version: &str, loader: &str) -> Result<(Vec<Incompatible>, usize)> {
    let inst = instances::get(instance_id)?;
    let target_inst = retarget(&inst, version, loader);
    let bad = std::sync::Mutex::new(Vec::new());
    let mut untracked = 0;
    for kind in KINDS {
        let t = Target::new(kind, None)?;
        let recs = load_records(&inst, &t);
        untracked += installed(instance_id, &t)?.iter().filter(|m| m.source == "local").count();
        let chunk = recs.len().div_ceil(6).max(1);
        std::thread::scope(|sc| {
            for part in recs.chunks(chunk) {
                let (bad, target_inst) = (&bad, &target_inst);
                sc.spawn(move || {
                    for r in part {
                        let rt = Target { kind: t.kind, world: r.world.clone() };
                        if best_for(target_inst, &rt, r).is_none() {
                            bad.lock().unwrap().push(Incompatible { kind: kind.into(), title: r.title.clone(), file_name: r.file_name.clone(), world: r.world.clone() });
                        }
                    }
                });
            }
        });
    }
    Ok((bad.into_inner().unwrap(), untracked))
}

/// After the instance has been switched to a new version/loader: move every tracked item to a
/// matching build, and switch off the ones that have none.
pub fn migrate(instance_id: &str, disable_incompatible: bool) -> Result<Migration> {
    let inst = instances::get(instance_id)?;
    let game = instances::game_dir(&inst.id)?;
    let mut report = Migration::default();
    for kind in KINDS {
        let t = Target::new(kind, None)?;
        report.untracked += installed(instance_id, &t)?.iter().filter(|m| m.source == "local").count();
        let mut recs = load_records(&inst, &t);
        for r in recs.iter_mut() {
            let dir = match &r.world {
                Some(w) => game.join("saves").join(w).join("datapacks"),
                None => game.join(kind),
            };
            let Some(old_path) = on_disk(&dir, &r.file_name) else { continue };
            let was_disabled = old_path.to_string_lossy().ends_with(".disabled");
            let rt = Target { kind: t.kind, world: r.world.clone() };
            match best_for(&inst, &rt, r) {
                Some(c) => {
                    let Some(url) = c.url.clone() else { continue };
                    let new_name = match safe_file_name(&c.file_name, t.ext()) { Ok(n) => n, Err(e) => { report.failed.push(format!("{} ({e})", r.title)); continue } };
                    let target = if was_disabled { dir.join(format!("{new_name}.disabled")) } else { dir.join(&new_name) };
                    if c.info.id.as_str() == r.file_id.as_deref().unwrap_or("") && target == old_path {
                        continue; // already the right build
                    }
                    match download(&agent(), &url, &target, c.sha1.as_deref()) {
                        Ok(()) => {
                            if target != old_path {
                                let _ = fs::remove_file(&old_path);
                            }
                            r.file_name = new_name;
                            r.version = c.info.number.clone();
                            r.file_id = Some(c.info.id.clone());
                            report.updated += 1;
                        }
                        Err(e) => report.failed.push(format!("{} ({e:#})", r.title)),
                    }
                }
                None => {
                    if disable_incompatible && !was_disabled {
                        let off = dir.join(format!("{}.disabled", r.file_name));
                        if fs::rename(&old_path, &off).is_ok() {
                            report.disabled.push(r.title.clone());
                        }
                    } else if !was_disabled {
                        report.disabled.push(r.title.clone());
                    }
                }
            }
        }
        save_records(&inst, &t, &recs)?;
    }
    Ok(report)
}

// --------------------------------------------- recognise files added by hand

/// Looks hand-added files up on Modrinth by hash so they get names, icons, links and updates.
pub fn adopt_local(instance_id: &str) -> Result<usize> {
    use sha1::{Digest, Sha1};
    let inst = instances::get(instance_id)?;
    let mut adopted = 0;
    for kind in KINDS {
        let t = Target::new(kind, None)?;
        let locals: Vec<InstalledMod> = installed(instance_id, &t)?.into_iter().filter(|m| m.source == "local").collect();
        if locals.is_empty() {
            continue;
        }
        let game = instances::game_dir(&inst.id)?;
        let mut by_hash: Vec<(String, InstalledMod)> = Vec::new();
        for m in locals {
            let dir = match &m.world {
                Some(w) => game.join("saves").join(w).join("datapacks"),
                None => game.join(kind),
            };
            let Some(path) = on_disk(&dir, &m.file_name) else { continue };
            if path.is_dir() {
                continue;
            }
            let Ok(bytes) = fs::read(&path) else { continue };
            let hash: String = Sha1::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
            by_hash.push((hash, m));
        }
        if by_hash.is_empty() {
            continue;
        }
        let body = serde_json::json!({ "hashes": by_hash.iter().map(|(h, _)| h).collect::<Vec<_>>(), "algorithm": "sha1" });
        let mut resp = agent()
            .post(format!("{MODRINTH}/version_files"))
            .header("User-Agent", USER_AGENT)
            .send_json(&body)
            .context("asking Modrinth about your files")?;
        let found: Value = resp.body_mut().read_json()?;
        let ids: Vec<String> = by_hash
            .iter()
            .filter_map(|(h, _)| found[h]["project_id"].as_str().map(String::from))
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        if ids.is_empty() {
            continue;
        }
        let projects = get_json(&format!("{MODRINTH}/projects?ids={}", enc(&serde_json::to_string(&ids)?)), &[])?;
        let mut recs = load_records(&inst, &t);
        for (hash, m) in by_hash {
            let v = &found[&hash];
            let Some(pid) = v["project_id"].as_str() else { continue };
            let p = projects.as_array().and_then(|a| a.iter().find(|x| x["id"] == pid));
            recs.retain(|r| !(r.file_name == m.file_name && r.world == m.world));
            recs.push(InstalledMod {
                source: "modrinth".into(),
                project_id: pid.into(),
                title: p.map(|p| str_of(&p["title"])).filter(|s| !s.is_empty()).unwrap_or(m.title),
                icon_url: p.and_then(|p| p["icon_url"].as_str()).filter(|s| !s.is_empty()).map(String::from),
                file_name: m.file_name,
                version: str_of(&v["version_number"]),
                world: m.world,
                file_id: v["id"].as_str().map(String::from),
                url: p.map(|p| format!("https://modrinth.com/{}/{}", t.site_path(), str_of(&p["slug"]))),
                ..Default::default()
            });
            adopted += 1;
        }
        save_records(&inst, &t, &recs)?;
    }
    Ok(adopted)
}

// ------------------------------------------------------------- manage files

/// The file as it is on disk right now: enabled, or with the `.disabled` suffix.
fn on_disk(dir: &Path, name: &str) -> Option<PathBuf> {
    let p = dir.join(name);
    if p.exists() {
        return Some(p);
    }
    let d = dir.join(format!("{name}.disabled"));
    d.exists().then_some(d)
}

fn record_index(recs: &[InstalledMod], t: &Target, file_name: &str) -> Result<usize> {
    recs.iter()
        .position(|r| r.file_name == file_name && r.world == t.world)
        .ok_or_else(|| anyhow!("This file was added by hand, so it is not tracked."))
}

/// Versions of a project that fit the instance, newest first.
pub fn versions(instance_id: &str, t: &Target, source: &str, project_id: &str) -> Result<Vec<VersionInfo>> {
    let inst = mod_instance(instance_id, t)?;
    Ok(candidates(source, &inst, t, project_id)?.into_iter().map(|c| c.info).collect())
}

/// Replaces the installed file with another version of the same project.
pub fn set_version(instance_id: &str, t: &Target, file_name: &str, version_id: &str) -> Result<InstalledMod> {
    let inst = mod_instance(instance_id, t)?;
    let dir = t.dir(&inst)?;
    let mut recs = load_records(&inst, t);
    let i = record_index(&recs, t, file_name)?;
    let (source, project_id) = (recs[i].source.clone(), recs[i].project_id.clone());
    let cands = candidates(&source, &inst, t, &project_id)?;
    let c = cands.iter().find(|c| c.info.id == version_id).ok_or_else(|| anyhow!("That version is not available"))?;
    let url = c.url.clone().ok_or_else(|| anyhow!("The author disabled downloads from other apps for this file"))?;
    let new_name = safe_file_name(&c.file_name, t.ext())?;
    let was_disabled = !dir.join(file_name).exists() && dir.join(format!("{file_name}.disabled")).exists();
    let target = if was_disabled { dir.join(format!("{new_name}.disabled")) } else { dir.join(&new_name) };
    download(&agent(), &url, &target, c.sha1.as_deref()).with_context(|| format!("downloading {}", recs[i].title))?;
    if new_name != file_name {
        if let Some(old) = on_disk(&dir, file_name) {
            let _ = fs::remove_file(old);
        }
    }
    recs[i].file_name = new_name;
    recs[i].version = c.info.number.clone();
    recs[i].file_id = Some(c.info.id.clone());
    save_records(&inst, t, &recs)?;
    Ok(recs[i].clone())
}

pub fn set_frozen(instance_id: &str, t: &Target, file_name: &str, frozen: bool) -> Result<()> {
    let inst = instances::get(instance_id)?;
    let mut recs = load_records(&inst, t);
    let i = record_index(&recs, t, file_name)?;
    recs[i].frozen = frozen;
    save_records(&inst, t, &recs)
}

/// Switches a file on or off by renaming it to `<name>.disabled`.
pub fn set_enabled(instance_id: &str, t: &Target, file_name: &str, enabled: bool) -> Result<()> {
    let inst = instances::get(instance_id)?;
    let dir = t.dir(&inst)?;
    let name = safe_file_name_any(file_name)?;
    let on = dir.join(&name);
    let off = dir.join(format!("{name}.disabled"));
    if enabled && off.exists() {
        fs::rename(off, on)?;
    } else if !enabled && on.exists() {
        fs::rename(on, off)?;
    }
    Ok(())
}

/// Installed items of this kind that have a newer compatible version. Frozen ones are skipped.
pub fn check_updates(instance_id: &str, t: &Target) -> Result<Vec<Update>> {
    let inst = instances::get(instance_id)?;
    if t.is_mods() && inst.loader == "vanilla" {
        return Ok(Vec::new());
    }
    let game = instances::game_dir(&inst.id)?;
    let mut out = Vec::new();
    for r in load_records(&inst, t) {
        if r.frozen || r.project_id.is_empty() {
            continue;
        }
        let rt = Target { kind: t.kind, world: r.world.clone() };
        let dir = match &r.world {
            Some(w) => game.join("saves").join(w).join("datapacks"),
            None => game.join(t.kind),
        };
        let Some(path) = on_disk(&dir, &r.file_name) else { continue };
        // Records from before versions were tracked: identify the file by its hash (Modrinth only).
        let current = match &r.file_id {
            Some(id) => Some(id.clone()),
            None if r.source == "modrinth" => fs::read(&path).ok().and_then(|b| {
                use sha1::{Digest, Sha1};
                let hash: String = Sha1::digest(&b).iter().map(|x| format!("{x:02x}")).collect();
                get_json(&format!("{MODRINTH}/version_file/{hash}"), &[]).ok().map(|v| str_of(&v["id"]))
            }),
            None => None,
        };
        let Some(current) = current else { continue };
        let Ok(cands) = candidates(&r.source, &inst, &rt, &r.project_id) else { continue };
        if let Some(l) = latest(&cands) {
            if l.info.id != current && l.url.is_some() {
                out.push(Update { file_name: r.file_name.clone(), world: r.world.clone(), version_id: l.info.id.clone(), number: l.info.number.clone() });
            }
        }
    }
    Ok(out)
}

// ----------------------------------------------------------------- installed

pub fn installed(instance_id: &str, t: &Target) -> Result<Vec<InstalledMod>> {
    let inst = instances::get(instance_id)?;
    let mut out = Vec::new();
    let game = instances::game_dir(&inst.id)?;
    // Data packs are listed per world; with no world given, across all worlds.
    let places: Vec<Option<String>> = if t.kind == "datapacks" {
        match &t.world {
            Some(w) => vec![Some(w.clone())],
            None => worlds(instance_id)?.into_iter().map(Some).collect(),
        }
    } else {
        vec![None]
    };
    let recs = load_records(&inst, t);
    for world in places {
        let dir = match &world {
            Some(w) => game.join("saves").join(w).join("datapacks"),
            None => game.join(t.kind),
        };
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let raw = e.file_name().to_string_lossy().to_string();
            if raw.starts_with('.') {
                continue;
            }
            let (name, disabled) = match raw.strip_suffix(".disabled") {
                Some(n) => (n.to_string(), true),
                None => (raw, false),
            };
            let is_dir = e.path().is_dir();
            if t.is_mods() && !name.to_lowercase().ends_with(".jar") {
                continue;
            }
            if let Some(r) = recs.iter().find(|r| r.file_name == name && r.world == world) {
                out.push(InstalledMod { disabled, ..r.clone() });
            } else {
                let stem = name.rsplit_once('.').filter(|_| !is_dir).map(|(s, _)| s.to_string()).unwrap_or_else(|| name.clone());
                out.push(InstalledMod {
                    source: "local".into(),
                    project_id: String::new(),
                    title: stem,
                    icon_url: None,
                    file_name: name,
                    world: world.clone(),
                    disabled,
                    ..Default::default()
                });
            }
        }
    }
    out.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    Ok(out)
}

pub fn remove(instance_id: &str, t: &Target, file_name: &str) -> Result<()> {
    let inst = instances::get(instance_id)?;
    // Folder-style packs have no extension to check, so only reject anything path-like.
    let base = Path::new(file_name).file_name().and_then(|n| n.to_str()).unwrap_or_default();
    if base.is_empty() || base != file_name || base.starts_with('.') || file_name.contains('\\') {
        bail!("Unexpected file name '{file_name}'");
    }
    let dir = t.dir(&inst)?;
    for path in [dir.join(base), dir.join(format!("{base}.disabled"))] {
        if path.is_dir() {
            fs::remove_dir_all(&path)?;
        } else if path.exists() {
            fs::remove_file(&path)?;
        }
    }
    let mut recs = load_records(&inst, t);
    recs.retain(|r| !(r.file_name == base && r.world == t.world));
    save_records(&inst, t, &recs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_checked() {
        assert!(safe_file_name("sodium-0.6.jar", ".jar").is_ok());
        assert!(safe_file_name("../evil.jar", ".jar").is_err());
        assert!(safe_file_name("a/b.jar", ".jar").is_err());
        assert!(safe_file_name(".hidden.jar", ".jar").is_err());
        assert!(safe_file_name("notes.txt", ".jar").is_err());
        assert!(safe_file_name("Pack.ZIP", ".zip").is_ok());
        assert!(Target::new("datapacks", Some("../x")).is_err());
        assert!(Target::new("nope", None).is_err());
    }

    /// Searches Modrinth, installs Sodium (+ deps) into a temp instance, then removes it.
    #[test]
    #[ignore = "network"]
    fn modrinth_roundtrip() {
        let inst = instances::create("Mod Test", "1.21.4", "https://x.test/a.json", "fabric", None).unwrap();
        let res = (|| -> Result<()> {
            let t = Target::new("mods", None)?;
            let found = search("modrinth", &inst.id, &t, "sodium", 0, "relevance")?;
            let sodium = found.hits.iter().find(|h| h.title == "Sodium").ok_or_else(|| anyhow!("no Sodium"))?;
            let added = install("modrinth", &inst.id, &t, &sodium.id)?;
            assert!(added.iter().any(|m| m.title == "Sodium"));
            let listed = installed(&inst.id, &t)?;
            assert!(listed.iter().any(|m| m.title == "Sodium"));
            assert!(install("modrinth", &inst.id, &t, &sodium.id).is_err()); // already installed
            for m in listed {
                remove(&inst.id, &t, &m.file_name)?;
            }
            assert!(installed(&inst.id, &t)?.is_empty());
            Ok(())
        })();
        instances::delete(&inst.id).unwrap();
        res.unwrap();
    }

    /// Installs a resource pack, a shader pack and a data pack from Modrinth into a vanilla instance.
    #[test]
    #[ignore = "network"]
    fn packs_roundtrip() {
        let inst = instances::create("Pack Test", "1.21.4", "https://x.test/a.json", "vanilla", None).unwrap();
        let game = instances::game_dir(&inst.id).unwrap();
        fs::create_dir_all(game.join("saves/World One")).unwrap();
        let res = (|| -> Result<()> {
            for (kind, world) in [("resourcepacks", None), ("shaderpacks", None), ("datapacks", Some("World One"))] {
                let t = Target::new(kind, world)?;
                let found = search("modrinth", &inst.id, &t, "", 0, "downloads")?;
                let hit = found.hits.first().ok_or_else(|| anyhow!("no {kind}"))?;
                let added = install("modrinth", &inst.id, &t, &hit.id)?;
                println!("{kind}: {} -> {:?}", hit.title, added.iter().map(|a| &a.file_name).collect::<Vec<_>>());
                let listed = installed(&inst.id, &t)?;
                assert!(listed.iter().any(|m| m.project_id == hit.id), "{kind} not listed");
                assert!(game.join(match world { Some(w) => format!("saves/{w}/datapacks"), None => kind.to_string() }).read_dir()?.count() >= 1);
                for m in listed {
                    remove(&inst.id, &t, &m.file_name)?;
                }
                assert!(installed(&inst.id, &t)?.is_empty());
            }
            Ok(())
        })();
        instances::delete(&inst.id).unwrap();
        res.unwrap();
    }

    /// Disable, freeze, switch version and detect updates on a real Modrinth mod.
    #[test]
    #[ignore = "network"]
    fn manage_roundtrip() {
        let inst = instances::create("Manage Test", "1.21.4", "https://x.test/a.json", "fabric", None).unwrap();
        let t = Target::new("mods", None).unwrap();
        let res = (|| -> Result<()> {
            let added = install("modrinth", &inst.id, &t, "AANobbMI")?; // Sodium
            let sodium = added.iter().find(|m| m.title == "Sodium").ok_or_else(|| anyhow!("no sodium"))?.clone();
            assert!(sodium.url.as_deref().unwrap_or("").contains("modrinth.com/mod/sodium"));
            assert!(check_updates(&inst.id, &t)?.is_empty());

            set_enabled(&inst.id, &t, &sodium.file_name, false)?;
            let l = installed(&inst.id, &t)?;
            assert!(l.iter().any(|m| m.file_name == sodium.file_name && m.disabled));
            set_enabled(&inst.id, &t, &sodium.file_name, true)?;
            assert!(!installed(&inst.id, &t)?.iter().any(|m| m.disabled));

            let vs = versions(&inst.id, &t, "modrinth", "AANobbMI")?;
            assert!(vs.len() >= 2, "need two versions");
            let old = vs.last().unwrap();
            let changed = set_version(&inst.id, &t, &sodium.file_name, &old.id)?;
            assert_eq!(changed.file_id.as_deref(), Some(old.id.as_str()));
            let ups = check_updates(&inst.id, &t)?;
            assert!(ups.iter().any(|u| u.file_name == changed.file_name), "update expected");
            set_frozen(&inst.id, &t, &changed.file_name, true)?;
            assert!(check_updates(&inst.id, &t)?.is_empty());
            remove(&inst.id, &t, &changed.file_name)?;
            Ok(())
        })();
        instances::delete(&inst.id).unwrap();
        res.unwrap();
    }

    /// Needs, compat check, migration and hash-based recognition on real Modrinth data.
    #[test]
    #[ignore = "network"]
    fn options_roundtrip() {
        let a = instances::create("Options A", "1.21.4", "https://x.test/a.json", "fabric", None).unwrap();
        let b = instances::create("Options B", "1.21.4", "https://x.test/a.json", "fabric", None).unwrap();
        let t = Target::new("mods", None).unwrap();
        let res = (|| -> Result<()> {
            // Installing Sodium-adjacent mod with Fabric API dependency: Lithium has none; use Sodium Extra (needs Sodium).
            let found = search("modrinth", &a.id, &t, "sodium extra", 0, "downloads")?;
            let extra = found.hits.iter().find(|h| h.title == "Sodium Extra").ok_or_else(|| anyhow!("no Sodium Extra"))?;
            let added = install("modrinth", &a.id, &t, &extra.id)?;
            let parent = added.iter().find(|m| !m.dependency).unwrap();
            let dep = added.iter().find(|m| m.dependency).ok_or_else(|| anyhow!("no dependency installed"))?;
            assert_eq!(dep.needed_by, vec![parent.project_id.clone()]);
            assert_eq!(dependents(&a.id, &t, &dep.file_name)?, vec![parent.title.clone()]);
            remove(&a.id, &t, &parent.file_name)?;
            assert!(unused_dependencies(&a.id, &t)?.iter().any(|m| m.file_name == dep.file_name));

            // compat + migrate Sodium to another Minecraft version
            let (bad, _) = compat_check(&a.id, "1.21.1", "fabric")?;
            assert!(!bad.iter().any(|m| m.title == "Sodium"), "{bad:?}");
            let (bad_vanilla, _) = compat_check(&a.id, "1.21.1", "vanilla")?;
            assert!(bad_vanilla.iter().any(|m| m.title == "Sodium"));
            instances::update(&a.id, "Options A", "1.21.1", "https://x.test/a.json", "fabric", None)?;
            let report = migrate(&a.id, true)?;
            assert!(report.updated >= 1, "{report:?}");
            let jar = installed(&a.id, &t)?.into_iter().find(|m| m.title == "Sodium").unwrap();
            assert!(jar.file_name.contains("1.21.1"), "{}", jar.file_name);

            // hand-added file recognised by its hash
            let src = instances::game_dir(&a.id)?.join("mods").join(&jar.file_name);
            let dst_dir = instances::game_dir(&b.id)?.join("mods");
            fs::create_dir_all(&dst_dir)?;
            fs::copy(&src, dst_dir.join("mystery.jar"))?;
            assert_eq!(installed(&b.id, &t)?[0].source, "local");
            assert_eq!(adopt_local(&b.id)?, 1);
            let adopted = installed(&b.id, &t)?;
            assert_eq!(adopted[0].title, "Sodium");
            assert_eq!(adopted[0].source, "modrinth");
            Ok(())
        })();
        instances::delete(&a.id).unwrap();
        instances::delete(&b.id).unwrap();
        res.unwrap();
    }
}
