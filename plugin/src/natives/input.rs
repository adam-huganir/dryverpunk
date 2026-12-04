//! The game's own input actions while driving (handbrake, horn, lights, ...), reported by the
//! redscript input listener (`redscript/dryverpunk/input_actions.reds`) for `.drvp` dumps.
//! The game only passes an action to its listeners when the game itself received the input,
//! so keys typed into an overlay (Steam, Discord, CET) never show up here.

use std::sync::atomic::{AtomicU16, Ordering};

use dryverpunk_core::telemetry_export::dump_format::game_action;

/// Actions held now.
static HELD: AtomicU16 = AtomicU16::new(0);
/// Actions pressed since the last [`take_game_actions`], so a tap between frames still shows.
static TAPPED: AtomicU16 = AtomicU16::new(0);

/// `Dryverpunk_GameAction(index: Int32, down: Bool)`: game action `index` (bit `index` of
/// [`game_action`], `DryverpunkGameAction` in the script) was pressed or released. Other
/// indices are ignored.
pub fn game_action(index: i32, down: bool) {
    let Some(bit) = action_bit(index) else {
        return;
    };
    if down {
        HELD.fetch_or(bit, Ordering::Relaxed);
        TAPPED.fetch_or(bit, Ordering::Relaxed);
    } else {
        HELD.fetch_and(!bit, Ordering::Relaxed);
    }
}

fn action_bit(index: i32) -> Option<u16> {
    let bit = 1u16.checked_shl(u32::try_from(index).ok()?)?;
    (bit & game_action::GAME_MASK != 0).then_some(bit)
}

/// The actions held now or pressed since the last call ([`game_action`] bits).
pub fn take_game_actions() -> u16 {
    HELD.load(Ordering::Relaxed) | TAPPED.swap(0, Ordering::Relaxed)
}

/// Forget every action (capture closed, so a release the listener missed can't stick).
pub fn clear() {
    HELD.store(0, Ordering::Relaxed);
    TAPPED.store(0, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_game_action_indices_map_to_bits() {
        assert_eq!(action_bit(0), Some(game_action::HANDBRAKE));
        assert_eq!(action_bit(10), Some(game_action::VEHICLE_INSIDE_WHEEL));
        assert_eq!(action_bit(11), None);
        assert_eq!(action_bit(13), None); // Dryverpunk hotkeys come from the plugin itself
        assert_eq!(action_bit(-1), None);
        assert_eq!(action_bit(99), None);
    }

    #[test]
    fn taps_survive_until_taken_and_holds_until_released() {
        clear();
        game_action(1, true);
        game_action(1, false);
        game_action(0, true);
        assert_eq!(
            take_game_actions(),
            game_action::HANDBRAKE | game_action::VEHICLE_HORN
        );
        assert_eq!(take_game_actions(), game_action::HANDBRAKE);
        game_action(0, false);
        assert_eq!(take_game_actions(), 0);
    }
}
