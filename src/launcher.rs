//! Downloads everything a Minecraft version needs and starts it (offline account for now).

use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
    io::{self, BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
};

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

const LAUNCHER_NAME: &str = "SolarClient";
const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");
const RUNTIME_INDEX: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
const ASSET_BASE: &str = "https://resources.download.minecraft.net";
const RUNTIME_PLATFORM: &str = if cfg!(windows) { "windows-x64" } else { "linux" };
/// Name Mojang's rules and native-library keys use for this system.
const OS_NAME: &str = if cfg!(windows) { "windows" } else { "linux" };
const CP_SEP: &str = if cfg!(windows) { ";" } else { ":" };
pub(crate) const JAVA_EXE: &str = if cfg!(windows) { "java.exe" } else { "java" };

/// Keeps console windows from flashing up when the launcher starts Java on Windows.
pub(crate) fn no_console(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}
static WORKERS: AtomicUsize = AtomicUsize::new(16);

static LAUNCHING: AtomicBool = AtomicBool::new(false);

// ---------------------------------------------------------------- JSON types

#[derive(Debug, Deserialize)]
struct VersionJson {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(rename = "mainClass")]
    main_class: String,
    #[serde(rename = "assetIndex")]
    asset_index: FileRef,
    assets: String,
    downloads: VersionDownloads,
    #[serde(default)]
    libraries: Vec<Library>,
    arguments: Option<Arguments>,
    #[serde(rename = "minecraftArguments")]
    minecraft_arguments: Option<String>,
    #[serde(rename = "javaVersion")]
    java_version: Option<JavaVersion>,
    logging: Option<Logging>,
}

#[derive(Debug, Deserialize)]
struct VersionDownloads {
    client: FileRef,
}

#[derive(Debug, Deserialize, Clone)]
struct FileRef {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    url: String,
    #[serde(default)]
    sha1: Option<String>,
    #[serde(default)]
    path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct JavaVersion {
    component: String,
}

#[derive(Debug, Deserialize)]
struct Logging {
    client: Option<LoggingClient>,
}

#[derive(Debug, Deserialize)]
struct LoggingClient {
    argument: String,
    file: FileRef,
}

#[derive(Debug, Deserialize)]
struct Library {
    name: String,
    /// Maven base URL, for libraries without a `downloads` block (Fabric).
    url: Option<String>,
    downloads: Option<LibDownloads>,
    rules: Option<Vec<Rule>>,
    natives: Option<HashMap<String, String>>,
    extract: Option<Extract>,
}

#[derive(Debug, Deserialize)]
struct LibDownloads {
    artifact: Option<FileRef>,
    classifiers: Option<HashMap<String, FileRef>>,
}

#[derive(Debug, Deserialize)]
struct Extract {
    #[serde(default)]
    exclude: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Rule {
    action: String,
    os: Option<OsRule>,
    features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Deserialize)]
struct OsRule {
    name: Option<String>,
    arch: Option<String>,
    version: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Arguments {
    #[serde(default)]
    game: Vec<Arg>,
    #[serde(default)]
    jvm: Vec<Arg>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Arg {
    Plain(String),
    Conditional {
        #[serde(default)]
        rules: Vec<Rule>,
        value: serde_json::Value,
    },
}

#[derive(Debug, Deserialize)]
struct AssetIndex {
    objects: HashMap<String, AssetObject>,
    #[serde(default)]
    r#virtual: bool,
    #[serde(default)]
    map_to_resources: bool,
}

#[derive(Debug, Deserialize)]
struct AssetObject {
    hash: String,
}

#[derive(Debug, Deserialize)]
struct RuntimeComponent {
    manifest: FileRef,
}

#[derive(Debug, Deserialize)]
struct RuntimeManifest {
    files: HashMap<String, RuntimeEntry>,
}

#[derive(Debug, Deserialize)]
struct RuntimeEntry {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    executable: bool,
    downloads: Option<RuntimeDownloads>,
    target: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RuntimeDownloads {
    raw: FileRef,
}

// ------------------------------------------------------------------- events

/// Where progress and game output go (the UI in the app, stdout in tests).
#[derive(Clone)]
pub struct Events(Arc<dyn Fn(&str, serde_json::Value) + Send + Sync>);

impl Events {
    pub fn new(f: impl Fn(&str, serde_json::Value) + Send + Sync + 'static) -> Self {
        Events(Arc::new(f))
    }

    pub fn emit(&self, name: &str, payload: impl Serialize) -> Result<(), ()> {
        (self.0)(name, serde_json::to_value(payload).map_err(|_| ())?);
        Ok(())
    }
}

#[derive(Clone, Serialize)]
struct Progress {
    stage: &'static str,
    done: usize,
    total: usize,
    message: String,
}

pub(crate) fn progress(app: &Events, stage: &'static str, done: usize, total: usize, message: &str) {
    let _ = app.emit(
        "launch-progress",
        Progress { stage, done, total, message: message.to_string() },
    );
}

// ------------------------------------------------------------------ helpers

pub(crate) fn data_root() -> Result<PathBuf> {
    let base = dirs::data_dir().ok_or_else(|| anyhow!("no data directory on this system"))?;
    Ok(base.join("solar-client"))
}

pub(crate) fn agent() -> ureq::Agent {
    ureq::Agent::new_with_defaults()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn download(agent: &ureq::Agent, url: &str, dest: &Path, sha1: Option<&str>) -> Result<()> {
    // Writes are atomic (.part then rename), so an existing file is complete.
    if dest.exists() {
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut tmp = dest.as_os_str().to_owned();
    tmp.push(".part");
    let tmp = PathBuf::from(tmp);

    let mut last_err = None;
    for _ in 0..3 {
        let attempt = (|| -> Result<()> {
            let resp = agent.get(url).call().with_context(|| format!("GET {url}"))?;
            let mut reader = resp.into_body().into_reader();
            let mut file = fs::File::create(&tmp)?;
            let mut hasher = Sha1::new();
            let mut buf = [0u8; 64 * 1024];
            loop {
                let n = io::Read::read(&mut reader, &mut buf)?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
                io::Write::write_all(&mut file, &buf[..n])?;
            }
            drop(file);
            if let Some(expected) = sha1 {
                let got = hex(&hasher.finalize());
                if !got.eq_ignore_ascii_case(expected) {
                    bail!("checksum mismatch for {url}: expected {expected}, got {got}");
                }
            }
            fs::rename(&tmp, dest)?;
            Ok(())
        })();
        match attempt {
            Ok(()) => return Ok(()),
            Err(e) => last_err = Some(e),
        }
    }
    let _ = fs::remove_file(&tmp);
    Err(last_err.unwrap())
}

fn fetch_json<T: serde::de::DeserializeOwned>(agent: &ureq::Agent, url: &str) -> Result<T> {
    Ok(agent
        .get(url)
        .call()
        .with_context(|| format!("GET {url}"))?
        .body_mut()
        .read_json()?)
}

struct Job {
    url: String,
    dest: PathBuf,
    sha1: Option<String>,
}

fn download_all(
    app: &Events,
    stage: &'static str,
    label: &str,
    agent: &ureq::Agent,
    jobs: Vec<Job>,
) -> Result<()> {
    // Files already on disk are complete (downloads are written atomically), so only queue the missing
    // ones. A normal launch then does no downloading and shows no download progress at all.
    let jobs: Vec<Job> = jobs.into_iter().filter(|j| !j.dest.exists()).collect();
    let total = jobs.len();
    if total == 0 {
        return Ok(());
    }
    progress(app, stage, 0, total, label);
    let queue = Mutex::new(VecDeque::from(jobs));
    let done = AtomicUsize::new(0);
    let failure: Mutex<Option<String>> = Mutex::new(None);

    thread::scope(|s| {
        for _ in 0..WORKERS.load(Ordering::Relaxed).min(total) {
            s.spawn(|| {
                loop {
                    if failure.lock().unwrap().is_some() {
                        break;
                    }
                    let Some(job) = queue.lock().unwrap().pop_front() else {
                        break;
                    };
                    match download(agent, &job.url, &job.dest, job.sha1.as_deref()) {
                        Ok(()) => {
                            let n = done.fetch_add(1, Ordering::SeqCst) + 1;
                            if n % 10 == 0 || n == total {
                                progress(app, stage, n, total, label);
                            }
                        }
                        Err(e) => {
                            *failure.lock().unwrap() = Some(format!("{e:#}"));
                            break;
                        }
                    }
                }
            });
        }
    });

    match failure.into_inner().unwrap() {
        Some(e) => bail!(e),
        None => Ok(()),
    }
}

// -------------------------------------------------------------------- rules

fn rule_matches(rule: &Rule) -> bool {
    if let Some(os) = &rule.os {
        if let Some(name) = &os.name {
            if name != OS_NAME {
                return false;
            }
        }
        if let Some(arch) = &os.arch {
            if arch != "x86_64" && arch != "amd64" {
                return false;
            }
        }
        if os.version.is_some() {
            return false;
        }
    }
    // No optional launcher features (demo mode, custom resolution, quick play) are enabled.
    if let Some(features) = &rule.features {
        if features.values().any(|enabled| *enabled) {
            return false;
        }
    }
    true
}

fn rules_allow(rules: &[Rule]) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        if rule_matches(rule) {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

fn expand_args(args: &[Arg], vars: &HashMap<&str, String>) -> Vec<String> {
    let mut out = Vec::new();
    for arg in args {
        let raw: Vec<String> = match arg {
            Arg::Plain(s) => vec![s.clone()],
            Arg::Conditional { rules, value } => {
                if !rules_allow(rules) {
                    continue;
                }
                match value {
                    serde_json::Value::String(s) => vec![s.clone()],
                    serde_json::Value::Array(a) => {
                        a.iter().filter_map(|v| v.as_str().map(String::from)).collect()
                    }
                    _ => vec![],
                }
            }
        };
        out.extend(raw.into_iter().map(|s| substitute(&s, vars)));
    }
    out
}

fn substitute(s: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = s.to_string();
    for (key, value) in vars {
        out = out.replace(&format!("${{{key}}}"), value);
    }
    out
}

fn offline_uuid(name: &str) -> String {
    let mut b = md5::compute(format!("OfflinePlayer:{name}")).0;
    b[6] = (b[6] & 0x0f) | 0x30;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = hex(&b);
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

// ------------------------------------------------------------------ runtime

/// Downloads Mojang's own Java runtime for this version into `runtimes/<component>`.
fn ensure_runtime(app: &Events, agent: &ureq::Agent, root: &Path, component: &str) -> Result<PathBuf> {
    let dir = root.join("runtimes").join(component);
    let java = dir.join("bin").join(JAVA_EXE);
    let marker = dir.join(".solar_ok");
    if marker.exists() && java.exists() {
        return Ok(java);
    }

    progress(app, "runtime", 0, 0, "Looking up Java runtime");
    let index: HashMap<String, HashMap<String, Vec<RuntimeComponent>>> =
        fetch_json(agent, RUNTIME_INDEX)?;
    let comp = index
        .get(RUNTIME_PLATFORM)
        .and_then(|p| p.get(component))
        .and_then(|c| c.first())
        .ok_or_else(|| anyhow!("Mojang has no Java runtime '{component}' for {RUNTIME_PLATFORM}"))?;
    let manifest: RuntimeManifest = fetch_json(agent, &comp.manifest.url)?;

    let mut jobs = Vec::new();
    let mut executables = Vec::new();
    let mut links = Vec::new();
    for (path, entry) in &manifest.files {
        let target = dir.join(path);
        match entry.kind.as_str() {
            "directory" => fs::create_dir_all(&target)?,
            "file" => {
                if let Some(d) = &entry.downloads {
                    jobs.push(Job {
                        url: d.raw.url.clone(),
                        dest: target.clone(),
                        sha1: d.raw.sha1.clone(),
                    });
                    if entry.executable {
                        executables.push(target);
                    }
                }
            }
            "link" => {
                if let Some(t) = &entry.target {
                    links.push((target, t.clone()));
                }
            }
            _ => {}
        }
    }
    download_all(app, "runtime", "Downloading Java runtime", agent, jobs)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, symlink};
        for exe in executables {
            fs::set_permissions(&exe, fs::Permissions::from_mode(0o755))?;
        }
        for (link, target) in links {
            if let Some(parent) = link.parent() {
                fs::create_dir_all(parent)?;
            }
            let _ = fs::remove_file(&link);
            symlink(target, link)?;
        }
    }

    if !java.exists() {
        bail!("Java runtime download finished but {} is missing", java.display());
    }
    fs::write(marker, "")?;
    Ok(java)
}

// ------------------------------------------------------------------ natives

fn extract_natives(jar: &Path, dest: &Path, exclude: &[String]) -> Result<()> {
    let mut archive = zip::ZipArchive::new(fs::File::open(jar)?)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.name().to_string();
        if entry.is_dir() || exclude.iter().any(|e| name.starts_with(e)) {
            continue;
        }
        let Some(rel) = entry.enclosed_name() else { continue };
        let out_path = dest.join(rel);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = fs::File::create(&out_path)?;
        io::copy(&mut entry, &mut out)?;
    }
    Ok(())
}

// ------------------------------------------------------------------- launch

/// Per-launch extras: which instance this is (for playtime/presence) and a Java override.
#[derive(Default, Clone)]
pub struct Opts {
    pub java: Option<String>,
    pub instance_id: Option<String>,
    pub label: String,
    /// Copy the shared options.txt in before launch and back after exit.
    pub shared_options: bool,
    /// (agent jar, mod jar) of the built-in Solar Client mod, when it should load.
    pub solar_mod: Option<(std::path::PathBuf, std::path::PathBuf)>,
    /// Per-instance overrides of the global settings.
    pub ov: crate::instances::InstanceSettings,
}

/// Launches an instance with its own version, loader, game directory and memory.
pub fn launch(app: Events, instance_id: String, username: String) -> Result<()> {
    let inst = crate::instances::get(&instance_id)?;
    let settings = crate::settings::load();
    if settings.auto_update_content {
        progress(&app, "version", 0, 0, "Updating mods");
        // Best effort: a failed update must never block playing.
        let _ = crate::mods::update_all(&instance_id);
    }
    let game_dir = crate::instances::game_dir(&instance_id)?;
    if inst.shared_options {
        if let Err(e) = crate::shared_options::pull(&game_dir) {
            eprintln!("shared options.txt: {e:#}");
        }
    }
    let memory = inst.memory_mb.unwrap_or_else(|| settings.effective_memory());
    let loader = match (&inst.loader[..], &inst.loader_version) {
        ("vanilla", _) | (_, None) => None,
        (kind, Some(v)) => Some((kind.to_string(), v.clone())),
    };
    let opts = Opts {
        java: inst.java_path.clone(),
        instance_id: Some(instance_id.clone()),
        label: format!("{} {}", inst.name, inst.version_id),
        shared_options: inst.shared_options,
        solar_mod: if inst.solar_mod && crate::solar_mod::supported(&inst.loader, &inst.version_id) {
            crate::solar_mod::prepare()
        } else {
            None
        },
        ov: inst.settings.clone(),
    };
    launch_with(app, inst.version_id, inst.version_url, username, memory, game_dir, loader, opts)?;
    let _ = crate::instances::touch_played(&instance_id);
    Ok(())
}

pub fn launch_with(
    app: Events,
    id: String,
    url: String,
    username: String,
    memory_mb: u32,
    game_dir: PathBuf,
    loader: Option<(String, String)>,
    opts: Opts,
) -> Result<()> {
    if !crate::auth::is_logged_in() && !valid_username(&username) {
        bail!("Username must be 3-16 characters: letters, digits or underscore");
    }
    if LAUNCHING.swap(true, Ordering::SeqCst) {
        bail!("A launch is already in progress");
    }
    let result = launch_inner(&app, &id, &url, &username, memory_mb, &game_dir, loader.as_ref().map(|(k, v)| (k.as_str(), v.as_str())), &opts);
    if result.is_err() {
        LAUNCHING.store(false, Ordering::SeqCst);
    }
    result
}

/// Runs a user-defined command through the shell in the game folder.
fn run_hook(cmd: &str, dir: &Path, opts: &Opts) -> io::Result<std::process::ExitStatus> {
    let (shell, flag) = if cfg!(windows) { ("cmd", "/C") } else { ("sh", "-c") };
    let mut c = Command::new(shell);
    no_console(&mut c)
        .arg(flag)
        .arg(cmd)
        .current_dir(dir)
        .env("INST_NAME", &opts.label)
        .env("INST_ID", opts.instance_id.clone().unwrap_or_default())
        .env("INST_DIR", dir)
        .status()
}

fn valid_username(name: &str) -> bool {
    (3..=16).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn launch_inner(
    app: &Events,
    id: &str,
    url: &str,
    username: &str,
    memory_mb: u32,
    game_dir: &Path,
    loader: Option<(&str, &str)>,
    opts: &Opts,
) -> Result<()> {
    let root = data_root()?;
    let agent = agent();
    let settings = crate::settings::load();
    WORKERS.store(settings.downloads as usize, Ordering::Relaxed);

    // 1. Version JSON
    progress(app, "version", 0, 0, "Reading version info");
    let json_path = root.join("versions").join(id).join(format!("{id}.json"));
    if !json_path.exists() {
        download(&agent, url, &json_path, None)?;
    }
    let mut raw: serde_json::Value = serde_json::from_slice(&fs::read(&json_path)?)
        .with_context(|| format!("parsing {}", json_path.display()))?;
    // Java is needed this early only when a loader installer has to run.
    let vanilla_component = raw["javaVersion"]["component"].as_str().unwrap_or("jre-legacy").to_string();
    let java_override = opts.java.clone().filter(|p| !p.is_empty()).or_else(|| Some(settings.java_path.clone()).filter(|p| !p.is_empty()));
    let mut early_java: Option<(String, PathBuf)> = None;
    if let Some((kind, loader_version)) = loader {
        progress(app, "version", 0, 0, &format!("Reading {} profile", crate::loaders::pretty(kind)));
        let profile = match kind {
            "fabric" => crate::loaders::fabric_profile(&root, id, loader_version)?,
            "quilt" => crate::loaders::quilt_profile(&root, id, loader_version)?,
            "forge" | "neoforge" => {
                let java = match &java_override {
                    Some(p) => PathBuf::from(p),
                    None => {
                        let p = ensure_runtime(app, &agent, &root, &vanilla_component)?;
                        early_java = Some((vanilla_component.clone(), p.clone()));
                        p
                    }
                };
                // The installer patches the vanilla jar, so make sure it is there first.
                let client = root.join("versions").join(id).join(format!("{id}.jar"));
                if !client.exists() {
                    let dl = &raw["downloads"]["client"];
                    if let Some(u) = dl["url"].as_str() {
                        progress(app, "version", 0, 0, "Downloading the game jar");
                        download(&agent, u, &client, dl["sha1"].as_str())?;
                    }
                }
                crate::loaders::installer_profile(app, &root, kind, id, loader_version, &java)?
            }
            other => bail!("Unknown loader '{other}'"),
        };
        raw = crate::loaders::merge(raw, profile)?;
    }
    let version: VersionJson = serde_json::from_value(raw)
        .with_context(|| format!("parsing version info for {id}"))?;

    // 2. Client jar, libraries, logging config
    let libs_dir = root.join("libraries");
    let client_jar = root.join("versions").join(id).join(format!("{id}.jar"));
    let mut jobs = vec![Job {
        url: version.downloads.client.url.clone(),
        dest: client_jar.clone(),
        sha1: version.downloads.client.sha1.clone(),
    }];
    let mut classpath: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut native_jars: Vec<(PathBuf, Vec<String>)> = Vec::new();

    for lib in &version.libraries {
        if !rules_allow(lib.rules.as_deref().unwrap_or(&[])) {
            continue;
        }
        let Some(dl) = &lib.downloads else {
            // Maven-style library (Fabric): only a name and a repository URL.
            if let Some(base) = &lib.url {
                let path = crate::loaders::maven_path(&lib.name)?;
                let dest = libs_dir.join(&path);
                if seen.insert(crate::loaders::lib_key(&lib.name)) {
                    jobs.push(Job { url: format!("{}/{path}", base.trim_end_matches('/')), dest: dest.clone(), sha1: None });
                    classpath.push(dest);
                }
            }
            continue;
        };
        if let Some(art) = &dl.artifact {
            if let Some(path) = &art.path {
                let dest = libs_dir.join(path);
                if seen.insert(crate::loaders::lib_key(&lib.name)) {
                    if art.url.is_empty() {
                        // Built by a loader installer rather than downloaded.
                        if !dest.exists() {
                            bail!("{} is missing. Delete the loader's folder under versions/ and launch again to reinstall it.", lib.name);
                        }
                    } else {
                        jobs.push(Job { url: art.url.clone(), dest: dest.clone(), sha1: art.sha1.clone() });
                    }
                    classpath.push(dest);
                }
            }
        }
        if let (Some(natives), Some(classifiers)) = (&lib.natives, &dl.classifiers) {
            if let Some(key) = natives.get(OS_NAME) {
                let key = key.replace("${arch}", "64");
                if let Some(nat) = classifiers.get(&key) {
                    if let Some(path) = &nat.path {
                        let dest = libs_dir.join(path);
                        jobs.push(Job { url: nat.url.clone(), dest: dest.clone(), sha1: nat.sha1.clone() });
                        let exclude = lib.extract.as_ref().map(|e| e.exclude.clone()).unwrap_or_default();
                        native_jars.push((dest, exclude));
                    }
                }
            }
        }
    }
    classpath.push(client_jar);

    let mut log_arg = None;
    if let Some(client) = version.logging.as_ref().and_then(|l| l.client.as_ref()) {
        let name = client.file.id.clone().unwrap_or_else(|| "client-log.xml".into());
        let dest = root.join("assets").join("log_configs").join(name);
        jobs.push(Job {
            url: client.file.url.clone(),
            dest: dest.clone(),
            sha1: client.file.sha1.clone(),
        });
        log_arg = Some(client.argument.replace("${path}", &dest.to_string_lossy()));
    }
    download_all(app, "libraries", "Downloading game files", &agent, jobs)?;

    // 3. Natives (old versions ship them as classifier jars)
    let natives_dir = root.join("natives").join(id);
    if !native_jars.is_empty() {
        let _ = fs::remove_dir_all(&natives_dir);
        fs::create_dir_all(&natives_dir)?;
        for (jar, exclude) in &native_jars {
            extract_natives(jar, &natives_dir, exclude)?;
        }
    }
    fs::create_dir_all(&natives_dir)?;

    // 4. Assets
    progress(app, "assets", 0, 0, "Reading asset index");
    let assets_dir = root.join("assets");
    let index_path = assets_dir.join("indexes").join(format!("{}.json", version.asset_index.id.as_deref().unwrap_or(&version.assets)));
    download(&agent, &version.asset_index.url, &index_path, version.asset_index.sha1.as_deref())?;
    let index: AssetIndex = serde_json::from_slice(&fs::read(&index_path)?)?;
    let asset_jobs: Vec<Job> = index
        .objects
        .values()
        .map(|o| {
            let prefix = &o.hash[..2];
            Job {
                url: format!("{ASSET_BASE}/{prefix}/{}", o.hash),
                dest: assets_dir.join("objects").join(prefix).join(&o.hash),
                sha1: Some(o.hash.clone()),
            }
        })
        .collect();
    download_all(app, "assets", "Downloading assets", &agent, asset_jobs)?;

    let game_dir = game_dir.to_path_buf();
    fs::create_dir_all(&game_dir)?;
    let mut assets_root = assets_dir.clone();
    let mut game_assets = assets_dir.join("virtual").join(&version.assets);
    if index.r#virtual || index.map_to_resources {
        let target = if index.map_to_resources { game_dir.join("resources") } else { game_assets.clone() };
        for (name, obj) in &index.objects {
            let src = assets_dir.join("objects").join(&obj.hash[..2]).join(&obj.hash);
            let dst = target.join(name);
            if !dst.exists() {
                if let Some(p) = dst.parent() {
                    fs::create_dir_all(p)?;
                }
                fs::copy(&src, &dst)?;
            }
        }
        if index.map_to_resources {
            game_assets = game_dir.join("resources");
        } else {
            assets_root = assets_dir.clone();
        }
    }

    // 5. Java runtime
    let component = version
        .java_version
        .as_ref()
        .map(|j| j.component.clone())
        .unwrap_or_else(|| "jre-legacy".into());
    let java = match java_override {
        Some(p) => PathBuf::from(p),
        None => match early_java {
            Some((c, p)) if c == component => p,
            _ => ensure_runtime(app, &agent, &root, &component)?,
        },
    };

    // 6. Arguments
    progress(app, "starting", 0, 0, "Starting game");
    let cp = classpath
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(CP_SEP);
    // Logged in with Microsoft: real profile and token. Otherwise an offline account.
    let (player_name, player_uuid, token, user_type) = match crate::auth::launch_session()? {
        Some(a) => (a.name, a.uuid, a.token, "msa"),
        None => (username.to_string(), offline_uuid(username), "0".to_string(), "legacy"),
    };
    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("natives_directory", natives_dir.to_string_lossy().into_owned());
    vars.insert("launcher_name", LAUNCHER_NAME.into());
    vars.insert("launcher_version", LAUNCHER_VERSION.into());
    vars.insert("classpath", cp);
    vars.insert("auth_player_name", player_name);
    // Forge and NeoForge expect the vanilla version here (their module scanner skips `<version>.jar`).
    let forge_like = matches!(loader, Some(("forge" | "neoforge", _)));
    vars.insert("version_name", if forge_like { id.to_string() } else { version.id.clone() });
    vars.insert("library_directory", libs_dir.to_string_lossy().into_owned());
    vars.insert("classpath_separator", CP_SEP.into());
    vars.insert("game_directory", game_dir.to_string_lossy().into_owned());
    vars.insert("assets_root", assets_root.to_string_lossy().into_owned());
    vars.insert("assets_index_name", version.assets.clone());
    vars.insert("auth_uuid", player_uuid);
    vars.insert("auth_access_token", token.clone());
    vars.insert("auth_session", token);
    vars.insert("clientid", String::new());
    vars.insert("auth_xuid", String::new());
    vars.insert("user_type", user_type.into());
    vars.insert("version_type", version.kind.clone());
    vars.insert("user_properties", "{}".into());
    vars.insert("game_assets", game_assets.to_string_lossy().into_owned());

    let (mut jvm_args, game_args) = match (&version.arguments, &version.minecraft_arguments) {
        (Some(a), _) => (expand_args(&a.jvm, &vars), expand_args(&a.game, &vars)),
        (None, Some(legacy)) => {
            let game = legacy.split_whitespace().map(|s| substitute(s, &vars)).collect();
            let jvm = vec![
                format!("-Djava.library.path={}", natives_dir.display()),
                "-cp".into(),
                vars["classpath"].clone(),
            ];
            (jvm, game)
        }
        (None, None) => bail!("version JSON has no launch arguments"),
    };
    let mut front = vec![format!("-Xmx{memory_mb}M")];
    if opts.ov.optimized_jvm.unwrap_or(settings.optimized_jvm) {
        front.extend(
            [
                "-XX:+UnlockExperimentalVMOptions",
                "-XX:+UseG1GC",
                "-XX:G1NewSizePercent=20",
                "-XX:G1ReservePercent=20",
                "-XX:MaxGCPauseMillis=50",
                "-XX:G1HeapRegionSize=32M",
            ]
            .map(String::from),
        );
    }
    if let Some((agent, modjar)) = &opts.solar_mod {
        front.push(format!("-javaagent:{}={}", agent.display(), modjar.display()));
    }
    front.extend(opts.ov.jvm_args.as_deref().unwrap_or(&settings.jvm_args).split_whitespace().map(String::from));
    jvm_args.splice(0..0, front);
    if let Some(arg) = log_arg {
        jvm_args.push(arg);
    }
    let mut game_args = game_args;
    let fullscreen = opts.ov.fullscreen.unwrap_or(settings.fullscreen);
    let (width, height) = (opts.ov.width.unwrap_or(settings.width), opts.ov.height.unwrap_or(settings.height));
    if fullscreen {
        game_args.push("--fullscreen".into());
    } else if width > 0 && height > 0 {
        game_args.extend(["--width".into(), width.to_string(), "--height".into(), height.to_string()]);
    }
    if let Some(extra) = &opts.ov.game_args {
        game_args.extend(extra.split_whitespace().map(String::from));
    }

    // The player's own pre-launch command; a failure cancels the launch.
    if let Some(cmd) = &opts.ov.pre_launch {
        progress(app, "starting", 0, 0, "Running the pre-launch command");
        let status = run_hook(cmd, &game_dir, opts).with_context(|| "running the pre-launch command")?;
        if !status.success() {
            bail!("The pre-launch command failed ({status}). Launch cancelled.");
        }
    }
    if loader.is_some() {
        let _ = fs::create_dir_all(game_dir.join("mods"));
    }

    // 7. Spawn
    let mut spawn = Command::new(&java);
    no_console(&mut spawn);
    let mut child = spawn
        .args(&jvm_args)
        .arg(&version.main_class)
        .args(&game_args)
        .current_dir(&game_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("starting {}", java.display()))?;

    for stream in [
        child.stdout.take().map(|s| Box::new(s) as Box<dyn io::Read + Send>),
        child.stderr.take().map(|s| Box::new(s) as Box<dyn io::Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let app = app.clone();
        thread::spawn(move || {
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                let _ = app.emit("game-log", line);
            }
        });
    }

    let app2 = app.clone();
    let opts2 = opts.clone();
    let game_dir_exit = game_dir.clone();
    let started = std::time::Instant::now();
    crate::discord::playing(&opts.label);
    thread::spawn(move || {
        let code = child.wait().ok().and_then(|s| s.code());
        LAUNCHING.store(false, Ordering::SeqCst);
        crate::discord::idle();
        if opts2.shared_options {
            let _ = crate::shared_options::push(&game_dir_exit);
        }
        if let Some(cmd) = &opts2.ov.post_exit {
            let _ = run_hook(cmd, &game_dir_exit, &opts2);
        }
        if let Some(id) = &opts2.instance_id {
            let _ = crate::instances::add_playtime(id, started.elapsed().as_secs());
        }
        let _ = app2.emit("game-exit", code);
    });

    progress(app, "running", 0, 0, "Game running");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Downloads a real version and starts the JVM; needs network and ~hundreds of MB.
    /// Run: SOLAR_TEST_VERSION=1.21.4 cargo test launch_real -- --ignored --nocapture
    #[test]
    #[ignore = "network, large download"]
    fn launch_real() {
        let want = std::env::var("SOLAR_TEST_VERSION").expect("set SOLAR_TEST_VERSION");
        let manifest = crate::manifest::fetch().unwrap();
        let v = manifest.versions.iter().find(|v| v.id == want).expect("unknown version");
        let events = Events::new(|name, payload| match name {
            "launch-progress" => println!("[progress] {payload}"),
            _ => println!("[{name}] {payload}"),
        });
        launch_with(events, v.id.clone(), v.url.clone(), "SolarTest".into(), 1024, data_root().unwrap().join("game"), None, Opts::default()).unwrap();
        // Give the JVM time to start and print, then stop.
        std::thread::sleep(std::time::Duration::from_secs(25));
    }

    /// Same as above but through an instance (own game dir). Needs SOLAR_TEST_VERSION.
    #[test]
    #[ignore = "network, large download"]
    fn launch_instance() {
        let want = std::env::var("SOLAR_TEST_VERSION").expect("set SOLAR_TEST_VERSION");
        let manifest = crate::manifest::fetch().unwrap();
        let v = manifest.versions.iter().find(|v| v.id == want).expect("unknown version");
        let loader = std::env::var("SOLAR_TEST_LOADER").unwrap_or_else(|_| "vanilla".into());
        let inst = crate::instances::create("Launch Test", &v.id, &v.url, &loader, Some(1024)).unwrap();
        let events = Events::new(|name, payload| {
            if name == "game-log" {
                let line = payload.to_string();
                if ["Loading Minecraft", "olar", "ixin", "Fabric", "Quilt", "orge", "ModLauncher", "Exception", "ERROR", "FATAL"].iter().any(|k| line.contains(k)) {
                    println!("[game] {line}");
                }
            } else {
                println!("[{name}] {payload}");
            }
        });
        let res = launch(events, inst.id.clone(), "SolarTest".into());
        std::thread::sleep(std::time::Duration::from_secs(20));
        let game = crate::instances::game_dir(&inst.id).unwrap();
        let has_files = std::fs::read_dir(&game).map(|d| d.count() > 0).unwrap_or(false);
        let played = crate::instances::get(&inst.id).unwrap().last_played.is_some();
        crate::instances::delete(&inst.id).unwrap();
        res.unwrap();
        assert!(has_files, "game dir stayed empty");
        assert!(played, "last_played not set");
    }
}
