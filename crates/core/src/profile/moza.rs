//! Moza wheel bases (VID `346E`, Gudsen Technology). None is measured yet; the values come from
//! the outside sources on docs/references/wheels.md. The VID also covers Moza's pedals,
//! shifters and handbrakes, so the profile lists the bases' product IDs.

use super::{Products, RevLights, WheelProfile};

/// R3, R5, R9, R12 and R16 / R21 / R25 Ultra bases, V1 and V2 product IDs (Linux
/// `hid-ids.h`).
const BASES: [u16; 10] = [
    0x0005, 0x0015, // R3
    0x0004, 0x0014, // R5
    0x0002, 0x0012, // R9
    0x0006, 0x0016, // R12
    0x0000, 0x0010, // R16 / R21 / R25 Ultra
];

/// Moza bases with the pedals on the base. Unverified: the steering axis and the plain
/// DirectInput force sign are from Moza's own DirectInput sample; the pedal axes (throttle Z,
/// brake Rz) and the paddles are from community mappings, and the pedal direction is a guess.
/// The rotation is whatever Pit House's maximum steering angle is set to; 900° here, so set
/// Pit House to 900° or the `wheel.rotation_deg` setting to match.
pub const MOZA: WheelProfile = WheelProfile {
    name: "Moza wheel base",
    vid: 0x346E,
    products: Products::Only(&BASES),
    verified: false,
    rotation_deg: 900.0,
    force_sign: 1.0,
    min_force: 0.0,
    soft_lock_ramp_deg: 20.0,
    steer_axis: 0,
    throttle_axis: 2,
    brake_axis: 5,
    clutch_axis: None,
    pedals_released_at_max: false,
    shifter: None,
    handbrake_button: None,
    // ES wheel paddles.
    upshift_button: Some(12),
    downshift_button: Some(13),
    ffb_toggle_button: None,
    gearbox_toggle_button: None,
    engine_start_button: None,
    pad_buttons: &[],
    rev_lights: RevLights::None,
};
