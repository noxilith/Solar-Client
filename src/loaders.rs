//! Mod loader support. Fabric and Quilt profiles come from their meta APIs; Forge and NeoForge are
//! installed by running their official installer headless. All are merged onto the vanilla version
//! JSON (`inheritsFrom`).

use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};

const META: &str = "https://meta.fabricmc.net/v2/versions/loader";
const QUILT_META: &str = "https://meta.quiltmc.org/v3/versions/loader";
const FORGE_PROMOS: &str = "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
const NEOFORGE_VERSIONS: &str = "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge";

/// Loaders a player can pick besides vanilla.
pub const ALL: &[&str] = &["fabric", "quilt", "forge", "neoforge"];

pub fn pretty(loader: &str) -> &'static str {
    match loader {
        "fabric" => "Fabric",
        "quilt" => "Quilt",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        _ => "Vanilla",
    }
}

/// Newest recommended loader build for a Minecraft version (this needs the network).
pub fn latest(loader: &str, mc_version: &str) -> Result<String> {
    match loader {
        "fabric" => latest_fabric(mc_version),
        "quilt" => latest_quilt(mc_version),
        "forge" => latest_forge(mc_version),
        "neoforge" => latest_neoforge(mc_version),
        other => bail!("Unknown loader '{other}'"),
    }
}


fn get_json(url: &str) -> Result<Value> {
    Ok(ureq::get(url)
        .call()
        .with_context(|| format!("GET {url}"))?
        .body_mut()
        .read_json()?)
}

/// Newest stable Fabric loader for a Minecraft version.
pub fn latest_fabric(mc_version: &str) -> Result<String> {
    let url = format!("{META}/{mc_version}");
    let list = match get_json(&url) {
        Ok(v) => v,
        Err(e) if e.to_string().contains("400") || e.to_string().contains("404") => Value::Null,
        Err(e) => return Err(e),
    };
    let entries = list.as_array().cloned().unwrap_or_default();
    let pick = entries
        .iter()
        .find(|e| e["loader"]["stable"].as_bool() == Some(true))
        .or_else(|| entries.first())
        .and_then(|e| e["loader"]["version"].as_str());
    match pick {
        Some(v) => Ok(v.to_string()),
        None => bail!("Fabric does not support Minecraft {mc_version}"),
    }
}

fn latest_quilt(mc_version: &str) -> Result<String> {
    let list = match get_json(&format!("{QUILT_META}/{mc_version}")) {
        Ok(v) => v,
        Err(e) if e.to_string().contains("400") || e.to_string().contains("404") => Value::Null,
        Err(e) => return Err(e),
    };
    let entries = list.as_array().cloned().unwrap_or_default();
    let versions: Vec<&str> = entries.iter().filter_map(|e| e["loader"]["version"].as_str()).collect();
    versions
        .iter()
        .find(|v| !v.contains('-'))
        .or_else(|| versions.first())
        .map(|v| v.to_string())
        .ok_or_else(|| anyhow!("Quilt does not support Minecraft {mc_version}"))
}

fn latest_forge(mc_version: &str) -> Result<String> {
    let promos = get_json(FORGE_PROMOS)?;
    let p = &promos["promos"];
    p[format!("{mc_version}-recommended")]
        .as_str()
        .or_else(|| p[format!("{mc_version}-latest")].as_str())
        .map(String::from)
        .ok_or_else(|| anyhow!("Forge does not support Minecraft {mc_version}"))
}

/// NeoForge numbers its builds after the Minecraft version: 1.21.1 -> 21.1.x, 26.3 -> 26.3.x.
fn neoforge_prefix(mc_version: &str) -> String {
    let parts: Vec<&str> = mc_version.split('.').collect();
    let mut rest: Vec<&str> = if parts.first() == Some(&"1") { parts[1..].to_vec() } else { parts.clone() };
    if rest.len() == 1 {
        rest.push("0");
    }
    format!("{}.", rest.join("."))
}

fn latest_neoforge(mc_version: &str) -> Result<String> {
    let list = get_json(NEOFORGE_VERSIONS)?;
    let prefix = neoforge_prefix(mc_version);
    let all: Vec<&str> = list["versions"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let matching: Vec<&str> = all.iter().copied().filter(|v| v.starts_with(&prefix)).collect();
    // Stable builds win over beta ones; the list is oldest first.
    matching
        .iter()
        .rev()
        .find(|v| !v.contains("beta") && !v.contains("alpha"))
        .or_else(|| matching.last())
        .map(|v| v.to_string())
        .ok_or_else(|| anyhow!("NeoForge does not support Minecraft {mc_version}"))
}

/// The Quilt launch profile, cached under `versions/<mc>/`.
pub fn quilt_profile(root: &Path, mc_version: &str, loader: &str) -> Result<Value> {
    let cache = root.join("versions").join(mc_version).join(format!("quilt-{loader}.json"));
    if let Ok(bytes) = fs::read(&cache) {
        if let Ok(v) = serde_json::from_slice(&bytes) {
            return Ok(v);
        }
    }
    let v = get_json(&format!("{QUILT_META}/{mc_version}/{loader}/profile/json"))?;
    if v["mainClass"].as_str().is_none() {
        bail!("Quilt sent an invalid profile");
    }
    fs::create_dir_all(cache.parent().unwrap())?;
    fs::write(&cache, serde_json::to_vec(&v)?)?;
    Ok(v)
}

fn installer_url(kind: &str, mc_version: &str, ver: &str) -> String {
    match kind {
        "forge" => format!("https://maven.minecraftforge.net/net/minecraftforge/forge/{mc_version}-{ver}/forge-{mc_version}-{ver}-installer.jar"),
        _ => format!("https://maven.neoforged.net/releases/net/neoforged/neoforge/{ver}/neoforge-{ver}-installer.jar"),
    }
}

/// Possible ids of the version the installer writes under `versions/`.
fn installed_ids(kind: &str, mc_version: &str, ver: &str) -> Vec<String> {
    match kind {
        "forge" => vec![format!("{mc_version}-forge-{ver}"), format!("{mc_version}-forge{mc_version}-{ver}")],
        _ => vec![format!("neoforge-{ver}")],
    }
}

/// Runs the official Forge/NeoForge installer once and returns the launch profile it produced.
/// The installer downloads libraries and runs its patch processors, which can take a few minutes.
pub fn installer_profile(
    app: &crate::launcher::Events,
    root: &Path,
    kind: &str,
    mc_version: &str,
    ver: &str,
    java: &Path,
) -> Result<Value> {
    let marker_dir = root.join("loader-installs");
    let marker = marker_dir.join(format!("{kind}-{mc_version}-{ver}.txt"));
    let read_profile = |id: &str| -> Option<Value> {
        let bytes = fs::read(root.join("versions").join(id).join(format!("{id}.json"))).ok()?;
        serde_json::from_slice(&bytes).ok()
    };
    if let Ok(id) = fs::read_to_string(&marker) {
        if let Some(p) = read_profile(id.trim()) {
            return Ok(p);
        }
    }

    let name = kind_name(kind);
    crate::launcher::progress(app, "version", 0, 0, &format!("Downloading the {name} installer"));
    let installer = root.join("loader-cache").join(format!("{kind}-{mc_version}-{ver}-installer.jar"));
    crate::launcher::download(&crate::launcher::agent(), &installer_url(kind, mc_version, ver), &installer, None)
        .with_context(|| format!("{name} {ver} has no installer for Minecraft {mc_version}"))?;

    // The installer insists on finding a launcher profile file in the target folder.
    let profiles = root.join("launcher_profiles.json");
    if !profiles.exists() {
        fs::write(&profiles, br#"{"profiles":{},"settings":{},"version":3}"#)?;
    }
    let before: std::collections::HashSet<String> = fs::read_dir(root.join("versions"))
        .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect())
        .unwrap_or_default();

    crate::launcher::progress(app, "version", 0, 0, &format!("Installing {name} {ver} (a few minutes the first time)"));
    let mut inst_cmd = Command::new(java);
    crate::launcher::no_console(&mut inst_cmd);
    let mut child = inst_cmd
        .arg("-jar")
        .arg(&installer)
        .arg("--installClient")
        .arg(root)
        .current_dir(root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("starting {}", java.display()))?;
    let stderr = child.stderr.take();
    let tail = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let t2 = tail.clone();
    let err_thread = std::thread::spawn(move || {
        if let Some(e) = stderr {
            for line in BufReader::new(e).lines().map_while(Result::ok) {
                let mut t = t2.lock().unwrap();
                t.push(line);
                if t.len() > 30 {
                    t.remove(0);
                }
            }
        }
    });
    if let Some(out) = child.stdout.take() {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            let mut t = tail.lock().unwrap();
            t.push(line.clone());
            if t.len() > 30 {
                t.remove(0);
            }
            drop(t);
            let short: String = line.chars().take(80).collect();
            if !short.trim().is_empty() {
                crate::launcher::progress(app, "version", 0, 0, &format!("{name}: {short}"));
            }
        }
    }
    let status = child.wait()?;
    let _ = err_thread.join();
    if !status.success() {
        let log = tail.lock().unwrap().join("\n");
        bail!("The {name} installer failed ({status}). Last output:\n{log}");
    }

    let after: Vec<String> = fs::read_dir(root.join("versions"))
        .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect())
        .unwrap_or_default();
    let mut candidates = installed_ids(kind, mc_version, ver);
    candidates.extend(after.into_iter().filter(|d| !before.contains(d) && d.to_lowercase().contains(kind)));
    for id in candidates {
        if let Some(p) = read_profile(&id) {
            fs::create_dir_all(&marker_dir)?;
            fs::write(&marker, &id)?;
            return Ok(p);
        }
    }
    bail!("The {name} installer finished but did not create a launch profile")
}

fn kind_name(kind: &str) -> &'static str {
    pretty(kind)
}

/// Path inside the data folder where the installers keep things, for cleanup tooling.
#[allow(dead_code)]
pub fn cache_dir(root: &Path) -> PathBuf {
    root.join("loader-cache")
}

/// The Fabric launch profile, cached under `versions/<mc>/`.
pub fn fabric_profile(root: &Path, mc_version: &str, loader: &str) -> Result<Value> {
    let cache = root.join("versions").join(mc_version).join(format!("fabric-{loader}.json"));
    if let Ok(bytes) = fs::read(&cache) {
        if let Ok(v) = serde_json::from_slice(&bytes) {
            return Ok(v);
        }
    }
    let v = get_json(&format!("{META}/{mc_version}/{loader}/profile/json"))?;
    if v["mainClass"].as_str().is_none() {
        bail!("Fabric sent an invalid profile");
    }
    fs::create_dir_all(cache.parent().unwrap())?;
    fs::write(&cache, serde_json::to_vec(&v)?)?;
    Ok(v)
}

/// Applies a child profile (e.g. Fabric) on top of its parent (vanilla) version JSON.
pub fn merge(parent: Value, child: Value) -> Result<Value> {
    let Value::Object(mut out) = parent else { return Err(anyhow!("version JSON is not an object")) };
    let Value::Object(child) = child else { return Err(anyhow!("profile JSON is not an object")) };

    for (key, value) in child {
        match key.as_str() {
            "inheritsFrom" => {}
            "libraries" => {
                // Child libraries first so they win when both sides ship the same artifact.
                let mut libs = value.as_array().cloned().unwrap_or_default();
                libs.extend(out.get("libraries").and_then(Value::as_array).cloned().unwrap_or_default());
                out.insert(key, Value::Array(libs));
            }
            "arguments" => {
                let mut args = out.get("arguments").cloned().unwrap_or_else(|| json!({}));
                for part in ["game", "jvm"] {
                    let mut merged = args[part].as_array().cloned().unwrap_or_default();
                    merged.extend(value[part].as_array().cloned().unwrap_or_default());
                    args[part] = Value::Array(merged);
                }
                out.insert(key, args);
            }
            _ => {
                out.insert(key, value);
            }
        }
    }
    Ok(Value::Object(out))
}

/// `group:artifact:version[:classifier]` -> maven repository path.
pub fn maven_path(name: &str) -> Result<String> {
    let parts: Vec<&str> = name.split(':').collect();
    if parts.len() < 3 {
        bail!("bad library name {name}");
    }
    let (group, artifact, version) = (parts[0].replace('.', "/"), parts[1], parts[2]);
    let classifier = parts.get(3).map(|c| format!("-{c}")).unwrap_or_default();
    Ok(format!("{group}/{artifact}/{version}/{artifact}-{version}{classifier}.jar"))
}

/// `group:artifact[:classifier]`, the identity of a library regardless of version.
pub fn lib_key(name: &str) -> String {
    let p: Vec<&str> = name.split(':').collect();
    match p.as_slice() {
        [g, a, _, c, ..] => format!("{g}:{a}:{c}"),
        [g, a, ..] => format!("{g}:{a}"),
        _ => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maven_paths() {
        assert_eq!(
            maven_path("net.fabricmc:fabric-loader:0.16.9").unwrap(),
            "net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar"
        );
        assert_eq!(
            maven_path("org.lwjgl:lwjgl:3.3.3:natives-linux").unwrap(),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar"
        );
        assert_eq!(lib_key("org.ow2.asm:asm:9.7"), "org.ow2.asm:asm");
        assert_eq!(lib_key("org.lwjgl:lwjgl:3.3.3:natives-linux"), "org.lwjgl:lwjgl:natives-linux");
    }

    #[test]
    fn merges_profiles() {
        let parent = json!({"id":"1.21.4","mainClass":"A","libraries":[{"name":"p:p:1"}],
            "arguments":{"game":["--a"],"jvm":["-x"]},"assets":"19"});
        let child = json!({"id":"fabric-loader-0.1-1.21.4","inheritsFrom":"1.21.4","mainClass":"B",
            "libraries":[{"name":"c:c:1"}],"arguments":{"game":["--b"],"jvm":[]}});
        let m = merge(parent, child).unwrap();
        assert_eq!(m["mainClass"], "B");
        assert_eq!(m["assets"], "19");
        assert_eq!(m["libraries"][0]["name"], "c:c:1");
        assert_eq!(m["libraries"][1]["name"], "p:p:1");
        assert_eq!(m["arguments"]["game"], json!(["--a", "--b"]));
        assert_eq!(m["arguments"]["jvm"], json!(["-x"]));
        assert!(m.get("inheritsFrom").is_none());
    }

    #[test]
    fn neoforge_prefixes() {
        assert_eq!(neoforge_prefix("1.21.1"), "21.1.");
        assert_eq!(neoforge_prefix("1.21"), "21.0.");
        assert_eq!(neoforge_prefix("26.3"), "26.3.");
        assert_eq!(neoforge_prefix("26.1.2"), "26.1.2.");
    }

    #[test]
    #[ignore = "network"]
    fn latest_builds() {
        for (loader, mc) in [("fabric", "1.21.4"), ("quilt", "1.21.4"), ("forge", "1.21.4"), ("neoforge", "1.21.4"), ("forge", "1.20.1"), ("neoforge", "1.21.1")] {
            let v = latest(loader, mc).unwrap_or_else(|e| format!("ERR {e}"));
            println!("{loader} {mc} -> {v}");
            assert!(!v.starts_with("ERR"), "{loader} {mc}");
        }
        assert!(latest("forge", "9.9.9").is_err());
        println!("neoforge 26.3 -> {:?}", latest("neoforge", "26.3"));
        println!("quilt 26.3 -> {:?}", latest("quilt", "26.3"));
        println!("forge 26.3 -> {:?}", latest("forge", "26.3"));
    }

    #[test]
    #[ignore = "network"]
    fn fabric_meta() {
        let lv = latest_fabric("1.21.4").unwrap();
        let p = fabric_profile(&std::env::temp_dir().join("solar-fabric-test"), "1.21.4", &lv).unwrap();
        assert!(p["mainClass"].as_str().unwrap().contains("Knot"));
        assert!(latest_fabric("1.2.5").is_err());
    }
}
