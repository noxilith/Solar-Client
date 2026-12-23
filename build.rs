use std::{env, fs};

fn main() {
    // The built-in mod and agent jars are embedded when present (scripts/build-solar-mod.sh); a plain
    // `cargo build` without them still works and simply ships without the mod.
    println!("cargo:rerun-if-changed=assets/solar-mod");
    for name in ["solar-agent.jar", "solarclient-mod.jar"] {
        let path = std::path::Path::new("assets/solar-mod").join(name);
        if !path.exists() {
            let _ = fs::create_dir_all("assets/solar-mod");
            let _ = fs::write(&path, b"");
        }
    }
    // Official builds embed the CurseForge API key so players don't need their own.
    // Set SOLAR_CF_KEY in the environment, or put `SOLAR_CF_KEY=...` in a gitignored `.env` file.
    println!("cargo:rerun-if-changed=.env");
    println!("cargo:rerun-if-env-changed=SOLAR_CF_KEY");
    let from_env = env::var("SOLAR_CF_KEY").ok();
    let from_file = fs::read_to_string(".env").ok().and_then(|text| {
        text.lines().find_map(|l| l.trim().strip_prefix("SOLAR_CF_KEY=").map(|v| v.trim().trim_matches('"').to_string()))
    });
    // The Azure client ID is public (it identifies the app, it is not a secret), so embedding it is safe.
    println!("cargo:rerun-if-env-changed=SOLAR_MS_CLIENT_ID");
    let dotenv = |name: &str| {
        fs::read_to_string(".env").ok().and_then(|text| {
            text.lines().find_map(|l| l.trim().strip_prefix(&format!("{name}=")).map(|v| v.trim().trim_matches('"').to_string()))
        })
    };
    if let Some(id) = env::var("SOLAR_MS_CLIENT_ID").ok().or_else(|| dotenv("SOLAR_MS_CLIENT_ID")).filter(|v| !v.trim().is_empty()) {
        println!("cargo:rustc-env=SOLAR_MS_BUILTIN={}", id.trim());
    }
    println!("cargo:rerun-if-env-changed=SOLAR_DISCORD_ID");
    if let Some(id) = env::var("SOLAR_DISCORD_ID").ok().or_else(|| dotenv("SOLAR_DISCORD_ID")).filter(|v| !v.trim().is_empty()) {
        println!("cargo:rustc-env=SOLAR_DISCORD_BUILTIN={}", id.trim());
    }
    if let Some(key) = from_env.or(from_file).filter(|k| !k.trim().is_empty()) {
        println!("cargo:rustc-env=SOLAR_CF_BUILTIN={}", key.trim());
    }
    tauri_build::build()
}
