//! The game's own input actions while driving (handbrake, horn, lights, ...), reported by the
//! redscript input listener (`redscript/dryverpunk/input_actions.reds`) for `.drvp` dumps.
//! The game only passes an action to its listeners when the game itself received the input,
//! so keys typed into an overlay (Steam, Discord, CET) never show up here.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{Duration, Instant};

use red4ext_rs::log::{info, warn};
use red4ext_rs::{SdkEnv, call};

use dryverpunk_core::telemetry_export::dump_format::game_action;

/// Actions held now.
static HELD: AtomicU16 = AtomicU16::new(0);
/// Actions pressed since the last [`take_game_actions`], so a tap between frames still shows.
static TAPPED: AtomicU16 = AtomicU16::new(0);

/// When the Mod Settings page's handbrake gate row started waiting for the H-shifter
/// (`redscript/dryverpunk/handbrake_gate.reds`), if it is.
static LISTEN_GATE: Mutex<Option<Instant>> = Mutex::new(None);
/// The row stops waiting after this, so a row clicked and left doesn't keep the gate from
/// pulling.
const LISTEN_FOR: Duration = Duration::from_secs(30);

/// `Dryverpunk_ListenHandbrakeGate(on: Bool)`: the handbrake gate row was clicked (`true`) and
/// wants the next wheel button pressed, or stopped waiting (`false`).
pub fn listen_handbrake_gate(on: bool) {
    *LISTEN_GATE.lock().unwrap_or_else(|e| e.into_inner()) = on.then(Instant::now);
}

/// Whether the handbrake gate row is waiting for a wheel button (for at most [`LISTEN_FOR`]).
pub fn listening_handbrake_gate() -> bool {
    let mut since = LISTEN_GATE.lock().unwrap_or_else(|e| e.into_inner());
    if since.is_some_and(|t| t.elapsed() > LISTEN_FOR) {
        *since = None;
    }
    since.is_some()
}

/// A wheel button went down while the handbrake gate row was waiting: stop listening and put
/// it in the row (`DryverpunkSettings_HandbrakeGateCaptured`), where Apply saves it. Game
/// thread only.
pub fn capture_handbrake_gate(env: &SdkEnv, button: usize) {
    listen_handbrake_gate(false);
    let put = i32::try_from(button)
        .map_err(|e| e.to_string())
        .and_then(|b| {
            call!("DryverpunkSettings_HandbrakeGateCaptured;Int32" (b) -> bool)
                .map_err(|e| e.to_string())
        });
    match put {
        Ok(true) => info!(env, "handbrake gate row: button {button}"),
        Ok(false) => info!(
            env,
            "handbrake gate row: button {button} pressed, but the row is gone (page closed)"
        ),
        Err(e) => warn!(
            env,
            "handbrake gate row: button {button} not passed to the page ({e})"
        ),
    }
}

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
