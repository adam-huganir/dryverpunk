//! Wheel buttons as Xbox pad buttons (docs/using/input-mappings.md): the game sees them on
//! controller 0 through the `XInputGetState` hook (`xinput.rs`), so its own gamepad bindings
//! and contexts decide what each one does (dialogue, menus, radio, combat).
//!
//! - the profile's pass-through buttons (A, B, X, Y, ... on the G923) as themselves;
//! - the D-pad (POV hat) as the pad's D-pad;
//! - the handbrake button, an external handbrake lever (`handbrake.rs`) and the H-shifter's
//!   handbrake gate ([`shifter_pulls`]), as A, the game's pad handbrake;
//! - the paddles as RB/LB, unless they shift gears (`dryverpunk_core::gearbox::Sequential`).

use dryverpunk_core::input::{Gear, State};
use dryverpunk_core::pad;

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

/// Whether the H-shifter as a handbrake (`handbrake.h_shifter`) is pulled: the lever is in
/// `gate`, the `handbrake.h_shifter_gate` choice (0..=5 for 1st to 6th, 6 for reverse).
/// Neutral and every other gate release it.
pub fn shifter_pulls(gear: Gear, gate: i32) -> bool {
    match gear {
        Gear::Forward(n) => i32::from(n) == gate + 1,
        Gear::Reverse => gate == 6,
        Gear::Neutral => false,
    }
}

/// The pad buttons the wheel holds this tick; `lever` is the external handbrake or the
/// H-shifter's handbrake gate.
pub fn from_wheel(state: &State, map: &PadMap, lever: bool) -> u16 {
    let held = |b: Option<usize>| b.and_then(|b| state.buttons.get(b)).is_some_and(|&h| h);
    let mut bits = if map.dpad { pad::dpad_bits(state) } else { 0 };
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
    fn handbrake_gate_pulls_and_other_gates_release() {
        // The default gate, 3rd.
        assert!(shifter_pulls(Gear::Forward(3), 2));
        assert!(!shifter_pulls(Gear::Neutral, 2));
        assert!(!shifter_pulls(Gear::Reverse, 2));
        for n in [1, 2, 4, 5, 6] {
            assert!(!shifter_pulls(Gear::Forward(n), 2), "gear {n}");
        }
        assert!(shifter_pulls(Gear::Forward(1), 0));
        assert!(shifter_pulls(Gear::Forward(6), 5));
        assert!(shifter_pulls(Gear::Reverse, 6));
        assert!(!shifter_pulls(Gear::Forward(6), 6));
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
