//! The game's own input actions while driving (handbrake, horn, lights, ...), reported by the
//! redscript input listener (`redscript/dryverpunk/input_actions.reds`) for `.drvp` dumps.
//! The game only passes an action to its listeners when the game itself received the input,
//! so keys typed into an overlay (Steam, Discord, CET) never show up here.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::time::{Duration, Instant};

use red4ext_rs::log::{info, warn};
use red4ext_rs::types::RedString;
use red4ext_rs::{SdkEnv, call};

use dryverpunk_core::telemetry_export::dump_format::game_action;

/// Actions held now.
static HELD: AtomicU16 = AtomicU16::new(0);
/// Actions pressed since the last [`take_game_actions`], so a tap between frames still shows.
static TAPPED: AtomicU16 = AtomicU16::new(0);

/// When the Mod Settings page's handbrake bind row started listening
/// (`redscript/dryverpunk/handbrake_bind.reds`), if it is.
static LISTEN_BIND: Mutex<Option<Instant>> = Mutex::new(None);
/// The row stops listening after this, so a row clicked and left doesn't keep the bind from
/// pulling.
const LISTEN_FOR: Duration = Duration::from_secs(30);
/// The row stopped listening on [`LISTEN_FOR`], and the page isn't told yet.
static LISTEN_TIMED_OUT: AtomicBool = AtomicBool::new(false);
/// The pointer is over the handbrake bind row (a middle click there unsets it).
static BIND_ROW_HOVERED: AtomicBool = AtomicBool::new(false);

/// `Dryverpunk_ListenHandbrakeBind(on: Bool)`: the handbrake bind row was clicked (`true`) and
/// wants the next input pressed, or stopped listening (`false`).
pub fn listen_handbrake_bind(on: bool) {
    *LISTEN_BIND.lock().unwrap_or_else(|e| e.into_inner()) = on.then(Instant::now);
    LISTEN_TIMED_OUT.store(false, Ordering::Relaxed);
}

/// The settings page is gone: stop listening (the page isn't told, it's closed) and forget the
/// pointer over the row.
pub fn end_bind_row() {
    *LISTEN_BIND.lock().unwrap_or_else(|e| e.into_inner()) = None;
    BIND_ROW_HOVERED.store(false, Ordering::Relaxed);
}

/// If the row stopped listening on its timeout, tell the page, so the row's label stops asking
/// for the gate.
pub fn end_timed_out_listen(env: &SdkEnv) {
    if !LISTEN_TIMED_OUT.swap(false, Ordering::Relaxed) {
        return;
    }
    if let Err(e) = call!("DryverpunkSettings_HandbrakeBindStopped;" () -> bool) {
        warn!(
            env,
            "handbrake bind row: timeout not passed to the page ({e})"
        );
    }
}

/// Whether the handbrake bind row is listening (for at most [`LISTEN_FOR`]).
pub fn listening_handbrake_bind() -> bool {
    let mut since = LISTEN_BIND.lock().unwrap_or_else(|e| e.into_inner());
    if since.is_some_and(|t| t.elapsed() > LISTEN_FOR) {
        *since = None;
        LISTEN_TIMED_OUT.store(true, Ordering::Relaxed);
    }
    since.is_some()
}

/// `Dryverpunk_HoverHandbrakeBind(on: Bool)`: the pointer went over (`true`) or off the
/// handbrake bind row.
pub fn hover_handbrake_bind(on: bool) {
    BIND_ROW_HOVERED.store(on, Ordering::Relaxed);
}

pub fn handbrake_bind_hovered() -> bool {
    BIND_ROW_HOVERED.load(Ordering::Relaxed)
}

/// Put a bind's text in the handbrake bind row, where Apply saves it: `captured` while it
/// listened (`DryverpunkSettings_HandbrakeBindCaptured`), else the row under the pointer
/// (`DryverpunkSettings_HandbrakeBindUnset`, a middle click). Stops listening. Game thread only.
pub fn set_handbrake_bind(env: &SdkEnv, text: &str, captured: bool) {
    listen_handbrake_bind(false);
    let put = if captured {
        call!("DryverpunkSettings_HandbrakeBindCaptured;String" (RedString::from(text)) -> bool)
    } else {
        call!("DryverpunkSettings_HandbrakeBindUnset;" () -> bool)
    };
    match put {
        Ok(true) => info!(env, "handbrake bind row: {text}"),
        Ok(false) => info!(
            env,
            "handbrake bind row: {text}, but the row is gone (page closed)"
        ),
        Err(e) => warn!(
            env,
            "handbrake bind row: {text} not passed to the page ({e})"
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
