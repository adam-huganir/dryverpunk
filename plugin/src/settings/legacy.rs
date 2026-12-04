//! Legacy Mod Settings detector and `.bak` backup.
//!
//! Reads **only** the `[DryverpunkSettings]` section of `red4ext/plugins/mod_settings/user.ini`
//! (never inspects or logs any other mod's settings, and skips symlinks), once at plugin load.
//! When pre-split keys are there (`input_mode`, any field now on `Dryverpunk: Advanced`, or
//! `telemetry_protocol` saved without `telemetry_enabled`), copies `user.ini` to
//! `user.ini.dryverpunk.bak` (never overwriting an existing backup) and raises a warning that
//! asks the user to set the values again, or click **Defaults** on both **Dryverpunk** and
//! **Dryverpunk: Advanced**.
//!
//! The warning is raised in the session that makes the backup, and in every session while the
//! backup can't be made. Once a backup exists, leftover keys are only logged: Mod Settings may
//! keep keys it no longer has a setting for, so their presence alone can't tell whether the
//! user has dealt with the change.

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

/// Check `red4ext/plugins/mod_settings/user.ini` at plugin load, backing it up if legacy keys
/// are there and no backup exists yet, and log the outcome.
pub fn init(env: &SdkEnv) {
    let ini = paths::mod_settings_ini();
    let result = inspect_and_backup(&ini);
    match &result.backup {
        Backup::Created(path) => info!(
            env,
            "backed up legacy Mod Settings INI to {}",
            path.display()
        ),
        Backup::Failed(err) => warn!(env, "could not back up legacy Mod Settings INI: {err}"),
        Backup::Existed => info!(
            env,
            "old Dryverpunk keys remain in Mod Settings' user.ini ({}); already backed up to {BACKUP_FILE_NAME}",
            result.legacy_keys.join(", ")
        ),
        Backup::NotNeeded => {}
    }
    if !result.warning.is_empty() {
        warn!(env, "{}", result.warning);
    }
    *WARNING.lock().unwrap_or_else(|e| e.into_inner()) = result.warning;
}

/// Active legacy-settings warning message, or empty string when there's none.
pub fn warning() -> String {
    WARNING.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[derive(Debug, PartialEq)]
enum Backup {
    /// No legacy keys (or no readable `user.ini`).
    NotNeeded,
    Created(PathBuf),
    /// A backup from an earlier session is there.
    Existed,
    Failed(String),
}

struct CheckResult {
    warning: String,
    legacy_keys: Vec<String>,
    backup: Backup,
}

impl CheckResult {
    fn clean() -> Self {
        CheckResult {
            warning: String::new(),
            legacy_keys: Vec::new(),
            backup: Backup::NotNeeded,
        }
    }
}

fn inspect_and_backup(ini_path: &Path) -> CheckResult {
    let Ok(meta) = fs::symlink_metadata(ini_path) else {
        return CheckResult::clean();
    };
    if !meta.is_file() || meta.file_type().is_symlink() {
        return CheckResult::clean();
    }
    let Ok(contents) = fs::read_to_string(ini_path) else {
        return CheckResult::clean();
    };

    let legacy_keys = detect_legacy_keys(&contents);
    if legacy_keys.is_empty() {
        return CheckResult::clean();
    }

    let backup_path = ini_path.with_file_name(BACKUP_FILE_NAME);
    let backup = if fs::symlink_metadata(&backup_path).is_ok() {
        Backup::Existed
    } else {
        match fs::copy(ini_path, &backup_path) {
            Ok(_) => Backup::Created(backup_path),
            Err(e) => Backup::Failed(e.to_string()),
        }
    };

    let warning = warning_for(&legacy_keys, &backup);
    CheckResult {
        warning,
        legacy_keys,
        backup,
    }
}

/// The warning for `legacy_keys` given what happened to the backup ("" once one existed).
fn warning_for(legacy_keys: &[String], backup: &Backup) -> String {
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
    let changed = format!(
        "Dryverpunk settings layout changed (old keys in Mod Settings user.ini: {sample_keys}{extra})."
    );
    match backup {
        Backup::Created(_) => format!(
            "{changed} Your previous user.ini is backed up to {BACKUP_FILE_NAME}. Open Mod Settings -> Dryverpunk and Dryverpunk: Advanced and set your values again, or click Defaults on both pages. This notice is shown once."
        ),
        Backup::Failed(err) => format!(
            "{changed} Could not back up user.ini ({err}), so write down your Dryverpunk values first. Then open Mod Settings -> Dryverpunk and Dryverpunk: Advanced and set them again, or click Defaults on both pages."
        ),
        Backup::Existed | Backup::NotNeeded => String::new(),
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
        assert_eq!(res.backup, Backup::NotNeeded);
        assert!(!dir.join(BACKUP_FILE_NAME).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn warns_once_when_backing_up_and_never_overwrites_the_backup() {
        let dir = temp_dir("backup");
        let ini = dir.join("user.ini");
        fs::write(&ini, "[DryverpunkSettings]\ninput_mode = 1\n").unwrap();

        let first = inspect_and_backup(&ini);
        assert!(first.warning.contains("Defaults"));
        assert!(first.warning.contains(BACKUP_FILE_NAME));
        let Backup::Created(bak) = first.backup else {
            panic!("backup created on first check, got {:?}", first.backup);
        };
        assert_eq!(
            fs::read_to_string(&bak).unwrap(),
            "[DryverpunkSettings]\ninput_mode = 1\n"
        );

        // Next session: the keys are still there (Mod Settings may keep them), the backup
        // exists, so no warning and the original backup is kept.
        fs::write(&ini, "[DryverpunkSettings]\ninput_mode = 0\n").unwrap();
        let second = inspect_and_backup(&ini);
        assert!(second.warning.is_empty());
        assert_eq!(second.backup, Backup::Existed);
        assert_eq!(second.legacy_keys, vec!["input_mode"]);
        assert_eq!(
            fs::read_to_string(&bak).unwrap(),
            "[DryverpunkSettings]\ninput_mode = 1\n"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_backup_says_so_instead_of_claiming_one() {
        let keys = vec!["input_mode".to_string()];
        let warning = warning_for(&keys, &Backup::Failed("access denied".into()));
        assert!(warning.contains("Could not back up user.ini (access denied)"));
        assert!(!warning.contains("backed up to"));
        assert!(warning_for(&keys, &Backup::Existed).is_empty());
    }
}
