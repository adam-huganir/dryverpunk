//! Xbox pad buttons (`XINPUT_GAMEPAD_*` bits): what the wheel's buttons and D-pad become
//! for the game (the profiles' `pad_buttons`).

use crate::input::State;

// The binds' POV bits are XInput's D-pad bits, so a POV bind reads `dpad_bits` as it is.
pub const DPAD_UP: u16 = input_binds::pov::UP;
pub const DPAD_DOWN: u16 = input_binds::pov::DOWN;
pub const DPAD_LEFT: u16 = input_binds::pov::LEFT;
pub const DPAD_RIGHT: u16 = input_binds::pov::RIGHT;
pub const START: u16 = 0x0010;
pub const BACK: u16 = 0x0020;
pub const LEFT_THUMB: u16 = 0x0040;
pub const RIGHT_THUMB: u16 = 0x0080;
pub const LEFT_SHOULDER: u16 = 0x0100;
pub const RIGHT_SHOULDER: u16 = 0x0200;
pub const A: u16 = 0x1000;
pub const B: u16 = 0x2000;
pub const X: u16 = 0x4000;
pub const Y: u16 = 0x8000;
/// The game's handbrake on the pad (`Vehicle_Handbrake`, game 2.50).
pub const HANDBRAKE: u16 = A;

/// Every button with its name, for the log.
pub const NAMES: [(u16, &str); 14] = [
    (DPAD_UP, "up"),
    (DPAD_DOWN, "down"),
    (DPAD_LEFT, "left"),
    (DPAD_RIGHT, "right"),
    (START, "start"),
    (BACK, "back"),
    (LEFT_THUMB, "LS"),
    (RIGHT_THUMB, "RS"),
    (LEFT_SHOULDER, "LB"),
    (RIGHT_SHOULDER, "RB"),
    (A, "A"),
    (B, "B"),
    (X, "X"),
    (Y, "Y"),
];

/// The held buttons as text ("up+A"), or "-".
pub fn text(buttons: u16) -> String {
    let held: Vec<&str> = NAMES
        .iter()
        .filter(|(bit, _)| buttons & bit != 0)
        .map(|(_, name)| *name)
        .collect();
    if held.is_empty() {
        "-".into()
    } else {
        held.join("+")
    }
}

/// The D-pad (first POV hat) as pad D-pad bits; a diagonal sets two.
pub fn dpad_bits(state: &State) -> u16 {
    let Some(d) = state.dpad_degrees() else {
        return 0;
    };
    // Each direction covers its 90° quarter plus the diagonals either side.
    let near = |center: u32| {
        let off = (d + 360 - center) % 360;
        off <= 45 || off >= 315
    };
    [
        (0, DPAD_UP),
        (90, DPAD_RIGHT),
        (180, DPAD_DOWN),
        (270, DPAD_LEFT),
    ]
    .iter()
    .filter(|(center, _)| near(*center))
    .fold(0, |bits, (_, bit)| bits | bit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::with_buttons;

    #[test]
    fn text_names_held_buttons() {
        assert_eq!(text(0), "-");
        assert_eq!(text(A | DPAD_UP), "up+A");
    }

    #[test]
    fn dpad_bits_from_the_pov_angle() {
        let at = |pov: u32| State {
            pov,
            ..with_buttons(&[])
        };
        assert_eq!(dpad_bits(&at(u32::MAX)), 0);
        assert_eq!(dpad_bits(&at(0)), DPAD_UP);
        assert_eq!(dpad_bits(&at(9000)), DPAD_RIGHT);
        assert_eq!(dpad_bits(&at(4500)), DPAD_UP | DPAD_RIGHT);
        assert_eq!(dpad_bits(&at(31500)), DPAD_UP | DPAD_LEFT);
        assert_eq!(dpad_bits(&at(18000)), DPAD_DOWN);
    }
}
