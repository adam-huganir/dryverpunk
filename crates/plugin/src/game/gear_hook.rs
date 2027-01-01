//! Per-vehicle automatic-gearbox filter for the manual gearbox and the PRND selector.
//!
//! Detours `Transmission::ChangeGear` (`bool (Transmission*, int requestedGear, bool instant,
//! bool force)`), the sole reader of the global `Vehicle/BlockChangeGear` game option, and
//! steps in only when the call targets the player's currently driven vehicle with a gear the
//! active [`Filter`] disallows (`-1` neutral, `0` reverse, `1..` forward): the manual gearbox
//! refuses it, and the PRND selector asks for neutral instead.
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

const NEUTRAL: i32 = -1;

type ChangeGear = unsafe extern "C" fn(*mut c_void, i32, u8, u8) -> u8;

/// Which automatic gear changes to block on the player's driven vehicle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Filter {
    /// Pass every automatic shift through.
    #[default]
    Off = 0,
    /// Block every automatic shift (manual gearbox).
    BlockAll = 1,
    /// Allow neutral (`-1`) and forward gears (`1..`); reverse (`0`) becomes neutral.
    AllowForward = 2,
    /// Allow neutral (`-1`) and reverse (`0`); forward gears (`1..`) become neutral.
    AllowReverse = 3,
    /// Allow only neutral (`-1`); reverse and forward gears (`0..`) become neutral.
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

    /// The gear to ask the game for instead of `requested_gear`; `None` refuses the shift.
    ///
    /// A disallowed gear becomes neutral, as the game's own changes between 1st and reverse do:
    /// refused, the engaged gear would stay in and push against the brake.
    fn apply(self, requested_gear: i32) -> Option<i32> {
        let allowed = match self {
            Self::Off => true,
            Self::BlockAll => return None,
            Self::AllowForward => requested_gear != 0,
            Self::AllowReverse => requested_gear <= 0,
            Self::AllowNeutralOnly => requested_gear == NEUTRAL,
        };
        Some(if allowed { requested_gear } else { NEUTRAL })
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
    let target: ChangeGear = unsafe { std::mem::transmute(address) };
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

/// Take the player's car out of gear at once. The game asks for no shift while a car coasts in a
/// high gear, so the filter alone would leave it in. Does nothing mid-shift: call it again while
/// a gear is engaged. Game thread only.
pub fn shift_to_neutral() {
    let trans = PLAYER_TRANSMISSION.load(Ordering::Acquire);
    if trans == 0 || !installed() {
        return;
    }
    let address = addr_hashes::resolve(TRANSMISSION_CHANGE_GEAR);
    // SAFETY: the function `install` hooked, with the transmission of the car driven this tick.
    // An instant change writes the engaged gear before the target and clears the shift timer, so
    // the target is never neutral with a gear engaged.
    unsafe {
        let change_gear: ChangeGear = std::mem::transmute(address);
        change_gear(trans as *mut c_void, NEUTRAL, 1, 1);
    }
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

/// The gear to ask the game for; `None` refuses the shift. Only the player's driven vehicle is
/// filtered.
fn filtered_gear(
    filter: Filter,
    player_trans: usize,
    trans: usize,
    requested_gear: i32,
) -> Option<i32> {
    if player_trans != 0 && trans == player_trans {
        filter.apply(requested_gear)
    } else {
        Some(requested_gear)
    }
}

unsafe extern "C" fn detour(
    trans: *mut c_void,
    requested_gear: i32,
    instant: u8,
    force: u8,
    original: ChangeGear,
) -> u8 {
    let filter = Filter::from_u8(FILTER.load(Ordering::Acquire));
    let gear = filtered_gear(
        filter,
        PLAYER_TRANSMISSION.load(Ordering::Acquire),
        trans as usize,
        requested_gear,
    );
    if gear != Some(requested_gear) {
        BLOCKED.fetch_add(1, Ordering::Relaxed);
    }
    match gear {
        Some(gear) => unsafe { original(trans, gear, instant, force) },
        None => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::{Filter, filtered_gear};

    const PLAYER: usize = 0x1234_5678;
    const NPC: usize = 0x8765_4321;
    const GEARS: [i32; 5] = [-1, 0, 1, 2, 6];

    #[test]
    fn only_the_players_car_is_filtered() {
        for gear in GEARS {
            assert_eq!(filtered_gear(Filter::Off, PLAYER, PLAYER, gear), Some(gear));
            assert_eq!(filtered_gear(Filter::BlockAll, PLAYER, PLAYER, gear), None);
            for (player, trans) in [(PLAYER, NPC), (0, PLAYER), (0, 0)] {
                assert_eq!(
                    filtered_gear(Filter::BlockAll, player, trans, gear),
                    Some(gear)
                );
            }
        }
    }

    #[test]
    fn a_gear_the_selector_disallows_becomes_neutral() {
        for (filter, expected) in [
            (Filter::AllowForward, [-1, -1, 1, 2, 6]),
            (Filter::AllowReverse, [-1, 0, -1, -1, -1]),
            (Filter::AllowNeutralOnly, [-1; 5]),
        ] {
            let filtered = GEARS.map(|gear| filtered_gear(filter, PLAYER, PLAYER, gear));
            assert_eq!(filtered, expected.map(Some), "{filter:?}");
        }
    }
}
