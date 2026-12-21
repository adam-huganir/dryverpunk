//! Dryverpunk RED4ext plugin. Each tick of the game's `Running` state (game thread):
//!
//! - reads the wheel (opened with the game's window, mapped by its profile and the settings)
//!   and the player car's state (`game/player_vehicle.rs`);
//! - writes the wheel and pedals into the player vehicle's driving inputs (`game/input_hook.rs`)
//!   while `general.enabled` (`settings/`, the Mod Settings page) is on;
//! - computes force feedback (`dryverpunk_core::ffb`: safety gate, aligning torque, base
//!   effects, slip vibration, impacts) and sends it to the wheel;
//! - optionally drives a manual gearbox from the H-shifter or the paddles
//!   (`dryverpunk_core::gearbox`, written by `game/transmission.rs`);
//! - passes the wheel's buttons and D-pad, and an external handbrake lever (`input/`), to the
//!   game as Xbox pad buttons (`input/pad_buttons.rs`, through `input/xinput.rs`);
//! - records memory scans and holds or watches test values (`game/memscan.rs`);
//! - reads the car's per-wheel physics from memory for the FFB and `.drvp` recordings
//!   (`game/wheel_phys.rs`);
//! - records `.drvp` debug recordings: the frame, physics, device-tick and CET streams
//!   (`tick/recording.rs`, `dryverpunk_record::drvp`);
//! - publishes a status text and values for the CET mod through global native functions
//!   (`Dryverpunk_*`).
//!
//! Keys (with the game focused; set in the Keys group, `keys.*`): recording, a `.drvp` of this
//! drive and the memory scan together (debug tools; F6 by default), the FFB kill switch
//! (Pause) and the manual gearbox toggle (unbound). Debug builds also read the numpad for the VR
//! dash HUD mount editor (`vr_mounts::editor`). Every effect is released when `Running`
//! exits or the plugin unloads.

mod atomic;
mod device;
mod env_scan;
mod game;
mod input;
mod log;
mod natives;
mod paths;
mod report;
mod rev_lights;
mod settings;
mod tick;
mod triage;
mod version;
mod vr;
mod vr_mounts;
mod window;

use crate::log::{error, info};
use red4ext_rs::{
    Exportable, Plugin, SdkEnv, SemVer, StateListener, StateType, U16CStr, export_plugin_symbols,
    wcstr,
};

pub struct Dryverpunk;

impl Plugin for Dryverpunk {
    const NAME: &'static U16CStr = wcstr!("Dryverpunk");
    const AUTHOR: &'static U16CStr = wcstr!("Dryverpunk");
    // From the workspace version in Cargo.toml; RED4ext logs it at load.
    const VERSION: SemVer = SemVer::exact(
        version::parse_version_part(env!("CARGO_PKG_VERSION_MAJOR")) as u8,
        version::parse_version_part(env!("CARGO_PKG_VERSION_MINOR")) as u16,
        version::parse_version_part(env!("CARGO_PKG_VERSION_PATCH")),
        version::prerelease_type(env!("CARGO_PKG_VERSION_PRE")),
        version::prerelease_number(env!("CARGO_PKG_VERSION_PRE")),
    );

    fn exports() -> impl Exportable {
        natives::exports()
    }

    fn on_load(env: &SdkEnv) {
        info!(env, "loaded (version {})", version::BUILD_VERSION);
        if let Some(message) = game::offsets::build::unknown_message() {
            error!(env, "{message}");
            natives::status::set_status(message);
            return;
        }
        settings::legacy::init(env);
        env_scan::warm();
        natives::status::set_status("loaded; waiting for the game loop".into());
        input::xinput::install(env);
        game::input_hook::install(env);
        game::gear_hook::install(env);
        game::clutch_hook::install(env);
        let listener = StateListener::default()
            .with_on_update(tick::on_running_update)
            .with_on_exit(tick::on_running_exit);
        if !env.add_listener(StateType::Running, listener) {
            error!(env, "could not register the Running state listener");
        }
    }

    fn on_unload(env: &SdkEnv) {
        tick::release();
        info!(env, "unloaded");
    }
}

export_plugin_symbols!(Dryverpunk);
