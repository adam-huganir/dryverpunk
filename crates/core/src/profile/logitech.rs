//! Logitech wheels (VID `046D`). Only the G923 Xbox edition is measured; the others come from
//! the outside sources on docs/references/wheels.md.

use super::{Products, RevLights, Shifter, WheelProfile};
use crate::pad;

/// The G923's own buttons as the pad buttons they're labeled with
/// (docs/using/hardware/g923.md). + 18 toggles FFB and − 19 the manual gearbox instead; the
/// accept button (the red dial press, 22) starts the engine after a stall, and the dial turns
/// (20, 21) are free.
const G923_PAD: [(usize, u16); 9] = [
    (0, pad::A),
    (1, pad::B),
    (2, pad::X),
    (3, pad::Y),
    (6, pad::START),
    (7, pad::BACK),
    (8, pad::RIGHT_THUMB),
    (9, pad::LEFT_THUMB),
    // Xbox button as RB: the game's pad radio in the car (`VehicleInsideWheel_Button`), so
    // the radio still works while the paddles shift gears.
    (10, pad::RIGHT_SHOULDER),
];

/// Logitech G923 (Xbox and PC; docs/using/hardware/g923.md).
pub const G923: WheelProfile = WheelProfile {
    name: "Logitech G923",
    vid: 0x046D,
    products: Products::Only(&[0xC26E]),
    verified: true,
    rotation_deg: 900.0,
    // A negative magnitude turns the wheel right.
    force_sign: -1.0,
    min_force: 0.04,
    soft_lock_ramp_deg: 10.0,
    steer_axis: 0,
    throttle_axis: 1,
    brake_axis: 5,
    clutch_axis: Some(6),
    pedals_released_at_max: true,
    // Driving Force Shifter: R = 11, 1-6 = 12-17.
    shifter: Some(Shifter {
        reverse: 11,
        first_gear: 12,
        n_forward_gears: 6,
    }),
    // A, the game's own handbrake button.
    handbrake_button: Some(0),
    // Right paddle up, left paddle down.
    upshift_button: Some(4),
    downshift_button: Some(5),
    ffb_toggle_button: Some(18),
    gearbox_toggle_button: Some(19),
    // The accept button, the red dial press: it reads as a start button.
    engine_start_button: Some(22),
    pad_buttons: &G923_PAD,
    rev_lights: RevLights::LogitechEscape,
};

/// The G920's Xbox buttons: the G923 Xbox layout without the + / − and the dial. Menu and View
/// (6 / 7) are in the order the G923 has them; captures of the G920 disagree on it.
const G920_PAD: [(usize, u16); 9] = [
    (0, pad::A),
    (1, pad::B),
    (2, pad::X),
    (3, pad::Y),
    (6, pad::START),
    (7, pad::BACK),
    (8, pad::RIGHT_THUMB),
    (9, pad::LEFT_THUMB),
    (10, pad::RIGHT_SHOULDER),
];

/// Logitech G920 (Xbox and PC, PC mode `C262`): the G923 Xbox layout without the + / − buttons
/// and the dial, so no handbrake or toggle buttons. Unverified.
pub const G920: WheelProfile = WheelProfile {
    name: "Logitech G920",
    products: Products::Only(&[0xC262]),
    verified: false,
    handbrake_button: None,
    ffb_toggle_button: None,
    gearbox_toggle_button: None,
    engine_start_button: None,
    pad_buttons: &G920_PAD,
    ..G923
};

/// The PlayStation layout's buttons as the Xbox buttons in the same places: Cross A, Circle B,
/// Square X, Triangle Y, Options Start, Share Back, R3 / L3 and PS as RB (the radio). The dial
/// press (Enter, 23) starts the engine, as the G923's accept does.
const PLAYSTATION_PAD: [(usize, u16); 9] = [
    (0, pad::A),
    (2, pad::B),
    (1, pad::X),
    (3, pad::Y),
    (9, pad::START),
    (8, pad::BACK),
    (10, pad::RIGHT_THUMB),
    (11, pad::LEFT_THUMB),
    (24, pad::RIGHT_SHOULDER),
];

/// Logitech G29 (PC `C24F`, PS4 switch position `C260`) and the G923 PlayStation edition
/// (`C266`): the PlayStation button layout, with the Driving Force Shifter's gears 1-6 on
/// 12-17 and reverse after them on 18. Verified on a G29 (`C24F`) with the Driving Force Shifter
/// ([#31](https://github.com/adam-huganir/dryverpunk/issues/31)); the G923 PlayStation is untested.
pub const G29: WheelProfile = WheelProfile {
    name: "Logitech G29 / G923 PlayStation",
    products: Products::Only(&[0xC24F, 0xC260, 0xC266]),
    verified: true,
    shifter: Some(Shifter {
        reverse: 18,
        first_gear: 12,
        n_forward_gears: 6,
    }),
    // Cross, the game's own handbrake button.
    handbrake_button: Some(0),
    // + (19) and − (20) are free: as toggles they were pressed by accident while driving
    // (owner of the G29, 2026-12-20). Pause is the kill switch; the binds can still be set.
    ffb_toggle_button: None,
    gearbox_toggle_button: None,
    // The dial press (Enter): it reads as a start button.
    engine_start_button: Some(23),
    pad_buttons: &PLAYSTATION_PAD,
    ..G923
};

/// Logitech G25 (`C299`) and G27 (`C29B`): the clutch is on slider 1. The sources disagree on
/// the shifter's buttons, so there is none until measured (the shifter settings set one).
/// Unverified.
pub const G25_G27: WheelProfile = WheelProfile {
    name: "Logitech G25 / G27",
    products: Products::Only(&[0xC299, 0xC29B]),
    verified: false,
    clutch_axis: Some(7),
    shifter: None,
    handbrake_button: None,
    ffb_toggle_button: None,
    gearbox_toggle_button: None,
    engine_start_button: None,
    pad_buttons: &[],
    ..G923
};

/// Any other Logitech wheel (Driving Force GT, MOMO...): the G923's values. Unverified; the
/// force sign is the one that matters, since a wrong one pushes the wheel away from center.
pub const LOGITECH: WheelProfile = WheelProfile {
    name: "Logitech wheel (G923 values)",
    products: Products::Any,
    verified: false,
    ..G923
};
