//! The H-shifter as a handbrake (`handbrake.h_shifter`, docs/using/settings.md): one gate of
//! the lever, a wheel button, holds the game's handbrake; neutral and the other gates release
//! it. `pad_buttons.rs` turns it into the pad's handbrake button.
//!
//! The gate is `handbrake.h_shifter_gate`, a wheel button, or the profile's 4th gear at -1. It's
//! learned from the lever: while `handbrake.h_shifter_learn` is on, the next wheel button that
//! goes down is the gate. The tick then sets both settings and has the Mod Settings page save
//! them (`redscript/dryverpunk/handbrake_gate.reds`).

use dryverpunk_core::input::{Shifter, State};

use crate::settings::Settings;

#[derive(Default)]
pub struct ShifterHandbrake {
    /// The buttons held last tick (empty without a wheel), so learning takes a button that
    /// goes down, not one already held.
    held: Vec<bool>,
}

/// The gate in use: the `handbrake.h_shifter_gate` button, or at -1 the profile's 4th gear.
pub fn gate(setting: i32, shifter: Option<Shifter>) -> Option<usize> {
    usize::try_from(setting)
        .ok()
        .or(shifter.map(|s| s.first_gear + 3))
}

/// The first button held in `now` that wasn't in `before`.
fn pressed(before: &[bool], now: &[bool]) -> Option<usize> {
    now.iter()
        .zip(before)
        .position(|(&now, &before)| now && !before)
}

impl ShifterHandbrake {
    /// Read the wheel this tick. Returns whether the lever is in the gate (never while
    /// learning), and while learning, the button just pressed: the new gate.
    pub fn update(
        &mut self,
        state: Option<&State>,
        s: &Settings,
        shifter: Option<Shifter>,
    ) -> (bool, Option<usize>) {
        let Some(state) = state else {
            self.held.clear();
            return (false, None);
        };
        let learned = if s.shifter_handbrake_learn {
            pressed(&self.held, &state.buttons)
        } else {
            None
        };
        self.held = state.buttons.to_vec();
        let pulled = !s.shifter_handbrake_learn
            && gate(s.shifter_handbrake_gate, shifter)
                .is_some_and(|b| state.buttons.get(b).is_some_and(|&h| h));
        (pulled, learned)
    }
}

/// The gate for the overlay: its button and the profile's gear there.
pub fn text(s: &Settings, shifter: Option<Shifter>) -> String {
    if s.shifter_handbrake_learn {
        return "learning: move the lever into the gate".into();
    }
    let Some(button) = gate(s.shifter_handbrake_gate, shifter) else {
        return "no gate (no shifter in the profile)".into();
    };
    let gear = shifter.and_then(|sh| {
        if button == sh.reverse {
            Some("reverse".to_string())
        } else {
            (sh.first_gear..sh.first_gear + 6)
                .contains(&button)
                .then(|| format!("gear {}", button - sh.first_gear + 1))
        }
    });
    match gear {
        Some(g) => format!("button {button} ({g})"),
        None => format!("button {button}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIFTER: Shifter = Shifter {
        reverse: 11,
        first_gear: 12,
    };

    fn state(held: &[usize]) -> State {
        let mut buttons = [false; 128];
        for &b in held {
            buttons[b] = true;
        }
        State {
            axes: [0; 8],
            pov: u32::MAX,
            buttons,
        }
    }

    fn settings(gate: i32, learn: bool) -> Settings {
        Settings {
            shifter_handbrake: true,
            shifter_handbrake_gate: gate,
            shifter_handbrake_learn: learn,
            ..Settings::default()
        }
    }

    #[test]
    fn fourth_gear_pulls_by_default_and_other_gates_release() {
        let (mut h, s) = (ShifterHandbrake::default(), settings(-1, false));
        let mut tick = |held: &[usize]| h.update(Some(&state(held)), &s, Some(SHIFTER));
        assert_eq!(tick(&[15]), (true, None));
        assert_eq!(tick(&[]), (false, None));
        for b in [11, 12, 13, 14, 16, 17] {
            assert_eq!(tick(&[b]), (false, None), "button {b}");
        }
        // Without a shifter in the profile, nothing pulls until a gate is set.
        assert_eq!(gate(-1, None), None);
    }

    #[test]
    fn a_set_gate_replaces_the_profiles_fourth() {
        let (mut h, s) = (ShifterHandbrake::default(), settings(11, false));
        assert!(h.update(Some(&state(&[11])), &s, Some(SHIFTER)).0);
        assert!(!h.update(Some(&state(&[15])), &s, Some(SHIFTER)).0);
        assert_eq!(gate(11, None), Some(11));
    }

    #[test]
    fn learning_takes_a_button_that_goes_down_and_never_pulls() {
        let (mut h, s) = (ShifterHandbrake::default(), settings(-1, true));
        let mut tick = |held: &[usize]| h.update(Some(&state(held)), &s, Some(SHIFTER));
        // The first tick has nothing to compare with; the lever resting in 4th isn't taken.
        assert_eq!(tick(&[15]), (false, None));
        assert_eq!(tick(&[15]), (false, None));
        assert_eq!(tick(&[]), (false, None));
        assert_eq!(tick(&[11]), (false, Some(11)));
    }

    #[test]
    fn the_overlay_names_the_gate() {
        let t = |gate: i32, sh| text(&settings(gate, false), sh);
        assert_eq!(t(-1, Some(SHIFTER)), "button 15 (gear 4)");
        assert_eq!(t(11, Some(SHIFTER)), "button 11 (reverse)");
        assert_eq!(t(3, Some(SHIFTER)), "button 3");
        assert_eq!(t(-1, None), "no gate (no shifter in the profile)");
    }
}
