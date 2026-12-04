//! Legacy Mod Settings detector and `.bak` backup.
//!
//! Reads **only** the `[DryverpunkSettings]` section of `red4ext/plugins/mod_settings/user.ini`
//! (never inspects or logs any other mod's settings, and skips symlinks). When pre-split keys
//! are detected (`input_mode`, any field now on `Dryverpunk: Advanced`, or `telemetry_protocol`
//! saved without `telemetry_enabled`), copies `user.ini` to `user.ini.dryverpunk.bak` once
//! (without overwriting an existing backup) and surfaces a warning urging the user to click
//! **Defaults** in Mod Settings on both **Dryverpunk** and **Dryverpunk: Advanced**.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use red4ext_rs::SdkEnv;
use red4ext_rs::log::{info, warn};

use super::{Page, SCHEMA};
use crate::paths;

static WARNING: LazyLock<Mutex<String>> = LazyLock::new(|| Mutex::new(String::new()));

/// Backup filename next to Mod Settings' `user.ini`.
const BACKUP_FILE_NAME: &str = "user.ini.dryverpunk.bak";

/// Scan `red4ext/plugins/mod_settings/user.ini` at plugin load, creating a `.bak` copy once
/// if legacy keys are present, and log any warning.
pub fn init(env: &SdkEnv) {
    let ini = paths::mod_settings_ini();
    let result = inspect_and_backup(&ini);
    if let Some(backup) = &result.backup_created {
        info!(
            env,
            "backed up legacy Mod Settings INI to {}",
            backup.display()
        );
    }
    if let Some(err) = &result.backup_error {
        warn!(env, "could not back up legacy Mod Settings INI: {err}");
    }
    if !result.warning.is_empty() {
        warn!(env, "{}", result.warning);
    }
    *WARNING.lock().unwrap_or_else(|e| e.into_inner()) = result.warning;
}

/// Re-check `user.ini` after Mod Settings writes changes (e.g., when the user clicks
/// **Defaults**), clearing the warning automatically once no legacy keys remain.
pub fn refresh() {
    let ini = paths::mod_settings_ini();
    let result = inspect_and_backup(&ini);
    *WARNING.lock().unwrap_or_else(|e| e.into_inner()) = result.warning;
}

/// Active legacy-settings warning message, or empty string when clean.
pub fn warning() -> String {
    WARNING.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

struct CheckResult {
    warning: String,
    backup_created: Option<PathBuf>,
    backup_error: Option<String>,
}

fn inspect_and_backup(ini_path: &Path) -> CheckResult {
    let Ok(meta) = fs::symlink_metadata(ini_path) else {
        return CheckResult {
            warning: String::new(),
            backup_created: None,
            backup_error: None,
        };
    };
    if !meta.is_file() || meta.file_type().is_symlink() {
        return CheckResult {
            warning: String::new(),
            backup_created: None,
            backup_error: None,
        };
    }
    let Ok(contents) = fs::read_to_string(ini_path) else {
        return CheckResult {
            warning: String::new(),
            backup_created: None,
            backup_error: None,
        };
    };

    let legacy_keys = detect_legacy_keys(&contents);
    if legacy_keys.is_empty() {
        return CheckResult {
            warning: String::new(),
            backup_created: None,
            backup_error: None,
        };
    }

    let backup_path = ini_path.with_file_name(BACKUP_FILE_NAME);
    let mut backup_created = None;
    let mut backup_error = None;
    if fs::symlink_metadata(&backup_path).is_err() {
        match fs::copy(ini_path, &backup_path) {
            Ok(_) => backup_created = Some(backup_path),
            Err(e) => backup_error = Some(e.to_string()),
        }
    }

    let sample_keys = legacy_keys
        .iter()
        .take(4)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    let extra = if legacy_keys.len() > 4 {
        format!(" (+{} more)", legacy_keys.len() - 4)
    } else {
        String::new()
    };
    let warning = format!(
        "Dryverpunk settings layout changed (old keys in Mod Settings user.ini: {sample_keys}{extra}; previous settings backed up to {BACKUP_FILE_NAME}). Open Mod Settings -> Dryverpunk and Dryverpunk: Advanced and click Defaults to reset cleanly."
    );
    CheckResult {
        warning,
        backup_created,
        backup_error,
    }
}

/// Inspect **only** the `[DryverpunkSettings]` section of `contents` and return any legacy
/// keys found there.
fn detect_legacy_keys(contents: &str) -> Vec<String> {
    let mut in_main = false;
    let mut seen_keys: Vec<String> = Vec::new();
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(section) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            in_main = section.trim() == "DryverpunkSettings";
            continue;
        }
        if !in_main {
            continue;
        }
        if let Some((key, _)) = line.split_once('=') {
            let k = key.trim();
            if !k.is_empty() {
                seen_keys.push(k.to_string());
            }
        }
    }

    let mut legacy = Vec::new();
    let has_telemetry_enabled = seen_keys.iter().any(|k| k == "telemetry_enabled");
    for key in &seen_keys {
        let is_removed = key == "input_mode";
        let is_moved_to_advanced = SCHEMA
            .iter()
            .any(|d| d.page == Page::Advanced && d.field == key);
        let is_legacy_telemetry = key == "telemetry_protocol" && !has_telemetry_enabled;
        if (is_removed || is_moved_to_advanced || is_legacy_telemetry) && !legacy.contains(key) {
            legacy.push(key.clone());
        }
    }
    legacy
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("dryverpunk_legacy_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn detects_legacy_keys_and_ignores_other_mods() {
        let ini = r#"
[SomeOtherMod]
input_mode = 1
ffb_min_force = 0.05

[DryverpunkSettings]
enabled = true
input_mode = 1
ffb_min_force = 0.04
telemetry_protocol = 0
"#;
        let found = detect_legacy_keys(ini);
        assert_eq!(
            found,
            vec!["input_mode", "ffb_min_force", "telemetry_protocol"]
        );
    }

    #[test]
    fn clean_two_page_ini_produces_no_warning_or_backup() {
        let dir = temp_dir("clean");
        let ini = dir.join("user.ini");
        fs::write(
            &ini,
            "[DryverpunkSettings]\nenabled = true\ntelemetry_enabled = false\ntelemetry_protocol = 0\n\n[DryverpunkAdvancedSettings]\nffb_min_force = 0.04\n",
        )
        .unwrap();
        let res = inspect_and_backup(&ini);
        assert!(res.warning.is_empty());
        assert!(res.backup_created.is_none());
        assert!(!dir.join(BACKUP_FILE_NAME).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn backs_up_once_and_never_overwrites_existing_backup() {
        let dir = temp_dir("backup");
        let ini = dir.join("user.ini");
        fs::write(&ini, "[DryverpunkSettings]\ninput_mode = 1\n").unwrap();

        let first = inspect_and_backup(&ini);
        assert!(!first.warning.is_empty());
        assert!(first.warning.contains("Defaults"));
        assert!(first.warning.contains(BACKUP_FILE_NAME));
        let bak = first.backup_created.expect("backup created on first check");
        assert_eq!(
            fs::read_to_string(&bak).unwrap(),
            "[DryverpunkSettings]\ninput_mode = 1\n"
        );

        // Modify user.ini; second check must NOT overwrite the original .bak.
        fs::write(&ini, "[DryverpunkSettings]\ninput_mode = 0\n").unwrap();
        let second = inspect_and_backup(&ini);
        assert!(!second.warning.is_empty());
        assert!(second.backup_created.is_none());
        assert_eq!(
            fs::read_to_string(&bak).unwrap(),
            "[DryverpunkSettings]\ninput_mode = 1\n"
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
