//! Per-vehicle automatic-gearbox suppression for the manual gearbox
//! (docs/tasks/09-manual-gearbox.md).
//!
//! Detours `Transmission::ChangeGear` (`bool (Transmission*, int requestedGear, bool instant,
//! bool force)`), the sole reader of the global `Vehicle/BlockChangeGear` game option, and
//! returns `0` (false) only when the call targets the player's currently driven vehicle while
//! the manual gearbox is actively writing gears.
//!
//! NPC vehicles (races, traffic, chases) have different transmission pointers and pass straight
//! through to the original function; passenger scenes and on-foot play clear
//! `PLAYER_TRANSMISSION` to `0`, so they also pass through untouched.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::log::{error, info};
use red4ext_rs::{SdkEnv, addr_hashes, hooks};

use super::offsets::TRANSMISSION_CHANGE_GEAR;
use super::player_vehicle::PLAYER_TRANSMISSION;

hooks! {
    static CHANGE_GEAR_HOOK: fn(
        trans: *mut c_void,
        requested_gear: i32,
        instant: u8,
        force: u8
    ) -> u8;
}

static INSTALLED: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static BLOCKED: AtomicU32 = AtomicU32::new(0);

/// Attach the `Transmission::ChangeGear` detour. Call once from `on_load` on known game builds.
pub fn install(env: &SdkEnv) {
    let address = addr_hashes::resolve(TRANSMISSION_CHANGE_GEAR);
    // SAFETY: `Transmission::ChangeGear` on 2.50 (`0x81DB9C`) and 2.51 (`0x26B8970`),
    // `bool (Transmission*, int, bool, bool)`.
    let target: unsafe extern "C" fn(*mut c_void, i32, u8, u8) -> u8 =
        unsafe { std::mem::transmute(address) };
    if unsafe { env.attach_hook(CHANGE_GEAR_HOOK, target, detour) } {
        INSTALLED.store(true, Ordering::Release);
        info!(env, "hooked Transmission::ChangeGear at {address:#x}");
    } else {
        error!(env, "could not hook Transmission::ChangeGear");
    }
}

/// Whether the `Transmission::ChangeGear` hook is installed.
pub fn installed() -> bool {
    INSTALLED.load(Ordering::Acquire)
}

/// Enable or disable blocking automatic shifts on the player's driven vehicle.
pub fn set_active(on: bool) {
    ACTIVE.store(on, Ordering::Release);
}

/// Stop blocking; every vehicle's automatic gear changes pass through.
pub fn deactivate() {
    ACTIVE.store(false, Ordering::Release);
}

/// One short status segment for the debug overlay.
pub fn status() -> String {
    format!(
        "gear hook {}  blocked {}",
        if installed() { "on" } else { "OFF" },
        BLOCKED.load(Ordering::Relaxed),
    )
}

/// Whether this `Transmission::ChangeGear` call belongs to the player's driven vehicle while
/// manual suppression is active.
fn should_block(active: bool, player_trans: usize, trans: usize) -> bool {
    active && player_trans != 0 && trans == player_trans
}

unsafe extern "C" fn detour(
    trans: *mut c_void,
    requested_gear: i32,
    instant: u8,
    force: u8,
    original: unsafe extern "C" fn(*mut c_void, i32, u8, u8) -> u8,
) -> u8 {
    if should_block(
        ACTIVE.load(Ordering::Acquire),
        PLAYER_TRANSMISSION.load(Ordering::Acquire),
        trans as usize,
    ) {
        BLOCKED.fetch_add(1, Ordering::Relaxed);
        return 0;
    }
    unsafe { original(trans, requested_gear, instant, force) }
}

#[cfg(test)]
mod tests {
    use super::should_block;

    #[test]
    fn blocks_only_player_transmission_when_active() {
        let player = 0x1234_5678;
        let npc = 0x8765_4321;

        assert!(should_block(true, player, player));
        assert!(!should_block(false, player, player));
        assert!(!should_block(true, player, npc));
        assert!(!should_block(true, 0, player));
        assert!(!should_block(true, 0, 0));
    }
}
