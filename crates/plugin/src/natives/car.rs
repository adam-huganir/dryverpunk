//! What the CET mod pushes about the player's car and the game, mostly from TweakDB and
//! blackboards that are awkward to read here: the hub menu flag, CET overlay flag, vehicle
//! name/record info, and the blackboard gear and RPM fallback.

use std::sync::Mutex;

use red4ext_rs::types::RedString;
use red4ext_rs::{PluginOps, call};

use crate::Dryverpunk;
use crate::log::info;

use super::Reported;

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

/// `Dryverpunk_NoteCar(text: String)`, called by the CET mod once per car: a line of the car's
/// TweakDB data for the plugin log, such as its drive helpers (`vehicle_data.lua`), so a drive
/// can be read without the CET console.
pub fn note_car(text: RedString) {
    let text = text.to_string();
    let text: String = text.chars().filter(|c| !c.is_control()).take(600).collect();
    info!(Dryverpunk::env(), "car data: {text}");
}

/// The record names the CET mod read for the player's car, one per line, waiting for the tick
/// ([`take_car_records`]).
static CAR_RECORDS: Mutex<Option<String>> = Mutex::new(None);

/// `Dryverpunk_CarRecords(records: String)`, called by the CET mod once per car: its vehicle,
/// drive model, engine and drive helper record names, one per line, for
/// `dryverpunk_core::other_mods::detect`.
pub fn car_records(records: RedString) {
    *CAR_RECORDS.lock().unwrap_or_else(|e| e.into_inner()) = Some(records.to_string());
}

/// The records pushed since the last call, if any.
pub fn take_car_records() -> Option<String> {
    CAR_RECORDS.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Shows `text` on the HUD's warning line for `seconds` (`DryverpunkNotify`, `notify.reds`).
/// `Ok(false)` with no HUD. Game thread only.
pub fn notify(text: &str, seconds: f32) -> Result<bool, String> {
    call!("DryverpunkNotify;StringFloat" (RedString::from(text), seconds) -> bool)
        .map_err(|e| e.to_string())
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
