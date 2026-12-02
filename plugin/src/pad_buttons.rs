//! Wheel buttons as Xbox pad buttons (docs/using/input-mappings.md): the game sees them on
//! controller 0 through the `XInputGetState` hook (`xinput.rs`), the same device as the
//! XInput steering, so its own gamepad bindings and contexts decide what each one does
//! (dialogue, menus, radio, combat). This replaced holding keyboard keys with `SendInput`,
//! which mixed keyboard input with the pad and needed the player's key bindings.
//!
//! - the profile's pass-through buttons (A, B, X, Y, ... on the G923) as themselves;
//! - the D-pad (POV hat) as the pad's D-pad;
//! - the handbrake button, and an external handbrake lever (`handbrake.rs`), as A, the game's
//!   pad handbrake;
//! - the paddles as RB/LB, unless they shift gears (`gearbox.rs`, [`Sequential`](crate::gearbox::Sequential)).

use dryverpunk_core::profile::pad;
use dryverpunk_core::wheel::State;

/// Which wheel buttons go where.
pub struct PadMap<'a> {
    /// (wheel button, pad button), passed as they are.
    pub pass: &'a [(usize, u16)],
    /// The D-pad (POV hat) as the pad's D-pad.
    pub dpad: bool,
    pub handbrake: Option<usize>,
    /// The paddles (up, down) as RB and LB; `None` while they shift gears.
    pub bumpers: Option<(Option<usize>, Option<usize>)>,
}

/// The pad buttons the wheel holds this tick; `lever` is the external handbrake.
pub fn from_wheel(state: &State, map: &PadMap, lever: bool) -> u16 {
    let held = |b: Option<usize>| b.and_then(|b| state.buttons.get(b)).is_some_and(|&h| h);
    let mut bits = if map.dpad { state.dpad_pad_bits() } else { 0 };
    for &(button, bit) in map.pass {
        if held(Some(button)) {
            bits |= bit;
        }
    }
    if lever || held(map.handbrake) {
        bits |= pad::HANDBRAKE;
    }
    if let Some((up, down)) = map.bumpers {
        if held(up) {
            bits |= pad::RIGHT_SHOULDER;
        }
        if held(down) {
            bits |= pad::LEFT_SHOULDER;
        }
    }
    bits
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(buttons: &[usize]) -> State {
        let mut state = State {
            axes: [0; 8],
            pov: u32::MAX,
            buttons: [false; 128],
        };
        for &b in buttons {
            state.buttons[b] = true;
        }
        state
    }

    const PASS: [(usize, u16); 2] = [(0, pad::A), (3, pad::Y)];

    #[test]
    fn buttons_pass_through_and_handbrake_is_a() {
        let map = PadMap {
            pass: &PASS,
            dpad: true,
            handbrake: Some(22),
            bumpers: None,
        };
        assert_eq!(from_wheel(&held(&[]), &map, false), 0);
        assert_eq!(from_wheel(&held(&[3]), &map, false), pad::Y);
        assert_eq!(from_wheel(&held(&[22]), &map, false), pad::A);
        assert_eq!(from_wheel(&held(&[]), &map, true), pad::A);
        // Paddles shift gears: not bumpers.
        assert_eq!(from_wheel(&held(&[4, 5]), &map, false), 0);
    }

    #[test]
    fn paddles_are_bumpers_when_not_shifting() {
        let map = PadMap {
            pass: &PASS,
            dpad: true,
            handbrake: None,
            bumpers: Some((Some(4), Some(5))),
        };
        assert_eq!(from_wheel(&held(&[4]), &map, false), pad::RIGHT_SHOULDER);
        assert_eq!(from_wheel(&held(&[5]), &map, false), pad::LEFT_SHOULDER);
    }

    #[test]
    fn dpad_goes_to_the_pad() {
        let map = PadMap {
            pass: &[],
            dpad: true,
            handbrake: None,
            bumpers: None,
        };
        let mut state = held(&[]);
        state.pov = 27000;
        assert_eq!(from_wheel(&state, &map, false), pad::DPAD_LEFT);
    }
}
