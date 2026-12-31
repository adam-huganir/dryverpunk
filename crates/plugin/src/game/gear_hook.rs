//! Per-vehicle automatic-gearbox filter for the manual gearbox and the PRND selector.
//!
//! Detours `Transmission::ChangeGear` (`bool (Transmission*, int requestedGear, bool instant,
//! bool force)`), the sole reader of the global `Vehicle/BlockChangeGear` game option, and
//! returns `0` (false) only when the call targets the player's currently driven vehicle with a
//! gear the active [`Filter`] disallows (`-1` neutral, `0` reverse, `1..` forward).
//!
//! NPC vehicles (races, traffic, chases) have different transmission pointers and pass straight
//! through to the original function; passenger scenes and on-foot play clear
//! `PLAYER_TRANSMISSION` to `0`, so they also pass through untouched.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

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

/// Which automatic gear changes to block on the player's driven vehicle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Filter {
    /// Pass every automatic shift through.
    #[default]
    Off = 0,
    /// Block every automatic shift (manual gearbox).
    BlockAll = 1,
    /// Allow neutral (`-1`) and forward gears (`1..`); block reverse (`0`).
    AllowForward = 2,
    /// Allow neutral (`-1`) and reverse (`0`); block forward gears (`1..`).
    AllowReverse = 3,
    /// Allow only neutral (`-1`); block reverse and forward gears (`0..`).
    AllowNeutralOnly = 4,
}

impl Filter {
    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::BlockAll,
            2 => Self::AllowForward,
            3 => Self::AllowReverse,
            4 => Self::AllowNeutralOnly,
            _ => Self::Off,
        }
    }

    fn blocks(self, requested_gear: i32) -> bool {
        match self {
            Self::Off => false,
            Self::BlockAll => true,
            Self::AllowForward => requested_gear == 0,
            Self::AllowReverse => requested_gear > 0,
            Self::AllowNeutralOnly => requested_gear >= 0,
        }
    }
}

static INSTALLED: AtomicBool = AtomicBool::new(false);
static FILTER: AtomicU8 = AtomicU8::new(Filter::Off as u8);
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

/// Set which automatic shifts to block on the player's driven vehicle.
pub fn set_filter(filter: Filter) {
    FILTER.store(filter as u8, Ordering::Release);
}

/// Stop blocking; every vehicle's automatic gear changes pass through.
pub fn deactivate() {
    set_filter(Filter::Off);
}

/// One short status segment for the debug overlay.
pub fn status() -> String {
    format!(
        "gear hook {}  blocked {}",
        if installed() { "on" } else { "OFF" },
        BLOCKED.load(Ordering::Relaxed),
    )
}

/// Whether this `Transmission::ChangeGear` call belongs to the player's driven vehicle and asks
/// for a gear the active filter disallows.
fn should_block(filter: Filter, player_trans: usize, trans: usize, requested_gear: i32) -> bool {
    player_trans != 0 && trans == player_trans && filter.blocks(requested_gear)
}

unsafe extern "C" fn detour(
    trans: *mut c_void,
    requested_gear: i32,
    instant: u8,
    force: u8,
    original: unsafe extern "C" fn(*mut c_void, i32, u8, u8) -> u8,
) -> u8 {
    let filter = Filter::from_u8(FILTER.load(Ordering::Acquire));
    if should_block(
        filter,
        PLAYER_TRANSMISSION.load(Ordering::Acquire),
        trans as usize,
        requested_gear,
    ) {
        BLOCKED.fetch_add(1, Ordering::Relaxed);
        return 0;
    }
    unsafe { original(trans, requested_gear, instant, force) }
}

#[cfg(test)]
mod tests {
    use super::{Filter, should_block};

    #[test]
    fn blocks_only_player_transmission_for_disallowed_gears() {
        let player = 0x1234_5678;
        let npc = 0x8765_4321;

        for gear in [-1, 0, 1, 2, 6] {
            assert!(!should_block(Filter::Off, player, player, gear));
            assert!(should_block(Filter::BlockAll, player, player, gear));
            assert!(!should_block(Filter::BlockAll, player, npc, gear));
            assert!(!should_block(Filter::BlockAll, 0, player, gear));
            assert!(!should_block(Filter::BlockAll, 0, 0, gear));
        }

        // Drive: allows neutral and forward, blocks reverse.
        assert!(!should_block(Filter::AllowForward, player, player, -1));
        assert!(should_block(Filter::AllowForward, player, player, 0));
        assert!(!should_block(Filter::AllowForward, player, player, 1));
        assert!(!should_block(Filter::AllowForward, player, player, 6));

        // Reverse: allows neutral and reverse, blocks forward.
        assert!(!should_block(Filter::AllowReverse, player, player, -1));
        assert!(!should_block(Filter::AllowReverse, player, player, 0));
        assert!(should_block(Filter::AllowReverse, player, player, 1));
        assert!(should_block(Filter::AllowReverse, player, player, 6));

        // Neutral / Park: allows only neutral, blocks reverse and forward.
        assert!(!should_block(Filter::AllowNeutralOnly, player, player, -1));
        assert!(should_block(Filter::AllowNeutralOnly, player, player, 0));
        assert!(should_block(Filter::AllowNeutralOnly, player, player, 1));
        assert!(should_block(Filter::AllowNeutralOnly, player, player, 6));
    }
}
