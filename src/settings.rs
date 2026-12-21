//! Global launcher settings (`settings.json` in the data dir) and system info for auto memory.

use std::{fs, path::PathBuf};

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::launcher::data_root;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Pick the memory size from the machine's RAM.
    pub memory_auto: bool,
    /// Used when `memory_auto` is off.
    pub memory_mb: u32,
    /// Extra garbage-collector flags tuned for the game client.
    pub optimized_jvm: bool,
    pub jvm_args: String,
    /// Empty = use Mojang's bundled Java runtime.
    pub java_path: String,
    pub fullscreen: bool,
    /// 0 = game default.
    pub width: u32,
    pub height: u32,
    /// Parallel downloads.
    pub downloads: u32,
    /// A loader name or "vanilla": preselected when creating an instance.
    pub default_loader: String,
    pub show_log: bool,
    /// CurseForge API key (https://console.curseforge.com). Empty = CurseForge search is off.
    pub curseforge_key: String,
    /// Show "Playing …" in Discord.
    pub discord_rpc: bool,
    /// Update non-frozen mods before each launch.
    pub auto_update_content: bool,
    /// Look for a newer Solar Client at startup.
    pub check_launcher_updates: bool,
    /// The welcome/setup screen has been completed (or skipped).
    pub first_run_done: bool,
    /// Closing the window hides it to the tray instead of quitting (only when a tray exists).
    pub close_to_tray: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            memory_auto: true,
            memory_mb: 4096,
            optimized_jvm: true,
            jvm_args: String::new(),
            java_path: String::new(),
            fullscreen: false,
            width: 0,
            height: 0,
            downloads: 16,
            default_loader: "fabric".into(),
            show_log: true,
            curseforge_key: String::new(),
            discord_rpc: true,
            auto_update_content: false,
            check_launcher_updates: true,
            first_run_done: false,
            close_to_tray: false,
        }
    }
}

fn path() -> Result<PathBuf> {
    Ok(data_root()?.join("settings.json"))
}

pub fn load() -> Settings {
    path()
        .ok()
        .and_then(|p| fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save(mut s: Settings) -> Result<Settings> {
    s.memory_mb = s.memory_mb.clamp(512, 65536);
    s.downloads = s.downloads.clamp(1, 64);
    for dim in [&mut s.width, &mut s.height] {
        if *dim != 0 {
            *dim = (*dim).clamp(320, 8192);
        }
    }
    if s.jvm_args.len() > 2000 {
        bail!("Extra JVM arguments are too long");
    }
    s.java_path = s.java_path.trim().to_string();
    s.curseforge_key = s.curseforge_key.trim().to_string();
    if !s.java_path.is_empty() && !PathBuf::from(&s.java_path).is_file() {
        bail!("Java path does not point to a file: {}", s.java_path);
    }
    if s.default_loader != "vanilla" && !crate::loaders::ALL.contains(&s.default_loader.as_str()) {
        s.default_loader = "fabric".into();
    }
    let p = path()?;
    fs::create_dir_all(p.parent().unwrap())?;
    fs::write(p, serde_json::to_vec_pretty(&s)?)?;
    Ok(s)
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemInfo {
    pub total_mb: u64,
    pub available_mb: u64,
    pub cpus: usize,
    /// What auto mode would pick right now.
    pub recommended_mb: u32,
}

/// (total, available) RAM in MB; falls back to a modest guess when the system will not say.
#[cfg(not(windows))]
fn memory() -> (u64, u64) {
    let fallback = (8192, 4096);
    let Ok(text) = fs::read_to_string("/proc/meminfo") else { return fallback };
    let field = |name: &str| -> Option<u64> {
        text.lines()
            .find(|l| l.starts_with(name))?
            .split_whitespace()
            .nth(1)?
            .parse::<u64>()
            .ok()
            .map(|kb| kb / 1024)
    };
    match (field("MemTotal:"), field("MemAvailable:")) {
        (Some(t), Some(a)) => (t, a),
        (Some(t), None) => (t, t / 2),
        _ => fallback,
    }
}

#[cfg(windows)]
fn memory() -> (u64, u64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: MEMORYSTATUSEX is plain data; dwLength is set as the API requires.
    unsafe {
        let mut s: MEMORYSTATUSEX = std::mem::zeroed();
        s.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut s) != 0 {
            (s.ullTotalPhys / 1_048_576, s.ullAvailPhys / 1_048_576)
        } else {
            (8192, 4096)
        }
    }
}

/// Memory for the game: about 40% of the RAM (6 GB on a 16 GB machine), at least 2 GB, at most 8 GB,
/// always leaving 2 GB to the system and never more than what is free right now.
pub fn recommend(total_mb: u64, available_mb: u64) -> u32 {
    let mut mb = (total_mb as f64 * 0.4) as u64;
    mb = mb.clamp(2048, 8192);
    mb = mb.min(total_mb.saturating_sub(2048).max(1024));
    mb = mb.min(available_mb.saturating_sub(512).max(1024));
    ((mb / 512) * 512).max(1024) as u32
}

pub fn system_info() -> SystemInfo {
    let (total, avail) = memory();
    SystemInfo {
        total_mb: total,
        available_mb: avail,
        cpus: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        recommended_mb: recommend(total, avail),
    }
}

impl Settings {
    pub fn effective_memory(&self) -> u32 {
        if self.memory_auto { system_info().recommended_mb } else { self.memory_mb }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recommends_sensible_sizes() {
        assert_eq!(recommend(4096, 3000), 2048); // small machine
        assert_eq!(recommend(8192, 6000), 3072);
        assert_eq!(recommend(16384, 12000), 6144);
        assert_eq!(recommend(32768, 28000), 8192); // capped
        assert_eq!(recommend(16384, 2000), 1024); // little free memory right now
        assert_eq!(recommend(2048, 1500), 1024); // tiny machine
    }
}
