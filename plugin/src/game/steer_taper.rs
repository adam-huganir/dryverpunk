//! Linear steering: cancel the speed taper on the player car's steering lock (game 2.5 and 2.51).
//!
//! With `useAlternativeTurnUpdate = false` (cet/dryverpunk/startup_tweaks.lua), the engine's turn
//! update (`sub_14061F538` on 2.5) computes:
//!   road_angle = sign(n) * maxWheelTurnDeg * c0(speed) * c1(|n|)
//! ignoring `turnUpdateMid/MaxSpeedTurnMul` and instead reading the car's baked `.curveset` speed
//! curve `c0` (curve index 0) evaluated at `[vehicle_state + 0xCC]`, which cuts steering lock
//! as speed rises.
//!
//! Here we verify the instruction sites of a known game build once ([`BUILDS`]), read `c0` via
//! the engine's own curve evaluator,
//! and scale the player car's live `WheeledPhysics.maxWheelTurnDeg` (`+0xC50`) by `1 / c0` so
//! steering stays 100% linear across all speeds. Always restored on dismount, car change, disable,
//! or plugin unload; NPC vehicles are untouched.

use std::sync::{Mutex, OnceLock};

use crate::log::{info, warn};
use red4ext_rs::PluginOps;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;

use super::mem::{f32_at, ptr_at, read, u8_at, u32_at, u64_at, write};
use super::wheel_phys::{MAX_WHEEL_TURN, located};
use crate::Dryverpunk;

const VEH_CURVES: usize = 0x2E0;
const VEH_STATE: usize = 0x5F0;
const STATE_SPEED_CURVE_X: usize = 0xCC;
const PHYS_OWNER_A: usize = 0x60;
const PHYS_OWNER_B: usize = 0x108;
const PHYS_ALT_TURN: usize = 0xC5C;
const CURVE_SET_ENTRIES: usize = 0x40;
const CURVE_SET_COUNT: usize = 0x4C;
const CURVE_ENTRY_STRIDE: usize = 0x40;
/// One game build's code: where the engine's curve functions are, and instruction bytes that
/// show the turn update still reads the fields above (docs/internals/memory-layout.md#steering-speed-taper-code).
struct Build {
    name: &'static str,
    /// Instruction byte witnesses, `(RVA, bytes)`: all must match before anything is called.
    sites: &'static [(usize, &'static [u8])],
    /// The curve value function, `(entry, x) -> value`.
    curve_value: usize,
    /// An instruction that addresses the curve key table RIP-relative: the RVAs of its 32-bit
    /// displacement and of the instruction after it.
    keys_rel: (usize, usize),
}

const CURVE_EVAL_2_5: usize = 0x61FB14;
const CURVE_KEYS_2_51: usize = 0x26C6534;

/// 2.5 (offsets & RVAs from CyberpunkVR Port's `VehicleSteerCurve.cpp`, MIT;
/// docs/references/credits.md) and 2.51, where the curve wrapper is inlined into the turn
/// update and the key table is addressed there (read from the exe, 2026-12-14; not driven).
const BUILDS: [Build; 2] = [
    Build {
        name: "2.5",
        sites: &[
            (0x61F5A1, &[0x48, 0x8B, 0x93, 0x08, 0x01, 0x00, 0x00]),
            (0x61F5AF, &[0x48, 0x8B, 0xBA, 0xF0, 0x05, 0x00, 0x00]),
            (
                0x61F5F6,
                &[0xF3, 0x44, 0x0F, 0x10, 0x9F, 0xCC, 0x00, 0x00, 0x00],
            ),
            (0x61F709, &[0x48, 0x8B, 0x43, 0x60]),
            (0x61F71E, &[0x80, 0xBB, 0x5C, 0x0C, 0x00, 0x00, 0x00]),
            (0x61F965, &[0xF3, 0x0F, 0x10, 0xA3, 0x50, 0x0C, 0x00, 0x00]),
            (
                CURVE_EVAL_2_5,
                &[0x48, 0x83, 0xEC, 0x28, 0x41, 0x8B, 0xD0, 0x48, 0x8D, 0x05],
            ),
            (
                0x62008C,
                &[
                    0x40, 0x55, 0x48, 0x8B, 0xEC, 0x48, 0x83, 0xEC, 0x50, 0x0F, 0xB6, 0x51, 0x38,
                ],
            ),
            (0x6E3964, &[0x48, 0x8B, 0x91, 0xE0, 0x02, 0x00, 0x00]),
        ],
        curve_value: 0x62008C,
        keys_rel: (CURVE_EVAL_2_5 + 10, CURVE_EVAL_2_5 + 14),
    },
    Build {
        name: "2.51",
        sites: &[
            (0x26C64F4, &[0x48, 0x8B, 0x8F, 0x08, 0x01, 0x00, 0x00]),
            (0x26C641C, &[0x48, 0x8B, 0xB0, 0xF0, 0x05, 0x00, 0x00]),
            (
                0x26C6495,
                &[0xF3, 0x44, 0x0F, 0x10, 0x96, 0xCC, 0x00, 0x00, 0x00],
            ),
            (0x26C6491, &[0x48, 0x8B, 0x4F, 0x60]),
            (0x26C6676, &[0x80, 0xBF, 0x5C, 0x0C, 0x00, 0x00, 0x00]),
            (0x26C6A6A, &[0xF3, 0x0F, 0x10, 0x97, 0x50, 0x0C, 0x00, 0x00]),
            (CURVE_KEYS_2_51, &[0x48, 0x8B, 0x0D]),
            (
                0xE17710,
                &[
                    0x40, 0x57, 0x48, 0x83, 0xEC, 0x50, 0x0F, 0xB6, 0x51, 0x38, 0x85, 0xD2,
                ],
            ),
            (0x262304F, &[0x48, 0x8B, 0x99, 0xE0, 0x02, 0x00, 0x00]),
        ],
        curve_value: 0xE17710,
        keys_rel: (CURVE_KEYS_2_51 + 3, CURVE_KEYS_2_51 + 7),
    },
];

type CurveValueFn = unsafe extern "system" fn(usize, f32) -> f32;

struct CurveApi {
    curve_value: CurveValueFn,
    key_c0: u64,
}

static CURVE_API: OnceLock<Option<CurveApi>> = OnceLock::new();

fn curve_api() -> Option<&'static CurveApi> {
    CURVE_API
        .get_or_init(|| {
            let exe = unsafe { GetModuleHandleW(None) }.ok()?.0 as usize;
            if exe == 0 {
                return None;
            }
            let matches = |build: &&Build| {
                build.sites.iter().all(|&(rva, want)| {
                    let mut have = vec![0u8; want.len()];
                    read(exe + rva, &mut have) && have == want
                })
            };
            let Some(build) = BUILDS.iter().find(matches) else {
                warn!(
                    Dryverpunk::env(),
                    "steering speed-taper check failed: the game's code matches neither 2.5 nor 2.51; leaving car speed curve untouched"
                );
                return None;
            };
            let (rel_at, next) = build.keys_rel;
            let mut rel_bytes = [0u8; 4];
            if !read(exe + rel_at, &mut rel_bytes) {
                return None;
            }
            let rel = i32::from_le_bytes(rel_bytes);
            let curve_keys = (exe + next).wrapping_add_signed(rel as isize);
            let key_c0 = u64_at(curve_keys).filter(|&k| k != 0)?;
            info!(
                Dryverpunk::env(),
                "steering speed-taper: game code matches {}", build.name
            );
            // SAFETY: the instruction prologue at `curve_value` was just verified byte-for-byte.
            let curve_value =
                unsafe { std::mem::transmute::<usize, CurveValueFn>(exe + build.curve_value) };
            Some(CurveApi {
                curve_value,
                key_c0,
            })
        })
        .as_ref()
}

/// Evaluates the car's `c0` speed-taper curve at its live speed input (`[state + 0xCC]`).
/// Returns `(c0, x)` when found, or `(1.0, x)` if the car has no speed curve.
fn eval_speed_taper(api: &CurveApi, vehicle: usize) -> (f32, f32) {
    let x = ptr_at(vehicle + VEH_STATE)
        .map(|s| f32_at(s + STATE_SPEED_CURVE_X))
        .filter(|v| v.is_finite())
        .unwrap_or(0.0);
    let Some(holder) = ptr_at(vehicle + VEH_CURVES) else {
        return (1.0, x);
    };
    let Some(set) = ptr_at(holder + 8) else {
        return (1.0, x);
    };
    let Some(entries) = ptr_at(set + CURVE_SET_ENTRIES) else {
        return (1.0, x);
    };
    let Some(count) = u32_at(set + CURVE_SET_COUNT).filter(|&c| c <= 64) else {
        return (1.0, x);
    };
    for i in 0..count as usize {
        let entry = entries + CURVE_ENTRY_STRIDE * i;
        if u64_at(entry) == Some(api.key_c0) {
            // SAFETY: live curve entry belonging to the mounted player vehicle, verified by key.
            let v = unsafe { (api.curve_value)(entry, x) };
            if v.is_finite() && v > 0.0 {
                return (v.clamp(0.05, 1.0), x);
            }
            break;
        }
    }
    (1.0, x)
}

/// Compensated `maxWheelTurnDeg` that cancels a speed taper `c0` in `(0, 1]`.
fn compensate_max_wheel_turn(own_max: f32, c0: f32) -> f32 {
    if !c0.is_finite() || c0 >= 0.9999 {
        own_max
    } else {
        (own_max / c0.max(0.15)).clamp(own_max, own_max * 6.0)
    }
}

#[derive(Default)]
struct TaperPatch {
    vehicle: usize,
    phys: usize,
    own_max: f32,
    written: f32,
    applied: bool,
    logged_active: bool,
}

static TAPER_PATCH: Mutex<TaperPatch> = Mutex::new(TaperPatch {
    vehicle: 0,
    phys: 0,
    own_max: 0.0,
    written: 0.0,
    applied: false,
    logged_active: false,
});

fn taper_owned(p: &TaperPatch) -> bool {
    p.phys != 0
        && p.vehicle != 0
        && ptr_at(p.phys + PHYS_OWNER_A) == Some(p.vehicle)
        && ptr_at(p.phys + PHYS_OWNER_B) == Some(p.vehicle)
}

fn restore_taper_inner(p: &mut TaperPatch) {
    if !p.applied {
        return;
    }
    p.applied = false;
    if taper_owned(p)
        && f32_at(p.phys + MAX_WHEEL_TURN).to_bits() == p.written.to_bits()
        && p.written.to_bits() != p.own_max.to_bits()
    {
        let _ = write(p.phys + MAX_WHEEL_TURN, &p.own_max.to_le_bytes());
    }
}

/// The car's own `maxWheelTurnDeg` while the speed-taper patch holds `phys`'s.
pub(super) fn taper_own_max(phys: usize) -> Option<f32> {
    let p = TAPER_PATCH.lock().unwrap_or_else(|e| e.into_inner());
    (p.applied && p.phys == phys).then_some(p.own_max)
}

/// Cancel the linear turn branch's `c0(speed)` steering-lock taper on the mounted player car
/// while `active` is true (`tick` decides: enabled, `steer.linear_lock` on, a car, no autodrive,
/// VR Port's road curve not live); only on cars with `useAlternativeTurnUpdate == false`. Call after [`wheel_phys::update`](super::wheel_phys::update),
/// which locates the physics for this tick.
pub fn update(vehicle: usize, active: bool) {
    let mut p = TAPER_PATCH.lock().unwrap_or_else(|e| e.into_inner());
    let target_vehicle = if active && vehicle != 0 { vehicle } else { 0 };
    if p.vehicle != target_vehicle {
        restore_taper_inner(&mut p);
        *p = TaperPatch {
            vehicle: target_vehicle,
            ..TaperPatch::default()
        };
    }
    if target_vehicle == 0 {
        return;
    }
    let Some(api) = curve_api() else {
        return;
    };
    let (phys_offset, _) = located(target_vehicle);
    let Some(phys) = ptr_at(target_vehicle + phys_offset) else {
        return;
    };
    if p.applied && p.phys != phys {
        restore_taper_inner(&mut p);
        p.phys = 0;
    }
    p.phys = phys;
    // Only touch cars owned by this vehicle and running the linear branch (`alt == 0`).
    if !taper_owned(&p) || u8_at(phys + PHYS_ALT_TURN) != Some(0) {
        restore_taper_inner(&mut p);
        p.phys = 0;
        return;
    }
    let current = f32_at(phys + MAX_WHEEL_TURN);
    if !p.applied {
        if !current.is_finite() || !(5.0..=120.0).contains(&current) {
            return;
        }
        p.own_max = current;
        p.written = current;
        p.applied = true;
    } else if current.to_bits() != p.written.to_bits() {
        // The game (or another mod) replaced maxWheelTurnDeg; re-latch its value as own_max.
        if !current.is_finite() || !(5.0..=120.0).contains(&current) {
            p.applied = false;
            return;
        }
        p.own_max = current;
        p.written = current;
    }

    let (c0, speed_x) = eval_speed_taper(api, target_vehicle);
    let target = compensate_max_wheel_turn(p.own_max, c0);
    if target.to_bits() != p.written.to_bits()
        && write(phys + MAX_WHEEL_TURN, &target.to_le_bytes())
    {
        p.written = target;
        if !p.logged_active && c0 < 0.99 {
            p.logged_active = true;
            info!(
                Dryverpunk::env(),
                "linear steering speed-taper compensation active: own maxWheelTurnDeg {:.1}, c0({speed_x:.2})={c0:.3} -> {target:.1} deg",
                p.own_max
            );
        }
    }
}

/// Restore the mounted player car's original `maxWheelTurnDeg` immediately (on exit / unload).
pub fn restore() {
    let mut p = TAPER_PATCH.lock().unwrap_or_else(|e| e.into_inner());
    restore_taper_inner(&mut p);
    *p = TaperPatch::default();
}

#[cfg(test)]
mod tests {
    use super::{BUILDS, compensate_max_wheel_turn};

    /// Each build's called function and key-table instruction are among its byte witnesses,
    /// so neither is used unverified.
    #[test]
    fn every_build_witnesses_what_it_calls_and_reads() {
        for build in &BUILDS {
            let witnessed = |rva: usize| {
                build
                    .sites
                    .iter()
                    .any(|&(at, bytes)| at <= rva && rva <= at + bytes.len())
            };
            assert!(witnessed(build.curve_value), "{}", build.name);
            let (rel_at, next) = build.keys_rel;
            assert_eq!(next, rel_at + 4, "{}", build.name);
            assert!(witnessed(rel_at), "{}", build.name);
        }
    }

    #[test]
    fn speed_taper_compensation_inverts_and_clamps() {
        assert_eq!(compensate_max_wheel_turn(52.0, 1.0), 52.0);
        assert_eq!(compensate_max_wheel_turn(52.0, f32::NAN), 52.0);
        assert!((compensate_max_wheel_turn(52.0, 0.78) - 52.0 / 0.78).abs() < 1e-4);
        assert_eq!(compensate_max_wheel_turn(52.0, 0.05), 52.0 * 6.0);
    }
}
