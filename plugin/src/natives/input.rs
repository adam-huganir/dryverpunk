//! The game's own input actions while driving (handbrake, horn, lights, ...), reported by the
//! redscript input listener (`redscript/dryverpunk/input_actions.reds`) for `.drvp` dumps.
//! The game only passes an action to its listeners when the game itself received the input,
//! so keys typed into an overlay (Steam, Discord, CET) never show up here.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::time::{Duration, Instant};

use crate::input::bind::Accepts;
use crate::log::{info, warn};
use crate::settings::{Kind, SCHEMA};
use red4ext_rs::types::RedString;
use red4ext_rs::{SdkEnv, call};

use dryverpunk_core::telemetry_export::frame::game_action;

/// Actions held now.
static HELD: AtomicU16 = AtomicU16::new(0);
/// Actions pressed since the last [`take_game_actions`], so a tap between frames still shows.
static TAPPED: AtomicU16 = AtomicU16::new(0);

/// The Mod Settings bind row that listens (`redscript/dryverpunk/bind_rows.reds`), by its
/// field name, and since when.
static LISTEN: Mutex<Option<(String, Instant)>> = Mutex::new(None);
/// A row stops listening after this, so a row clicked and left doesn't keep its bind from
/// acting.
const LISTEN_FOR: Duration = Duration::from_secs(30);
/// The row stopped listening on [`LISTEN_FOR`], and the page isn't told yet.
static LISTEN_TIMED_OUT: AtomicBool = AtomicBool::new(false);
/// The pointer is over a bind row (a middle click there puts back its default).
static BIND_ROW_HOVERED: AtomicBool = AtomicBool::new(false);

fn listen_slot() -> std::sync::MutexGuard<'static, Option<(String, Instant)>> {
    LISTEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// `Dryverpunk_ListenBind(name: String, on: Bool)`: the bind row of setting field `name` was
/// clicked (`true`) and wants the next input, or stopped listening (`false`).
pub fn listen_bind(name: RedString, on: bool) {
    set_listening(on.then(|| name.to_string()));
}

fn set_listening(name: Option<String>) {
    *listen_slot() = name.map(|n| (n, Instant::now()));
    LISTEN_TIMED_OUT.store(false, Ordering::Relaxed);
}

/// The settings page is gone: stop listening (the page isn't told, it's closed) and forget the
/// pointer over a row.
pub fn end_bind_row() {
    *listen_slot() = None;
    BIND_ROW_HOVERED.store(false, Ordering::Relaxed);
}

/// If the row stopped listening on its timeout, tell the page, so the row's label stops asking
/// for the input.
pub fn end_timed_out_listen(env: &SdkEnv) {
    if !LISTEN_TIMED_OUT.swap(false, Ordering::Relaxed) {
        return;
    }
    if let Err(e) = call!("DryverpunkSettings_BindStopped;" () -> bool) {
        warn!(env, "bind row: timeout not passed to the page ({e})");
    }
}

/// What the listening row takes (for at most [`LISTEN_FOR`]), if a bind's row listens.
pub fn listening() -> Option<Accepts> {
    let mut slot = listen_slot();
    if slot.as_ref().is_some_and(|(_, t)| t.elapsed() > LISTEN_FOR) {
        *slot = None;
        LISTEN_TIMED_OUT.store(true, Ordering::Relaxed);
    }
    let (name, _) = slot.as_ref()?;
    SCHEMA
        .iter()
        .find(|d| d.field == name)
        .and_then(|d| match d.kind {
            Kind::Bind { accepts, .. } => Some(accepts),
            _ => None,
        })
}

/// `Dryverpunk_HoverBind(on: Bool)`: the pointer went over (`true`) or off a bind row.
pub fn hover_bind(on: bool) {
    BIND_ROW_HOVERED.store(on, Ordering::Relaxed);
}

pub fn bind_hovered() -> bool {
    BIND_ROW_HOVERED.load(Ordering::Relaxed)
}

/// Put a bind's text in the listening row, where Apply saves it
/// (`DryverpunkSettings_BindCaptured`). Stops listening. Game thread only.
pub fn set_bind(env: &SdkEnv, text: &str) {
    set_listening(None);
    let put = call!("DryverpunkSettings_BindCaptured;String" (RedString::from(text)) -> bool);
    report(env, text, put);
}

/// Put back the default of the row under the pointer (a middle click,
/// `DryverpunkSettings_BindUnset`). Stops listening. Game thread only.
pub fn reset_hovered_bind(env: &SdkEnv) {
    set_listening(None);
    let put = call!("DryverpunkSettings_BindUnset;" () -> bool);
    report(env, "default", put);
}

fn report<E: std::fmt::Display>(env: &SdkEnv, text: &str, put: Result<bool, E>) {
    match put {
        Ok(true) => info!(env, "bind row: {text}"),
        Ok(false) => info!(env, "bind row: {text}, but the row is gone (page closed)"),
        Err(e) => warn!(env, "bind row: {text} not passed to the page ({e})"),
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

/// A Vehicle bind (`vehicle.*`) was pressed (`down`) or released: act on the car the player
/// drives (`DryverpunkVehicle_Act`, `redscript/dryverpunk/vehicle_actions.reds`), and log
/// what the script reports it did (`headlights high beams`, `blinker 1`, ...). Returns that
/// report; `None` with no car driven or when the call failed. Game thread only.
pub fn vehicle_action(env: &SdkEnv, action: &str, down: bool) -> Option<String> {
    log_evs_once(env);
    match call!("DryverpunkVehicle_Act;StringBool" (RedString::from(action), down) -> RedString) {
        Ok(done) if done.is_empty() => {
            info!(env, "vehicle action: {action}, but no car driven");
            None
        }
        Ok(done) => {
            let done = done.to_string();
            if down {
                info!(env, "vehicle action: {action}: {done}");
            }
            Some(done)
        }
        Err(e) => {
            warn!(
                env,
                "vehicle action: {action} not passed to the script ({e})"
            );
            None
        }
    }
}

/// Enhanced Vehicle System replaces many of the same car controls: noted in the log on the
/// first Vehicle bind used (docs/using/input-mappings.md#vehicle-binds).
fn log_evs_once(env: &SdkEnv) {
    static CHECKED: AtomicBool = AtomicBool::new(false);
    if CHECKED.swap(true, Ordering::Relaxed) {
        return;
    }
    if let Ok(true) = call!("DryverpunkVehicle_EvsLoaded;" () -> bool) {
        info!(
            env,
            "Enhanced Vehicle System is loaded: it has its own engine, door and lights controls, so leave those Vehicle binds unset (docs: Input mappings)"
        );
    }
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
