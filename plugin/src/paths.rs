//! Where the plugin reads and writes files, strictly relative to the game executable.

use std::path::{Path, PathBuf};

/// The game executable's directory (`<game_dir>/bin/x64`).
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The Cyberpunk 2077 root directory (`<game_dir>`, two levels above `bin/x64/Cyberpunk2077.exe`).
pub fn game_dir() -> PathBuf {
    let bin_x64 = exe_dir();
    bin_x64
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or(bin_x64)
}

/// The CET mod's folder (where the telemetry CSVs and `.drvp` captures go).
pub fn out_dir() -> PathBuf {
    exe_dir().join("plugins/cyber_engine_tweaks/mods/dryverpunk")
}

/// Mod Settings' saved INI file inside `<game_dir>`.
pub fn mod_settings_ini() -> PathBuf {
    game_dir().join("red4ext/plugins/mod_settings/user.ini")
}
