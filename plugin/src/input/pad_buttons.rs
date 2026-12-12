//! Binds as Xbox pad buttons (docs/using/input-mappings.md): the game sees them on controller 0
//! through the `XInputGetState` hook (`xinput.rs`), so its own gamepad bindings and contexts
//! decide what each one does (dialogue, menus, radio, combat).
//!
//! - the Game actions binds (`pad.*`; by default the wheel's A, B, X, Y, D-pad, ...) as their
//!   pad buttons;
//! - the handbrake bind, an external handbrake lever (`handbrake.rs`) and the H-shifter's
//!   handbrake gate (`bind.rs`), as A, the game's pad handbrake;
//! - the paddles as RB/LB, unless they shift gears (`dryverpunk_core::gearbox::Sequential`).

use dryverpunk_core::pad;

/// What's held this tick.
pub struct PadMap {
    /// The pad buttons of the Game actions binds held (`tick::mapping::Mapping::pad`).
    pub actions: u16,
    /// The handbrake is held: its bind, the lever or the H-shifter's gate.
    pub handbrake: bool,
    /// The paddles' binds (up, down) as held, as RB and LB; `None` while they shift gears.
    pub bumpers: Option<(bool, bool)>,
}

/// The pad buttons held this tick.
pub fn bits(map: &PadMap) -> u16 {
    let mut bits = map.actions;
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

    #[test]
    fn actions_pass_and_handbrake_is_a() {
        let mut map = PadMap {
            actions: pad::Y | pad::DPAD_LEFT,
            handbrake: false,
            bumpers: None,
        };
        assert_eq!(bits(&map), pad::Y | pad::DPAD_LEFT);
        map.actions = 0;
        assert_eq!(bits(&map), 0);
        map.handbrake = true;
        assert_eq!(bits(&map), pad::A);
    }

    #[test]
    fn paddles_are_bumpers_when_not_shifting() {
        let map = PadMap {
            actions: 0,
            handbrake: false,
            bumpers: Some((true, false)),
        };
        assert_eq!(bits(&map), pad::RIGHT_SHOULDER);
        let map = PadMap {
            bumpers: Some((false, true)),
            ..map
        };
        assert_eq!(bits(&map), pad::LEFT_SHOULDER);
    }
}
