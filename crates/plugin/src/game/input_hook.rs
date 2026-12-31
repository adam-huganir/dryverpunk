//! Input injection: write the wheel and pedals straight into the player vehicle's per-tick
//! driving inputs.
//!
//! The game writes `vehicle::BaseObject`'s driving inputs from its input actions, then
//! calls `vehicle::BaseObject::UpdateVehicleCameraInput`, then the vehicle consumes them.
//! We detour that function and, after the original runs, overwrite the inputs for the
//! player's own vehicle. No stick deadzone or input-action mapping applies.
//!
//! Hook hash and offsets: Immersive Driving (ArthurHub, GPL-3.0; facts only, no code
//! copied), for game 2.50 / exe 3.0.88.46235. See docs/references/credits.md.
//!
//! Pinned to game 2.50 (risks in docs/design/risks.md):
//! - only the vehicle the player is driving is touched (pointer set each tick from the
//!   game thread via `GetPlayerObject` → `GetMountedVehicle` → `IsPlayerDriver`);
//! - a tick whose game values at the offsets don't look like inputs is skipped and
//!   counted as `invalid`;
//! - the detour reads only atomics, and publishes the game's own values (before the
//!   overwrite) through atomics for `.drvp` dumps.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::log::{error, info};
use atomic_float::AtomicF32;
use dryverpunk_logic::steering::CENTER_EPSILON;
use red4ext_rs::{SdkEnv, addr_hashes, hooks};

use super::offsets::{ACCELERATE, DECELERATE, FORWARD_AXIS, TURN_X, UPDATE_VEHICLE_CAMERA_INPUT};
use super::player_vehicle::{PLAYER_VEHICLE, bike};

hooks! {
    static UPDATE_HOOK: fn(vehicle: *mut c_void) -> ();
}

static INSTALLED: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// When true (VR hand-steering suppression active without a drawn weapon), write `STEER`
/// even inside `CENTER_EPSILON` so VR hand-grab input cannot steer around center.
static HOLD_CENTER: AtomicBool = AtomicBool::new(false);
static STEER: AtomicF32 = AtomicF32::new(0.0);
static THROTTLE: AtomicF32 = AtomicF32::new(0.0);
static BRAKE: AtomicF32 = AtomicF32::new(0.0);

/// The game's own driving inputs for the player's vehicle, read before the wheel's are written
/// (the game fills them from its input actions every frame), for `.drvp` dumps.
static GAME_ACCEL: AtomicF32 = AtomicF32::new(0.0);
static GAME_DECEL: AtomicF32 = AtomicF32::new(0.0);
static GAME_TURN: AtomicF32 = AtomicF32::new(0.0);
/// Set by the detour when the values above are fresh; cleared by [`take_game_input`].
static GAME_INPUT_FRESH: AtomicBool = AtomicBool::new(false);

static PLAYER_CALLS: AtomicU32 = AtomicU32::new(0);
static WRITES: AtomicU32 = AtomicU32::new(0);
static INVALID: AtomicU32 = AtomicU32::new(0);

/// Attach the `UpdateVehicleCameraInput` detour. Call once from `on_load`.
pub fn install(env: &SdkEnv) {
    // RED4ext terminates the game (error box) if the hash is missing from its address
    // library, so this only works on builds that have it (game 2.50 here).
    let address = addr_hashes::resolve(UPDATE_VEHICLE_CAMERA_INPUT);
    // SAFETY: the address is vehicle::BaseObject::UpdateVehicleCameraInput, `void (vehicle::BaseObject*)`.
    let target: unsafe extern "C" fn(*mut c_void) = unsafe { std::mem::transmute(address) };
    if unsafe { env.attach_hook(UPDATE_HOOK, target, detour) } {
        INSTALLED.store(true, Ordering::Relaxed);
        info!(env, "hooked UpdateVehicleCameraInput at {address:#x}");
    } else {
        error!(env, "could not hook UpdateVehicleCameraInput");
    }
}

/// Publish the wheel (-1..1, already scaled to the steering range) and pedals (0..1),
/// and turn direct injection on. When `hold_center` is true, `steer` is written even inside
/// [`CENTER_EPSILON`] so VR hand-grab steering does not leak through while centered.
pub fn publish(steer: f32, throttle: f32, brake: f32, hold_center: bool) {
    STEER.store(steer.clamp(-1.0, 1.0), Ordering::Relaxed);
    THROTTLE.store(throttle.clamp(0.0, 1.0), Ordering::Relaxed);
    BRAKE.store(brake.clamp(0.0, 1.0), Ordering::Relaxed);
    HOLD_CENTER.store(hold_center, Ordering::Relaxed);
    ACTIVE.store(true, Ordering::Release);
}

/// How many times the game has updated the player car's driving inputs. The FFB watchdog
/// (`dryverpunk_core::ffb`) closes the gate when this stops changing.
pub fn player_updates() -> u32 {
    PLAYER_CALLS.load(Ordering::Relaxed)
}

/// Stop writing; the game's own inputs pass through.
pub fn deactivate() {
    ACTIVE.store(false, Ordering::Release);
    HOLD_CENTER.store(false, Ordering::Relaxed);
}

/// One status line for the overlay: hook state and the counters that show it working.
pub fn status() -> String {
    format!(
        "hook {}  player car {}{}  writes {}  invalid {}",
        if INSTALLED.load(Ordering::Relaxed) {
            "on"
        } else {
            "OFF"
        },
        PLAYER_VEHICLE.load(Ordering::Relaxed) != 0,
        if bike() { " (bike)" } else { "" },
        WRITES.load(Ordering::Relaxed),
        INVALID.load(Ordering::Relaxed),
    )
}

/// A plausible input value: in range, and exactly zero or a normal float (small ints and
/// flags read as f32 are denormals, so they fail).
fn in_range(v: f32, lo: f32, hi: f32) -> bool {
    (v == 0.0 || v.is_normal()) && v >= lo - 0.01 && v <= hi + 0.01
}

/// Choose the `TurnX` output from the wheel and the game's own steering input.
fn resolve_turn(wheel: f32, game_turn: f32, hold_center: bool) -> f32 {
    if hold_center || wheel.abs() > CENTER_EPSILON {
        wheel
    } else {
        game_turn
    }
}

/// Combine the wheel's pedals with the game's own inputs. While the game is force-braking, leave
/// the game's zeroed pedal inputs untouched so throttle, creep or brake rebound cannot fight it.
fn resolve_pedals(
    accel: f32,
    decel: f32,
    forward: f32,
    throttle: f32,
    brake: f32,
    force_braking: bool,
) -> (f32, f32, f32) {
    if force_braking {
        return (accel, decel, forward);
    }
    let accel_out = accel.max(throttle);
    let decel_out = decel.max(brake);
    // Keep the combined axis consistent with the pedals, preserving whatever else the game
    // mixed in; clamped so our own write can't fail the range check next tick.
    let forward_out = (forward + (accel_out - accel) - (decel_out - decel)).clamp(-1.0, 1.0);
    (accel_out, decel_out, forward_out)
}

/// The game's own `(accelerate, decelerate, turn)` for the player's vehicle, as it wrote them
/// before the wheel's values went in: keyboard or pad input that reached the game. `None` when
/// the detour hasn't read valid values since the last call.
pub fn take_game_input() -> Option<(f32, f32, f32)> {
    GAME_INPUT_FRESH.swap(false, Ordering::Acquire).then(|| {
        (
            GAME_ACCEL.load(Ordering::Relaxed),
            GAME_DECEL.load(Ordering::Relaxed),
            GAME_TURN.load(Ordering::Relaxed),
        )
    })
}

/// A pad's or the keyboard's throttle, as the game last read it.
pub fn game_throttle() -> f32 {
    GAME_ACCEL.load(Ordering::Relaxed)
}

unsafe extern "C" fn detour(vehicle: *mut c_void, original: unsafe extern "C" fn(*mut c_void)) {
    unsafe { original(vehicle) };
    if vehicle.is_null() || vehicle as usize != PLAYER_VEHICLE.load(Ordering::Acquire) {
        return;
    }
    PLAYER_CALLS.fetch_add(1, Ordering::Relaxed);

    let base = vehicle.cast::<u8>();
    let field = |offset: usize| unsafe { base.add(offset).cast::<f32>() };
    let read = |offset: usize| unsafe { field(offset).read_unaligned() };
    let (accel, decel, forward, turn) = (
        read(ACCELERATE),
        read(DECELERATE),
        read(FORWARD_AXIS),
        read(TURN_X),
    );

    // The game's own values must look like inputs, or the offsets are wrong for this build.
    if !(in_range(accel, 0.0, 1.0)
        && in_range(decel, 0.0, 1.0)
        && in_range(turn, -1.0, 1.0)
        && in_range(forward, -1.0, 1.0))
    {
        INVALID.fetch_add(1, Ordering::Relaxed);
        return;
    }
    GAME_ACCEL.store(accel, Ordering::Relaxed);
    GAME_DECEL.store(decel, Ordering::Relaxed);
    GAME_TURN.store(turn, Ordering::Relaxed);
    GAME_INPUT_FRESH.store(true, Ordering::Release);
    if !ACTIVE.load(Ordering::Acquire) {
        return;
    }

    let wheel = STEER.load(Ordering::Relaxed);
    let turn_out = resolve_turn(wheel, turn, HOLD_CENTER.load(Ordering::Relaxed));
    let force_braking = super::pedal_controller::force_braking(vehicle as usize);
    let (accel_out, decel_out, forward_out) = resolve_pedals(
        accel,
        decel,
        forward,
        THROTTLE.load(Ordering::Relaxed),
        BRAKE.load(Ordering::Relaxed),
        force_braking,
    );

    unsafe {
        if !force_braking {
            field(ACCELERATE).write_unaligned(accel_out);
            field(DECELERATE).write_unaligned(decel_out);
            field(FORWARD_AXIS).write_unaligned(forward_out);
        }
        field(TURN_X).write_unaligned(turn_out);
    }
    WRITES.fetch_add(1, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_turn_passes_game_input_at_center_unless_held() {
        // Without hold_center, keyboard/pad steering passes through when wheel is centered.
        assert_eq!(resolve_turn(0.0, 0.4, false), 0.4);
        assert_eq!(resolve_turn(0.001, -0.3, false), -0.3);
        // Outside CENTER_EPSILON, the wheel wins.
        assert_eq!(resolve_turn(0.25, -0.3, false), 0.25);
        // With hold_center (VR), the wheel holds center even at 0.0.
        assert_eq!(resolve_turn(0.0, 0.4, true), 0.0);
        assert_eq!(resolve_turn(0.001, -0.3, true), 0.001);
        assert_eq!(resolve_turn(-0.5, 0.4, true), -0.5);
    }

    #[test]
    fn resolve_pedals_leaves_game_pedals_alone_while_force_braking() {
        assert_eq!(
            resolve_pedals(0.0, 0.0, 0.0, 0.75, 0.25, false),
            (0.75, 0.25, 0.5)
        );
        assert_eq!(
            resolve_pedals(0.0, 0.0, 0.0, 0.75, 0.25, true),
            (0.0, 0.0, 0.0)
        );
    }
}
