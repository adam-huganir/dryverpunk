//! Where the plugin writes files.

use std::path::PathBuf;

/// The CET mod's folder (where the telemetry CSVs go), from the game exe's folder.
pub fn out_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.parent()
        .unwrap_or(std::path::Path::new("."))
        .join("plugins/cyber_engine_tweaks/mods/dryverpunk")
}
