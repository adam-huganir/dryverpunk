//! Which game functions are hooked. Off, only what a recording needs, so other mods meet as little
//! of Dryverpunk as possible.

use std::sync::atomic::{AtomicU8, Ordering};

use red4ext_rs::SdkEnv;

use crate::game::{clutch_hook, gear_hook, input_hook};
use crate::input::xinput;
use crate::log::info;
use crate::settings::Settings;

/// Each includes the ones before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Hooks {
    None = 0,
    /// The driving inputs, only read while Dryverpunk is off.
    Recording = 1,
    All = 2,
}

impl From<&Settings> for Hooks {
    fn from(settings: &Settings) -> Self {
        match (settings.enabled, settings.debug) {
            (true, _) => Self::All,
            (false, true) => Self::Recording,
            (false, false) => Self::None,
        }
    }
}

static INSTALLED: AtomicU8 = AtomicU8::new(Hooks::None as u8);

/// Adds the ones still missing, each tried once. None are taken out before the game closes.
pub fn install(env: &SdkEnv, wanted: Hooks) {
    let before = INSTALLED.fetch_max(wanted as u8, Ordering::Relaxed);
    let is_new = |hooks: Hooks| before < hooks as u8 && wanted >= hooks;
    if is_new(Hooks::Recording) {
        input_hook::install(env);
    }
    if is_new(Hooks::All) {
        xinput::install(env);
        gear_hook::install(env);
        clutch_hook::install(env);
    }
}

/// Once, when the plugin loads.
pub fn install_at_load(env: &SdkEnv, wanted: Hooks) {
    match wanted {
        Hooks::None => info!(env, "Dryverpunk is off: no game functions hooked"),
        Hooks::Recording => info!(env, "Dryverpunk is off: hooking only what recordings need"),
        Hooks::All => {}
    }
    install(env, wanted);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_hooks_only_what_a_recording_needs() {
        let hooks = |enabled, debug| {
            Hooks::from(&Settings {
                enabled,
                debug,
                ..Settings::default()
            })
        };
        assert_eq!(hooks(true, false), Hooks::All);
        assert_eq!(hooks(true, true), Hooks::All);
        assert_eq!(hooks(false, true), Hooks::Recording);
        assert_eq!(hooks(false, false), Hooks::None);
    }
}
