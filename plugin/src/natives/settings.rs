//! Settings for the CET mod and from the Mod Settings page (`crate::settings` holds them).

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use crate::log::{info, warn};
use red4ext_rs::PluginOps;
use red4ext_rs::types::RedString;

use crate::Dryverpunk;

/// `Dryverpunk_InputMode() -> Int32`: 0 off, 1 direct (follows `general.enabled`).
pub fn get_input_mode() -> i32 {
    i32::from(crate::settings::get().enabled)
}

/// `Dryverpunk_SettingsWarning() -> String`: non-empty in the session that found old keys in
/// Mod Settings' `user.ini` and backed it up (or couldn't), see `settings::legacy`, and while
/// strict clutch has no clutch pedal to work with (`tick::strict_without_clutch`).
pub fn settings_warning() -> RedString {
    let legacy = crate::settings::legacy::warning();
    let text = match crate::tick::strict_without_clutch() {
        Some(clutch) if legacy.is_empty() => clutch.to_string(),
        Some(clutch) => format!("{legacy}\n{clutch}"),
        None => legacy,
    };
    RedString::from(text.as_str())
}

/// `Dryverpunk_Setting(key: String) -> String`: one setting's current value as text (`1`/`0`
/// for a bool), or "" for an unknown key. The CET mod reads `debug.enabled` and
/// `gearbox.manual` with it.
pub fn setting(key: RedString) -> RedString {
    RedString::from(
        crate::settings::value(&key.to_string())
            .unwrap_or_default()
            .as_str(),
    )
}

/// `Dryverpunk_SetSetting(key: String, value: String) -> String`: set one setting for this
/// session from the CET debug window, without Mod Settings. Mod Settings' page sends its own
/// values again at its next change, and they win. Returns the error, or "".
pub fn set_setting(key: RedString, value: RedString) -> RedString {
    let (key, value) = (key.to_string(), value.to_string());
    let errors = crate::settings::apply(&format!("{key}={value}"));
    let env = Dryverpunk::env();
    if errors.is_empty() {
        info!(env, "setting {key} = {value} from the CET debug window");
    } else {
        warn!(env, "CET debug window: {errors}");
    }
    RedString::from(errors.as_str())
}

/// The last payload sent by each Mod Settings page (keyed by its first setting key), so a
/// resend with unchanged values isn't logged twice.
static NATIVE_SETTINGS: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// `Dryverpunk_SetNativeSettings(text: String) -> String`: a page's settings as `key=value`
/// lines from the Mod Settings services (redscript/dryverpunk/settings.reds), when they start,
/// again once a save loads (the saved values are surely in place by then), and after each
/// change. Returns the errors, or "".
pub fn set_native_settings(text: RedString) -> RedString {
    let env = Dryverpunk::env();
    let text = text.to_string();
    let errors = crate::settings::apply(&text);
    let page_key = text
        .lines()
        .find_map(|l| l.split_once('=').map(|(k, _)| k.trim().to_string()))
        .unwrap_or_default();
    let mut last = NATIVE_SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    if last.get(&page_key).map(String::as_str) != Some(text.as_str()) {
        // What arrived, to check the page's saved values reached the plugin.
        info!(
            env,
            "settings from the Mod Settings page: {}",
            text.lines().collect::<Vec<_>>().join(" ")
        );
        last.insert(page_key, text);
    }
    if !errors.is_empty() {
        warn!(env, "Mod Settings page: {errors}");
    }
    RedString::from(errors.as_str())
}
