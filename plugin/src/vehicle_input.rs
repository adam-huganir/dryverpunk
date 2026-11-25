//! Input injection, Option B (docs/tasks/04-xinput-steering-linearity.md): write the
//! wheel and pedals straight into the player vehicle's per-tick driving inputs.
//!
//! The game writes `vehicle::BaseObject`'s driving inputs from its input actions, then
//! calls `vehicle::BaseObject::UpdateVehicleCameraInput`, then the vehicle consumes them.
//! We detour that function and, after the original runs, overwrite the inputs for the
//! player's own vehicle. No XInput stick, so no stick deadzone or input-action mapping.
//!
//! Hook hash and offsets: Immersive Driving (ArthurHub, GPL-3.0; facts only, no code
//! copied), for game 2.5 / exe 3.0.88.46235. See docs/references/credits.md.
//!
//! Exploratory, pinned to game 2.5 (known risks in task 4):
//! - only the vehicle the player is driving is touched (pointer set each tick from the
//!   game thread via `GetPlayerObject` → `GetMountedVehicle` → `IsPlayerDriver`);
//! - a tick whose game values at the offsets don't look like inputs is skipped and
//!   counted as `invalid`;
//! - the detour reads only atomics.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use red4ext_rs::log::{error, info};
use red4ext_rs::types::{GameInstance, IScriptable, Ref, WeakRef};
use red4ext_rs::{ScriptClass, SdkEnv, addr_hashes, call, class_kind, hooks};

/// RED4ext address hash of `vehicle::BaseObject::UpdateVehicleCameraInput`.
const UPDATE_VEHICLE_CAMERA_INPUT: u32 = 501_486_464;

/// Driving input fields of `vehicle::BaseObject` (f32 each).
const ACCELERATE: usize = 0x264; // 0..1
const DECELERATE: usize = 0x268; // 0..1
const FORWARD_AXIS: usize = 0x270; // accelerate - decelerate (plus anything else the game mixes in)
const TURN_X: usize = 0x278; // -1..1, right positive

/// Wheel within this of center leaves the game's own steering (keyboard) untouched.
const CENTER_EPSILON: f32 = 0.002;

hooks! {
    static UPDATE_HOOK: fn(vehicle: *mut c_void) -> ();
}

/// Opaque RTTI class markers, used only to pass and compare handles (fields are never read).
pub struct GameObject;
unsafe impl ScriptClass for GameObject {
    type Kind = class_kind::Scripted;
    const NAME: &'static str = "gameObject";
}

pub struct VehicleObject;
unsafe impl ScriptClass for VehicleObject {
    type Kind = class_kind::Scripted;
    const NAME: &'static str = "vehicleBaseObject";
}

static INSTALLED: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static PLAYER_VEHICLE: AtomicUsize = AtomicUsize::new(0);
static STEER: AtomicU32 = AtomicU32::new(0);
static THROTTLE: AtomicU32 = AtomicU32::new(0);
static BRAKE: AtomicU32 = AtomicU32::new(0);

static CALLS: AtomicU32 = AtomicU32::new(0);
static PLAYER_CALLS: AtomicU32 = AtomicU32::new(0);
static WRITES: AtomicU32 = AtomicU32::new(0);
static INVALID: AtomicU32 = AtomicU32::new(0);
static GAME_TURN: AtomicU32 = AtomicU32::new(0);
static GAME_ACCEL: AtomicU32 = AtomicU32::new(0);
static GAME_DECEL: AtomicU32 = AtomicU32::new(0);

fn load(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}

fn store(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Ordering::Relaxed);
}

/// Attach the `UpdateVehicleCameraInput` detour. Call once from `on_load`.
pub fn install(env: &SdkEnv) {
    // RED4ext terminates the game (error box) if the hash is missing from its address
    // library, so this only works on builds that have it (game 2.5 here).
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

/// The vehicle the player is driving, as the object pointer the detour receives. Call
/// from the game thread.
fn player_vehicle() -> Option<usize> {
    let player: Ref<GameObject> = call!("GetPlayerObject;GameInstance" (GameInstance::new()) -> Ref<GameObject>).ok()?;
    if player.is_null() {
        return None;
    }
    let vehicle: WeakRef<VehicleObject> = call!("GetMountedVehicle;GameObject" (player) -> WeakRef<VehicleObject>).ok()?;
    let vehicle = vehicle.upgrade()?;
    if !call!(vehicle, "IsPlayerDriver" () -> bool).ok()? {
        return None;
    }
    let instance: &IScriptable = unsafe { vehicle.instance() }?;
    Some(instance as *const IScriptable as usize)
}

/// Refresh which vehicle the player drives. Call every tick from the game thread.
pub fn track_player_vehicle() {
    PLAYER_VEHICLE.store(player_vehicle().unwrap_or(0), Ordering::Release);
}

/// Publish the wheel (-1..1, already scaled to the steering range) and pedals (0..1),
/// and turn direct injection on.
pub fn publish(steer: f32, throttle: f32, brake: f32) {
    store(&STEER, steer.clamp(-1.0, 1.0));
    store(&THROTTLE, throttle.clamp(0.0, 1.0));
    store(&BRAKE, brake.clamp(0.0, 1.0));
    ACTIVE.store(true, Ordering::Release);
}

/// Stop writing; the game's own inputs pass through.
pub fn deactivate() {
    ACTIVE.store(false, Ordering::Release);
}

/// One status line for the overlay: hook state, counters, what we inject, and the
/// game's own values before our write.
pub fn status() -> String {
    format!(
        "direct: hook={} active={} player car={} calls={} player calls={} writes={} invalid={}\n  inject steer={:+.3} thr={:.2} brk={:.2} | game turn={:+.2} acc={:.2} dec={:.2}",
        if INSTALLED.load(Ordering::Relaxed) { "on" } else { "OFF" },
        ACTIVE.load(Ordering::Relaxed),
        PLAYER_VEHICLE.load(Ordering::Relaxed) != 0,
        CALLS.load(Ordering::Relaxed),
        PLAYER_CALLS.load(Ordering::Relaxed),
        WRITES.load(Ordering::Relaxed),
        INVALID.load(Ordering::Relaxed),
        load(&STEER),
        load(&THROTTLE),
        load(&BRAKE),
        load(&GAME_TURN),
        load(&GAME_ACCEL),
        load(&GAME_DECEL),
    )
}

/// A plausible input value: in range, and exactly zero or a normal float (small ints and
/// flags read as f32 are denormals, so they fail).
fn in_range(v: f32, lo: f32, hi: f32) -> bool {
    (v == 0.0 || v.is_normal()) && v >= lo - 0.01 && v <= hi + 0.01
}

unsafe extern "C" fn detour(vehicle: *mut c_void, original: unsafe extern "C" fn(*mut c_void)) {
    unsafe { original(vehicle) };
    CALLS.fetch_add(1, Ordering::Relaxed);
    if vehicle.is_null() || vehicle as usize != PLAYER_VEHICLE.load(Ordering::Acquire) {
        return;
    }
    PLAYER_CALLS.fetch_add(1, Ordering::Relaxed);

    let base = vehicle.cast::<u8>();
    let field = |offset: usize| unsafe { base.add(offset).cast::<f32>() };
    let read = |offset: usize| unsafe { field(offset).read_unaligned() };
    let (accel, decel, forward, turn) = (read(ACCELERATE), read(DECELERATE), read(FORWARD_AXIS), read(TURN_X));
    store(&GAME_TURN, turn);
    store(&GAME_ACCEL, accel);
    store(&GAME_DECEL, decel);

    // The game's own values must look like inputs, or the offsets are wrong for this build.
    if !(in_range(accel, 0.0, 1.0) && in_range(decel, 0.0, 1.0) && in_range(turn, -1.0, 1.0) && in_range(forward, -1.0, 1.0)) {
        INVALID.fetch_add(1, Ordering::Relaxed);
        return;
    }
    if !ACTIVE.load(Ordering::Acquire) {
        return;
    }

    let wheel = load(&STEER);
    let turn_out = if wheel.abs() > CENTER_EPSILON { wheel } else { turn };
    let accel_out = accel.max(load(&THROTTLE));
    let decel_out = decel.max(load(&BRAKE));
    // Keep the combined axis consistent with the pedals, preserving whatever else the game
    // mixed in; clamped so our own write can't fail the range check next tick.
    let forward_out = (forward + (accel_out - accel) - (decel_out - decel)).clamp(-1.0, 1.0);

    unsafe {
        field(ACCELERATE).write_unaligned(accel_out);
        field(DECELERATE).write_unaligned(decel_out);
        field(FORWARD_AXIS).write_unaligned(forward_out);
        field(TURN_X).write_unaligned(turn_out);
    }
    WRITES.fetch_add(1, Ordering::Relaxed);
}
