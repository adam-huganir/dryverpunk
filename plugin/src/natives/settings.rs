//! Settings for the CET mod and from the Mod Settings page (`crate::settings` holds them).

use std::sync::Mutex;

use red4ext_rs::PluginOps;
use red4ext_rs::log::{info, warn};
use red4ext_rs::types::RedString;

use crate::Dryverpunk;

/// `Dryverpunk_InputMode() -> Int32`: 0 off, 1 direct (setting `input.mode`).
pub fn get_input_mode() -> i32 {
    crate::settings::get().input_mode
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

/// The last set the Mod Settings page sent, so a set that differs is logged.
static NATIVE_SETTINGS: Mutex<String> = Mutex::new(String::new());

/// `Dryverpunk_SetNativeSettings(text: String) -> String`: every setting as `key=value`
/// lines from the Mod Settings page (redscript/dryverpunk/settings.reds), when it starts,
/// again once a save loads (the saved values are surely in place by then), and after each
/// change. Returns the errors, or "".
pub fn set_native_settings(text: RedString) -> RedString {
    let env = Dryverpunk::env();
    let text = text.to_string();
    let errors = crate::settings::apply(&text);
    let mut last = NATIVE_SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    if *last != text {
        // What arrived, to check the page's saved values reached the plugin.
        info!(
            env,
            "settings from the Mod Settings page: {}",
            text.lines().collect::<Vec<_>>().join(" ")
        );
        *last = text;
    }
    if !errors.is_empty() {
        warn!(env, "Mod Settings page: {errors}");
    }
    RedString::from(errors.as_str())
}
