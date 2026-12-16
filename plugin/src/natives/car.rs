//! What the CET mod pushes about the player's car and the game, mostly from TweakDB and
//! blackboards that are awkward to read here: the hub menu flag, the car's full lock, the
//! car's gear table, and the blackboard gear and RPM fallback.

use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, Ordering};

use red4ext_rs::types::RedString;

use super::Reported;
use crate::atomic::AtomicF32;

/// The `UI_System` blackboard's `IsInMenu` (map, inventory, progress and the other hub
/// menus), pushed by CET every frame. Unknown when CET isn't running or not updating.
static IN_MENU: Reported<bool> = Reported::new();

/// `Dryverpunk_SetInMenu(inMenu: Bool)`, called by the CET mod every frame.
pub fn set_in_menu(in_menu: bool) {
    IN_MENU.set(in_menu);
}

/// The last pushed menu flag, or `None` if CET hasn't pushed one recently.
pub fn in_menu() -> Option<bool> {
    IN_MENU.get()
}

/// Whether the CET overlay is open, pushed every frame by CET (`onOverlayOpen`/`onOverlayClose`).
/// `None` when CET isn't updating (privacy gates fail closed on `None`).
static OVERLAY_OPEN: Reported<bool> = Reported::new();

/// `Dryverpunk_SetOverlayOpen(open: Bool)`, called by the CET mod every frame.
pub fn set_overlay_open(open: bool) {
    OVERLAY_OPEN.set(open);
}

/// The last pushed CET overlay state, or `None` if CET hasn't pushed one recently.
pub fn overlay_open() -> Option<bool> {
    OVERLAY_OPEN.get()
}

/// The player car's full-lock road-wheel angle (`maxWheelTurnDeg`, degrees), pushed by the
/// CET mod, which reads it from TweakDB; NaN until then. Turns the wheel position into the
/// road-wheel angle for aligning torque.
static MAX_WHEEL_TURN: AtomicF32 = AtomicF32::nan();

/// `Dryverpunk_SetMaxWheelTurn(degrees: Float)`, called by the CET mod while driving.
pub fn set_max_wheel_turn(degrees: f32) {
    MAX_WHEEL_TURN.store(degrees);
}

pub fn max_wheel_turn() -> Option<f32> {
    let degrees = MAX_WHEEL_TURN.load();
    (degrees.is_finite() && degrees > 0.0).then_some(degrees)
}

/// The current car's forward gear count (0 = unknown), pushed each tick.
static GEAR_COUNT: AtomicI32 = AtomicI32::new(0);

/// `Dryverpunk_SetGearCount(forwardGears: Int32)`, from the car's TweakDB gear table.
pub fn set_gear_count(forward_gears: i32) {
    GEAR_COUNT.store(forward_gears, Ordering::Relaxed);
}

pub fn gear_count() -> i32 {
    GEAR_COUNT.load(Ordering::Relaxed)
}

/// Each forward gear's minimum speed, m/s, 1st first (the stall check, `gearbox::decide`).
pub static GEAR_MIN_SPEEDS: Mutex<Vec<f32>> = Mutex::new(Vec::new());

/// `Dryverpunk_SetGearMinSpeeds(speeds: String)`: semicolon-separated, 1st first, from the car's
/// TweakDB gear table (`minSpeed`); pushed each tick.
pub fn set_gear_min_speeds(speeds: RedString) {
    *GEAR_MIN_SPEEDS.lock().unwrap_or_else(|e| e.into_inner()) =
        parse_gear_values(&speeds.to_string());
}

/// Each forward gear's max speed, m/s, 1st first (TweakDB `maxSpeed`; NaN if unknown): with
/// the min speeds, the band each gear fits for the H-shifter's high gears
/// (`gearbox::HighGears`).
pub static GEAR_MAX_SPEEDS: Mutex<Vec<f32>> = Mutex::new(Vec::new());

/// `Dryverpunk_SetGearMaxSpeeds(speeds: String)`: semicolon-separated, 1st first, from the
/// car's TweakDB gear table (`maxSpeed`); pushed each tick.
pub fn set_gear_max_speeds(speeds: RedString) {
    *GEAR_MAX_SPEEDS.lock().unwrap_or_else(|e| e.into_inner()) =
        parse_gear_values(&speeds.to_string());
}

/// Each forward gear's max engine RPM, 1st first (TweakDB `maxEngineRPM`; NaN if unknown):
/// the rev lights' shift point per gear.
static GEAR_MAX_RPMS: Mutex<Vec<f32>> = Mutex::new(Vec::new());

/// `Dryverpunk_SetGearMaxRpms(rpms: String)`: semicolon-separated, 1st first, from the car's
/// TweakDB gear table (`maxEngineRPM`); pushed each tick.
pub fn set_gear_max_rpms(rpms: RedString) {
    *GEAR_MAX_RPMS.lock().unwrap_or_else(|e| e.into_inner()) = parse_gear_values(&rpms.to_string());
}

/// Each forward gear's engine speed at its minimum speed, RPM, 1st first (TweakDB
/// `minEngineRPM`; NaN if unknown): with the other three, the line each gear's engine speed
/// follows (`gearbox::matched_rpm`).
pub static GEAR_MIN_RPMS: Mutex<Vec<f32>> = Mutex::new(Vec::new());

/// `Dryverpunk_SetGearMinRpms(rpms: String)`: semicolon-separated, 1st first, from the car's
/// TweakDB gear table (`minEngineRPM`); pushed each tick.
pub fn set_gear_min_rpms(rpms: RedString) {
    *GEAR_MIN_RPMS.lock().unwrap_or_else(|e| e.into_inner()) = parse_gear_values(&rpms.to_string());
}

/// The current car's display name and TweakDB record ID from CET, tagged with the vehicle
/// generation they were pushed for.
struct VehicleInfo {
    vehicle: usize,
    generation: i32,
    name: String,
    record_id: String,
}

static VEHICLE_INFO: Mutex<VehicleInfo> = Mutex::new(VehicleInfo {
    vehicle: 0,
    generation: 0,
    name: String::new(),
    record_id: String::new(),
});

/// Note the player's vehicle (0 for none) as of this tick. A change starts a new generation and
/// drops the previous car's name and record, so they can't be taken for the new car's.
pub fn track_vehicle(vehicle: usize) {
    let mut info = VEHICLE_INFO.lock().unwrap_or_else(|e| e.into_inner());
    if info.vehicle != vehicle {
        info.vehicle = vehicle;
        info.generation = info.generation.wrapping_add(1);
        info.name.clear();
        info.record_id.clear();
    }
}

/// `Dryverpunk_VehicleGeneration() -> Int32`: bumped each time the plugin sees the player's
/// vehicle change. CET pushes the car's info again when it changes and passes it back to
/// `Dryverpunk_SetVehicleInfo`.
pub fn vehicle_generation() -> i32 {
    VEHICLE_INFO
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .generation
}

/// `Dryverpunk_SetVehicleInfo(name: String, recordId: String, generation: Int32)`, called by
/// CET when the mounted vehicle or the generation changes. Ignored if `generation` isn't the
/// current one: CET read it before the plugin saw the vehicle change.
pub fn set_vehicle_info(name: RedString, record_id: RedString, generation: i32) {
    let mut info = VEHICLE_INFO.lock().unwrap_or_else(|e| e.into_inner());
    if info.generation == generation {
        info.name = name.to_string();
        info.record_id = record_id.to_string();
    }
}

/// The current car's `(display_name, record_id)` from CET (empty strings until CET has pushed
/// them for this vehicle).
pub fn vehicle_info() -> (String, String) {
    let info = VEHICLE_INFO.lock().unwrap_or_else(|e| e.into_inner());
    (info.name.clone(), info.record_id.clone())
}

/// Copies of the car's forward gear tables `(min_speeds, max_speeds, max_rpms)` for one-time
/// metadata capture.
pub fn gear_tables() -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let min = GEAR_MIN_SPEEDS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let max = GEAR_MAX_SPEEDS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let rpms = GEAR_MAX_RPMS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    (min, max, rpms)
}

/// Forward gear `gear`'s max engine RPM (1st is 1), if known.
pub fn gear_max_rpm(gear: i32) -> Option<f32> {
    let index = usize::try_from(gear).ok()?.checked_sub(1)?;
    GEAR_MAX_RPMS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(index)
        .copied()
}

/// Per-gear values from `Dryverpunk_SetGearMinSpeeds` and `Dryverpunk_SetGearMaxRpms`. Every
/// entry keeps its slot (an empty or unparsable one is NaN: unknown for that gear, so a min
/// speed never stalls), so a gap can't shift later gears down; `;` separates, so a decimal
/// comma (`1,400`, from a locale) reads as a decimal point.
fn parse_gear_values(text: &str) -> Vec<f32> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    text.split(';')
        .map(|s| s.trim().replace(',', ".").parse().unwrap_or(f32::NAN))
        .collect()
}

/// The blackboard gear and RPM, reference values only CET reads. CET stops sending out of a car
/// or when its telemetry read fails, and nothing resets the values, so the FFB treats old ones
/// as unknown (a frozen RPM would play the limiter shudder forever).
static REFS: Reported<(f32, f32)> = Reported::new();

/// `Dryverpunk_SetRefs(gear: Int32, rpm: Float)`, called by the CET mod each tick.
pub fn set_refs(gear: i32, rpm: f32) {
    REFS.set((gear as f32, rpm));
}

/// The blackboard gear and RPM, if CET sent them recently.
pub fn fresh_refs() -> Option<(f32, f32)> {
    REFS.get()
}

/// The last blackboard gear and RPM CET sent, however old (NaN before the first), for the
/// memory scan's reference values.
pub fn last_refs() -> (f32, f32) {
    REFS.last().unwrap_or((f32::NAN, f32::NAN))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn min_speeds_keep_their_slots() {
        assert!(parse_gear_values("").is_empty());
        assert_eq!(
            parse_gear_values("1.400;7.800;12.000"),
            vec![1.4, 7.8, 12.0]
        );
        // A gap is NaN in place, not a shift of the later gears.
        let gap = parse_gear_values("1.400;;12.000");
        assert_eq!((gap.len(), gap[0], gap[2]), (3, 1.4, 12.0));
        assert!(gap[1].is_nan());
        // A decimal comma reads as a point.
        assert_eq!(parse_gear_values("1,400;7,800"), vec![1.4, 7.8]);
    }
}
