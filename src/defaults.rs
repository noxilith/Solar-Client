//! Default performance mods and their tuned configs, installed into new Fabric instances.

use std::fs;

use anyhow::Result;

use crate::{instances, mods};

/// Modrinth slugs. Required libraries (e.g. Fabric API) come in as dependencies.
pub const MODS: &[&str] = &[
    "better-block-entities",
    "c2me-fabric",
    "entityculling",
    "ferrite-core",
    "immediatelyfast",
    "lithium",
    "modernfix-mvus",
    "moreculling",
    "quick-pack",
    "scalablelux",
    "sodium",
    "vmp-fabric",
];

/// (mod slug, config file name, contents). Files of mods not in the list were left out on purpose.
const CONFIGS: &[(&str, &str, &[u8])] = &[
    ("better-block-entities", "BBEConfig.json", include_bytes!("../assets/default-config/BBEConfig.json")),
    ("c2me-fabric", "c2me.toml", include_bytes!("../assets/default-config/c2me.toml")),
    ("entityculling", "entityculling.json", include_bytes!("../assets/default-config/entityculling.json")),
    ("ferrite-core", "ferritecore.mixin.properties", include_bytes!("../assets/default-config/ferritecore.mixin.properties")),
    ("immediatelyfast", "immediatelyfast.json", include_bytes!("../assets/default-config/immediatelyfast.json")),
    ("lithium", "lithium.properties", include_bytes!("../assets/default-config/lithium.properties")),
    ("modernfix-mvus", "modernfix-mixins.properties", include_bytes!("../assets/default-config/modernfix-mixins.properties")),
    ("moreculling", "moreculling.toml", include_bytes!("../assets/default-config/moreculling.toml")),
    ("quick-pack", "quick-pack.json", include_bytes!("../assets/default-config/quick-pack.json")),
    ("sodium", "sodium-mixins.properties", include_bytes!("../assets/default-config/sodium-mixins.properties")),
    ("sodium", "sodium-options.json", include_bytes!("../assets/default-config/sodium-options.json")),
    ("vmp-fabric", "vmp.properties", include_bytes!("../assets/default-config/vmp.properties")),
];

/// Video, audio and control settings every new default instance starts with. Lives in the game
/// folder itself (not `config/`), and is never written over an existing file.
const OPTIONS_TXT: &[u8] = include_bytes!("../assets/default-config/options.txt");

/// Installs every default mod that has a Fabric build for this instance's Minecraft version,
/// plus the configs of the mods that were installed. Unsupported mods are skipped silently.
/// Returns the mods that failed for another reason.
pub fn install(instance_id: &str) -> Result<Vec<String>> {
    let game = instances::game_dir(instance_id)?;
    let config = game.join("config");
    fs::create_dir_all(&config)?;
    let options = game.join("options.txt");
    if !options.exists() {
        fs::write(options, OPTIONS_TXT)?;
    }
    let mut failed = Vec::new();
    let mut present = Vec::new();
    for slug in MODS {
        match mods::install("modrinth", instance_id, &mods::Target::new("mods", None)?, slug) {
            Ok(_) => present.push(*slug),
            Err(e) => {
                let msg = format!("{e:#}");
                if msg.contains("Already installed") {
                    present.push(*slug);
                } else if !msg.contains(" build for Minecraft") {
                    failed.push(format!("{slug} ({msg})"));
                }
            }
        }
    }
    for (slug, name, bytes) in CONFIGS {
        let path = config.join(name);
        if present.contains(slug) && !path.exists() {
            fs::write(path, bytes)?;
        }
    }
    Ok(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "network + real data dir"]
    fn installs_defaults() {
        let inst = instances::create("Defaults Test", "26.3", "https://example.invalid/26.3.json", "fabric", None).unwrap();
        let failed = install(&inst.id).unwrap();
        let game = instances::game_dir(&inst.id).unwrap();
        let jars: Vec<_> = fs::read_dir(game.join("mods")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        println!("failed: {failed:?}\njars: {jars:#?}");
        let cfgs = fs::read_dir(game.join("config")).unwrap().count();
        let options_written = fs::read(game.join("options.txt")).map(|b| b == OPTIONS_TXT).unwrap_or(false);
        instances::delete(&inst.id).unwrap();
        assert!(failed.is_empty(), "{failed:?}");
        assert!(jars.len() >= MODS.len());
        assert_eq!(cfgs, CONFIGS.len());
        assert!(options_written, "options.txt missing");
    }

    #[test]
    #[ignore = "network + real data dir"]
    fn skips_unsupported_versions() {
        // MoreCulling has no build for 26.4.1; its config must not be written either.
        let inst = instances::create("Defaults Old", "26.4.1", "https://example.invalid/x.json", "fabric", None).unwrap();
        let failed = install(&inst.id).unwrap();
        let game = instances::game_dir(&inst.id).unwrap();
        let jars: Vec<_> = fs::read_dir(game.join("mods")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        let has_cfg = game.join("config/moreculling.toml").exists();
        instances::delete(&inst.id).unwrap();
        assert!(failed.is_empty(), "{failed:?}");
        assert!(!jars.iter().any(|j| j.contains("moreculling")), "{jars:?}");
        assert!(!has_cfg);
        assert!(jars.iter().any(|j| j.contains("sodium")));
    }
}
