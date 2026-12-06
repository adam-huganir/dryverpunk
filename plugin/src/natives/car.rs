//! What the CET mod pushes about the player's car and the game, mostly from TweakDB and
//! blackboards that are awkward to read here: the hub menu flag, the car's full lock, the
//! manual gearbox switch and gear table, the blackboard gear and RPM, and the engine's RPM
//! range.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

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

/// Manual gearbox switch, set by the CET mod once it has blocked the game's automatic for the
/// `gearbox.manual` setting, and the current car's forward gear count (0 = unknown), pushed
/// each tick.
static MANUAL_GEARBOX: AtomicBool = AtomicBool::new(false);
static GEAR_COUNT: AtomicI32 = AtomicI32::new(0);

/// `Dryverpunk_SetManualGearbox(on: Bool)`.
pub fn set_manual_gearbox(on: bool) {
    MANUAL_GEARBOX.store(on, Ordering::Relaxed);
}

pub fn manual_gearbox() -> bool {
    MANUAL_GEARBOX.load(Ordering::Relaxed)
}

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

/// The vehicle blackboard's `IsInWater`, from CET each tick in a vehicle; stale values (out
/// of a car) count as not in water.
static IN_WATER: Reported<bool> = Reported::new();

/// `Dryverpunk_SetInWater(on: Bool)`, called by the CET mod each tick in a vehicle.
pub fn set_in_water(on: bool) {
    IN_WATER.set(on);
}

/// The car is in water (the game's own flag), if CET said so recently.
pub fn in_water() -> bool {
    IN_WATER.get().unwrap_or(false)
}

/// The car's tire curve scales from its TweakDB drive model (`slipAngleCurveScale`,
/// `slipRatioCurveScale`); NaN until CET sends them, and for a car without them.
static SLIP_ANGLE_SCALE: AtomicF32 = AtomicF32::nan();
static SLIP_RATIO_SCALE: AtomicF32 = AtomicF32::nan();

/// `Dryverpunk_SetTireScales(slipAngle: Float, slipRatio: Float)`, called by the CET mod each
/// tick in a vehicle.
pub fn set_tire_scales(slip_angle: f32, slip_ratio: f32) {
    SLIP_ANGLE_SCALE.store(slip_angle);
    SLIP_RATIO_SCALE.store(slip_ratio);
}

/// The car's `(slipAngleCurveScale, slipRatioCurveScale)`, each `None` when unknown or not a
/// plausible scale.
pub fn tire_scales() -> (Option<f32>, Option<f32>) {
    let sane = |v: f32| (v.is_finite() && (0.05..=20.0).contains(&v)).then_some(v);
    (sane(SLIP_ANGLE_SCALE.load()), sane(SLIP_RATIO_SCALE.load()))
}

/// The tires' friction values from the car's TweakDB wheel presets, front then back:
/// `tireFrictionCoef`, `frictionMulLateral`, `frictionMulLongitudinal`; NaN when unknown.
static TIRE_FRICTION: [[AtomicF32; 3]; 2] = [
    [AtomicF32::nan(), AtomicF32::nan(), AtomicF32::nan()],
    [AtomicF32::nan(), AtomicF32::nan(), AtomicF32::nan()],
];

/// `Dryverpunk_SetTireFriction(axle: Float, coef: Float, lateral: Float, longitudinal:
/// Float)`, called by the CET mod each tick in a vehicle; `axle` 0 front, 1 back.
pub fn set_tire_friction(axle: f32, coef: f32, lateral: f32, longitudinal: f32) {
    let axle = if axle < 0.5 { 0 } else { 1 };
    for (slot, value) in TIRE_FRICTION[axle]
        .iter()
        .zip([coef, lateral, longitudinal])
    {
        slot.store(value);
    }
}

/// The tires' `[coef, lateral, longitudinal]` friction values, front then back (NaN when
/// unknown).
pub fn tire_friction() -> [[f32; 3]; 2] {
    TIRE_FRICTION
        .each_ref()
        .map(|axle| axle.each_ref().map(AtomicF32::load))
}

/// The car's idle and max RPM from its TweakDB engine data (`vehEngineData` `minRPM` and
/// `maxRPM`, names unconfirmed); NaN until CET sends them.
static RPM_IDLE: AtomicF32 = AtomicF32::nan();
static RPM_MAX: AtomicF32 = AtomicF32::nan();
/// Fallbacks when the range is missing or not sensible: a typical idle and limiter.
const RPM_IDLE_DEFAULT: f32 = 800.0;
const RPM_MAX_DEFAULT: f32 = 9000.0;

/// `Dryverpunk_SetRpmRange(idle: Float, max: Float)`, called by the CET mod each tick.
pub fn set_rpm_range(idle: f32, max: f32) {
    RPM_IDLE.store(idle);
    RPM_MAX.store(max);
}

/// The validated `(idle, max)` engine RPM range, falling back to defaults when missing or
/// inverted.
pub fn rpm_range() -> (f32, f32) {
    let (idle, max) = (RPM_IDLE.load(), RPM_MAX.load());
    if idle.is_finite() && max.is_finite() && idle >= 0.0 && max > idle {
        (idle, max)
    } else {
        (RPM_IDLE_DEFAULT, RPM_MAX_DEFAULT)
    }
}

/// `rpm` as a fraction of the car's idle..max, 0..1 ([`rpm_fraction`]).
pub fn engine_fraction(rpm: f32) -> Option<f32> {
    rpm_fraction(rpm, RPM_IDLE.load(), RPM_MAX.load())
}

/// `rpm` as a fraction of the car's idle..`gear_max` ([`shift_fraction`]).
pub fn engine_shift_fraction(rpm: f32, gear_max: Option<f32>) -> Option<f32> {
    shift_fraction(rpm, RPM_IDLE.load(), RPM_MAX.load(), gear_max)
}

/// RPM as a fraction of idle..the gear's shift point, 0..1 (rev lights): the shift point is
/// the gear's max engine RPM (`gear_max`, TweakDB `maxEngineRPM`) when the engine's range is
/// known and the value lies above idle, capped at the engine's max; otherwise the engine's max.
fn shift_fraction(rpm: f32, idle: f32, max: f32, gear_max: Option<f32>) -> Option<f32> {
    let range_known = idle.is_finite() && max.is_finite() && idle >= 0.0 && max > idle;
    let shift = gear_max
        .filter(|g| range_known && g.is_finite() && *g > idle)
        .map_or(max, |g| g.min(max));
    rpm_fraction(rpm, idle, shift)
}

/// RPM as a fraction of idle..max, 0..1 (engine buzz); `None` when the RPM is
/// unknown or 0 (engine off). A missing or inverted range uses the defaults.
fn rpm_fraction(rpm: f32, idle: f32, max: f32) -> Option<f32> {
    if !rpm.is_finite() || rpm <= 0.0 {
        return None;
    }
    let (idle, max) = if idle.is_finite() && max.is_finite() && idle >= 0.0 && max > idle {
        (idle, max)
    } else {
        (RPM_IDLE_DEFAULT, RPM_MAX_DEFAULT)
    };
    Some(((rpm - idle) / (max - idle)).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_fraction_uses_the_gear_shift_point() {
        // 2nd shifts at 5,500 of 1,000..7,000: 5,500 is full scale.
        assert_eq!(
            shift_fraction(5500.0, 1000.0, 7000.0, Some(5500.0)),
            Some(1.0)
        );
        assert_eq!(
            shift_fraction(3250.0, 1000.0, 7000.0, Some(5500.0)),
            Some(0.5)
        );
        // Above the engine's max, unknown, or not above idle: the engine's max.
        assert_eq!(
            shift_fraction(4000.0, 1000.0, 7000.0, Some(9000.0)),
            Some(0.5)
        );
        assert_eq!(
            shift_fraction(4000.0, 1000.0, 7000.0, Some(f32::NAN)),
            Some(0.5)
        );
        assert_eq!(
            shift_fraction(4000.0, 1000.0, 7000.0, Some(500.0)),
            Some(0.5)
        );
        assert_eq!(shift_fraction(4000.0, 1000.0, 7000.0, None), Some(0.5));
        // No engine range: the defaults, gear ignored.
        assert_eq!(
            shift_fraction(4000.0, f32::NAN, f32::NAN, Some(5000.0)),
            rpm_fraction(4000.0, f32::NAN, f32::NAN)
        );
    }

    #[test]
    fn rpm_fraction_falls_back_to_defaults() {
        assert_eq!(rpm_fraction(4000.0, 1000.0, 7000.0), Some(0.5));
        assert_eq!(rpm_fraction(9999.0, 1000.0, 7000.0), Some(1.0));
        assert_eq!(rpm_fraction(f32::NAN, 1000.0, 7000.0), None);
        assert_eq!(rpm_fraction(0.0, 1000.0, 7000.0), None);
        let fallback = rpm_fraction(4900.0, RPM_IDLE_DEFAULT, RPM_MAX_DEFAULT);
        assert_eq!(rpm_fraction(4900.0, f32::NAN, 7000.0), fallback);
        assert_eq!(rpm_fraction(4900.0, 7000.0, 7000.0), fallback);
        assert_eq!(rpm_fraction(4900.0, 0.0, 0.0), fallback);
    }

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
