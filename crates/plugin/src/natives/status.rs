//! What the plugin reports to the CET mod each tick: the overlay text, the build version, the
//! wheel in use and its rotation, the rim position, the pedals, and the record key's presses.

use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, Ordering};

use atomic_float::AtomicF32;
use red4ext_rs::types::RedString;

use crate::version::BUILD_VERSION;

/// The overlay text, written every tick by the game loop and read by CET. It has its own
/// lock so a CET call never waits on (or re-enters) the game-loop state in `PROBE`.
static STATUS: Mutex<String> = Mutex::new(String::new());

pub fn set_status(text: String) {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = text;
}

/// `Dryverpunk_Version() -> String`: the build version, checked by the CET mod against its own.
pub fn version() -> String {
    BUILD_VERSION.to_string()
}

/// `Dryverpunk_Status() -> String`, called from the CET overlay.
pub fn status() -> String {
    STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The wheel position (-1 left .. 1 right), NaN without a wheel. Read by the CET mod so
/// recordings line up wheel input with vehicle response.
static STEER: AtomicF32 = AtomicF32::new(f32::NAN);

pub fn set_steer(value: f32) {
    STEER.store(value, Ordering::Relaxed);
}

/// `Dryverpunk_Steer() -> Float`, called from the CET mod (telemetry.lua).
pub fn steer() -> f32 {
    STEER.load(Ordering::Relaxed)
}

/// Pedals as 0 (released) .. 1 (pressed): throttle, brake, clutch. NaN without a wheel. Read
/// by the CET export telemetry window.
static PEDALS: [AtomicF32; 3] = [const { AtomicF32::new(f32::NAN) }; 3];

pub fn set_pedals(values: [f32; 3]) {
    for (slot, value) in PEDALS.iter().zip(values) {
        slot.store(value, Ordering::Relaxed);
    }
}

/// `Dryverpunk_Pedal(index: Int32) -> Float`: 0 throttle, 1 brake, 2 clutch.
pub fn pedal(index: i32) -> f32 {
    usize::try_from(index)
        .ok()
        .and_then(|i| PEDALS.get(i))
        .map_or(f32::NAN, |value| value.load(Ordering::Relaxed))
}

/// The wheel in use and its resolved mapping, as text for the CET window, and its rotation
/// (degrees lock to lock), written every tick.
static WHEEL_TEXT: Mutex<String> = Mutex::new(String::new());
static WHEEL_ROTATION: AtomicF32 = AtomicF32::new(900.0);

pub fn set_wheel(text: String, rotation_deg: f32) {
    *WHEEL_TEXT.lock().unwrap_or_else(|e| e.into_inner()) = text;
    WHEEL_ROTATION.store(rotation_deg, Ordering::Relaxed);
}

/// `Dryverpunk_Wheel() -> String`: device, profile and mapping in use.
pub fn wheel_text() -> RedString {
    RedString::from(
        WHEEL_TEXT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_str(),
    )
}

/// `Dryverpunk_WheelRotation() -> Float`: the wheel's rotation, degrees lock to lock.
pub fn wheel_rotation() -> f32 {
    WHEEL_ROTATION.load(Ordering::Relaxed)
}

/// The shift mode in use (`gearbox.shift_mode`: 0 shifter, 1 paddles, 2 both), which is
/// paddles on a motorcycle and with the handbrake bind on an H-shifter gate.
static SHIFT_MODE: AtomicI32 = AtomicI32::new(2);

pub fn set_shift_mode(mode: i32) {
    SHIFT_MODE.store(mode, Ordering::Relaxed);
}

/// `Dryverpunk_ShiftMode() -> Int32`: the shift mode in use, for the CET window.
pub fn shift_mode() -> i32 {
    SHIFT_MODE.load(Ordering::Relaxed)
}
