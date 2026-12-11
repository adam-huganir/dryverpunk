//! The global native functions (`Dryverpunk_*`) that the CET mod, the HUD script and the Mod
//! Settings page call, and the values they read and push. Each function locks at most its own
//! value, so a script call never waits on the game loop's state.

pub mod car;
pub mod hud;
#[cfg(test)]
mod index_tables;
pub mod input;
pub mod recording;
pub mod settings;
pub mod status;
pub mod telemetry;
pub mod vr;

use std::sync::Mutex;
use std::time::{Duration, Instant};

use red4ext_rs::{Exportable, GlobalExport, exports, global};

/// Every native function, for `Plugin::exports`.
pub fn exports() -> impl Exportable {
    exports![
        GlobalExport(global!(c"Dryverpunk_Version", status::version)),
        GlobalExport(global!(c"Dryverpunk_Status", status::status)),
        GlobalExport(global!(c"Dryverpunk_Steer", status::steer)),
        GlobalExport(global!(c"Dryverpunk_Pedal", status::pedal)),
        GlobalExport(global!(c"Dryverpunk_Ffb", telemetry::ffb_value)),
        GlobalExport(global!(
            c"Dryverpunk_RecordToggle",
            recording::record_toggle
        )),
        GlobalExport(global!(c"Dryverpunk_RecordingId", recording::recording_id)),
        GlobalExport(global!(c"Dryverpunk_LogSchema", recording::log_schema)),
        GlobalExport(global!(c"Dryverpunk_LogRow", recording::log_row)),
        GlobalExport(global!(
            c"Dryverpunk_LastRecording",
            recording::last_recording
        )),
        GlobalExport(global!(
            c"Dryverpunk_ShowLastRecording",
            recording::show_last_recording
        )),
        GlobalExport(global!(
            c"Dryverpunk_MakeBugReport",
            recording::make_bug_report
        )),
        GlobalExport(global!(c"Dryverpunk_InputMode", settings::get_input_mode)),
        GlobalExport(global!(c"Dryverpunk_Setting", settings::setting)),
        GlobalExport(global!(
            c"Dryverpunk_SetNativeSettings",
            settings::set_native_settings
        )),
        GlobalExport(global!(
            c"Dryverpunk_SettingsWarning",
            settings::settings_warning
        )),
        GlobalExport(global!(c"Dryverpunk_Wheel", status::wheel_text)),
        GlobalExport(global!(c"Dryverpunk_WheelRotation", status::wheel_rotation)),
        GlobalExport(global!(c"Dryverpunk_SetInMenu", car::set_in_menu)),
        GlobalExport(global!(c"Dryverpunk_SetOverlayOpen", car::set_overlay_open)),
        GlobalExport(global!(c"Dryverpunk_GameAction", input::game_action)),
        GlobalExport(global!(
            c"Dryverpunk_ListenHandbrakeBind",
            input::listen_handbrake_bind
        )),
        GlobalExport(global!(
            c"Dryverpunk_HoverHandbrakeBind",
            input::hover_handbrake_bind
        )),
        GlobalExport(global!(c"Dryverpunk_ShiftMode", status::shift_mode)),
        GlobalExport(global!(
            c"Dryverpunk_SetMaxWheelTurn",
            car::set_max_wheel_turn
        )),
        GlobalExport(global!(c"Dryverpunk_SetAutodrive", hud::set_autodrive)),
        GlobalExport(global!(c"Dryverpunk_SetFlatTires", hud::set_flat_tires)),
        GlobalExport(global!(c"Dryverpunk_SetRefs", car::set_refs)),
        GlobalExport(global!(c"Dryverpunk_SetInWater", car::set_in_water)),
        GlobalExport(global!(c"Dryverpunk_SetRpmRange", car::set_rpm_range)),
        GlobalExport(global!(c"Dryverpunk_SetTireScales", car::set_tire_scales)),
        GlobalExport(global!(
            c"Dryverpunk_SetTireFriction",
            car::set_tire_friction
        )),
        GlobalExport(global!(
            c"Dryverpunk_SetManualGearbox",
            car::set_manual_gearbox
        )),
        GlobalExport(global!(
            c"Dryverpunk_SetGearMinSpeeds",
            car::set_gear_min_speeds
        )),
        GlobalExport(global!(
            c"Dryverpunk_SetGearMaxRpms",
            car::set_gear_max_rpms
        )),
        GlobalExport(global!(
            c"Dryverpunk_SetGearMaxSpeeds",
            car::set_gear_max_speeds
        )),
        GlobalExport(global!(c"Dryverpunk_SetGearCount", car::set_gear_count)),
        GlobalExport(global!(c"Dryverpunk_SetVehicleInfo", car::set_vehicle_info)),
        GlobalExport(global!(
            c"Dryverpunk_VehicleGeneration",
            car::vehicle_generation
        )),
        GlobalExport(global!(
            c"Dryverpunk_MemscanToggle",
            telemetry::memscan_toggle
        )),
        GlobalExport(global!(c"Dryverpunk_MemscanSet", telemetry::memscan_set)),
        GlobalExport(global!(c"Dryverpunk_MemscanPoke", telemetry::memscan_poke)),
        GlobalExport(global!(
            c"Dryverpunk_MemscanStatus",
            telemetry::memscan_status
        )),
        GlobalExport(global!(
            c"Dryverpunk_MemscanPokeText",
            telemetry::memscan_poke_text
        )),
        GlobalExport(global!(c"Dryverpunk_Hud", hud::hud_value)),
        GlobalExport(global!(c"Dryverpunk_VrActive", vr::vr_active)),
        GlobalExport(global!(c"Dryverpunk_VrDashSpawn", vr::vr_dash_spawn)),
        GlobalExport(global!(c"Dryverpunk_VrDashEntity", vr::vr_dash_entity)),
        GlobalExport(global!(c"Dryverpunk_VrDashAttach", vr::vr_dash_attach)),
        GlobalExport(global!(c"Dryverpunk_VrDashDespawn", vr::vr_dash_despawn)),
        GlobalExport(global!(
            c"Dryverpunk_VrDashCleanupAll",
            vr::vr_dash_cleanup_all
        )),
        GlobalExport(global!(
            c"Dryverpunk_VrDashSurfaceReady",
            vr::vr_dash_surface_ready
        )),
        GlobalExport(global!(c"Dryverpunk_VrDashMount", vr::vr_dash_mount)),
        GlobalExport(global!(c"Dryverpunk_VrDashTilt", vr::vr_dash_tilt)),
        GlobalExport(global!(c"Dryverpunk_VrDashEditText", vr::vr_dash_edit_text)),
        GlobalExport(global!(c"Dryverpunk_VrDashWorldRot", vr::vr_dash_world_rot)),
        GlobalExport(global!(c"Dryverpunk_VrDashLocalPos", vr::vr_dash_local_pos)),
        GlobalExport(global!(c"Dryverpunk_VrDashLocalRot", vr::vr_dash_local_rot)),
    ]
}

/// A value a script sends every frame or tick, with when it last did. It reads as absent once
/// [`MAX_AGE`] passes without one (the script stopped: CET not running, the player out of the
/// car, the HUD detached).
pub struct Reported<T>(Mutex<Option<(Instant, T)>>);
const MAX_AGE: Duration = Duration::from_millis(500);

impl<T: Copy> Reported<T> {
    pub const fn new() -> Self {
        Reported(Mutex::new(None))
    }

    pub fn set(&self, value: T) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), value));
    }

    /// The value, if sent within [`MAX_AGE`].
    pub fn get(&self) -> Option<T> {
        self.last_at()
            .filter(|(t, _)| t.elapsed() <= MAX_AGE)
            .map(|(_, v)| v)
    }

    /// The last value sent, however old.
    pub fn last(&self) -> Option<T> {
        self.last_at().map(|(_, v)| v)
    }

    fn last_at(&self) -> Option<(Instant, T)> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}
