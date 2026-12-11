//! Wheel buttons as Xbox pad buttons (docs/using/input-mappings.md): the game sees them on
//! controller 0 through the `XInputGetState` hook (`xinput.rs`), so its own gamepad bindings
//! and contexts decide what each one does (dialogue, menus, radio, combat).
//!
//! - the profile's pass-through buttons (A, B, X, Y, ... on the G923) as themselves;
//! - the D-pad (POV hat) as the pad's D-pad;
//! - the handbrake bind, an external handbrake lever (`handbrake.rs`) and the H-shifter's
//!   handbrake gate (`bind.rs`), as A, the game's pad handbrake;
//! - the paddles as RB/LB, unless they shift gears (`dryverpunk_core::gearbox::Sequential`).

use dryverpunk_core::input::State;
use dryverpunk_core::pad;

/// Which wheel buttons go where.
pub struct PadMap<'a> {
    /// (wheel button, pad button), passed as they are.
    pub pass: &'a [(usize, u16)],
    /// The D-pad (POV hat) as the pad's D-pad.
    pub dpad: bool,
    /// The handbrake is held: its bind, the lever or the H-shifter's gate.
    pub handbrake: bool,
    /// The paddles' binds (up, down) as held, as RB and LB; `None` while they shift gears.
    pub bumpers: Option<(bool, bool)>,
}

/// The pad buttons the wheel holds this tick.
pub fn from_wheel(state: &State, map: &PadMap) -> u16 {
    let held = |b: Option<usize>| b.and_then(|b| state.buttons.get(b)).is_some_and(|&h| h);
    let mut bits = if map.dpad { pad::dpad_bits(state) } else { 0 };
    for &(button, bit) in map.pass {
        if held(Some(button)) {
            bits |= bit;
        }
    }
    if map.handbrake {
        bits |= pad::HANDBRAKE;
    }
    if let Some((up, down)) = map.bumpers {
        if up {
            bits |= pad::RIGHT_SHOULDER;
        }
        if down {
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
        let mut map = PadMap {
            pass: &PASS,
            dpad: true,
            handbrake: false,
            bumpers: None,
        };
        assert_eq!(from_wheel(&held(&[]), &map), 0);
        assert_eq!(from_wheel(&held(&[3]), &map), pad::Y);
        // Paddles shift gears: not bumpers.
        assert_eq!(from_wheel(&held(&[4, 5]), &map), 0);
        map.handbrake = true;
        assert_eq!(from_wheel(&held(&[]), &map), pad::A);
    }

    #[test]
    fn paddles_are_bumpers_when_not_shifting() {
        let map = PadMap {
            pass: &PASS,
            dpad: true,
            handbrake: false,
            bumpers: Some((true, false)),
        };
        assert_eq!(from_wheel(&held(&[]), &map), pad::RIGHT_SHOULDER);
        let map = PadMap {
            bumpers: Some((false, true)),
            ..map
        };
        assert_eq!(from_wheel(&held(&[]), &map), pad::LEFT_SHOULDER);
    }

    #[test]
    fn dpad_goes_to_the_pad() {
        let map = PadMap {
            pass: &[],
            dpad: true,
            handbrake: false,
            bumpers: None,
        };
        let mut state = held(&[]);
        state.pov = 27000;
        assert_eq!(from_wheel(&state, &map), pad::DPAD_LEFT);
    }
}
