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
//!
//! The same game-thread lookup also reads the player car's state for the FFB and gearbox:
//! speed, velocity and heading, in the air, the game's wheel slip (`IsSkidding`), the time
//! system's paused state and time dilation, and photo mode; and exposes the car's address
//! (`player_vehicle_ptr`) for the memory scan and gearbox.

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use red4ext_rs::log::{error, info};
use red4ext_rs::types::{
    CName, GameEngine, GameInstance, IScriptable, Ref, ScriptableSystem, WeakRef,
};
use red4ext_rs::{NativeRepr, RttiSystem, SdkEnv, addr_hashes, call, hooks};
use red4ext_rs_bindings::{BikeObject, GameObject, VehicleObject};

/// The engine's `Vector4` (world space, z up), for script call results. Ours, not
/// red4ext-rs-bindings': `call!` needs `Default` on return types, which the generated one
/// doesn't derive (and can't be added to a foreign type).
#[derive(Clone, Copy, Default, Debug)]
#[repr(C, align(16))]
pub struct Vector4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

unsafe impl NativeRepr for Vector4 {
    const NAME: &'static str = "Vector4";
}

/// RED4ext address hash of `vehicle::BaseObject::UpdateVehicleCameraInput`.
const UPDATE_VEHICLE_CAMERA_INPUT: u32 = 501_486_464;

/// Driving input fields of `vehicle::BaseObject` (f32 each; docs/internals/memory-layout.md#vehicle).
const ACCELERATE: usize = 0x264; // 0..1
const DECELERATE: usize = 0x268; // 0..1
const FORWARD_AXIS: usize = 0x270; // accelerate - decelerate (plus anything else the game mixes in)
const TURN_X: usize = 0x278; // -1..1, right positive

/// Wheel within this of center leaves the game's own steering (keyboard) untouched.
const CENTER_EPSILON: f32 = 0.002;

hooks! {
    static UPDATE_HOOK: fn(vehicle: *mut c_void) -> ();
}

/// The player car's motion in its own frame, for the FFB (aligning torque).
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    /// Forward speed, m/s.
    pub v_x: f32,
    /// Lateral speed, m/s, right positive.
    pub v_y: f32,
    /// Heading, radians, counter-clockwise from world +x (a right turn lowers it).
    pub heading: f32,
    /// World-space velocity, m/s (z up), for impacts: its change between ticks doesn't
    /// include the frame rotating with the car, unlike v_x/v_y.
    pub world_velocity: [f32; 3],
    /// Flat forward unit vector (x, y), world space.
    pub forward: [f32; 2],
    /// `IsInAir()`.
    pub in_air: bool,
    /// The highest `IsSkidding(threshold)` threshold exceeded, from [`SLIP_THRESHOLDS`]
    /// (0 if none): the game's own wheel slip, mostly driven-wheel spin (task 5).
    pub wheel_slip: f32,
}

/// `IsSkidding` thresholds searched each tick, ascending (the telemetry sweep's upper part).
const SLIP_THRESHOLDS: [f32; 8] = [0.2, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 5.0];

/// The highest threshold in [`SLIP_THRESHOLDS`] the car exceeds (binary search: the answer
/// is monotonic in the threshold), 0 if none.
fn wheel_slip(vehicle: &Ref<VehicleObject>) -> f32 {
    let skidding =
        |threshold: f32| call!(vehicle, "IsSkidding" (threshold) -> bool).unwrap_or(false);
    // First index whose threshold is not exceeded.
    let (mut lo, mut hi) = (0, SLIP_THRESHOLDS.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        if skidding(SLIP_THRESHOLDS[mid]) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    if lo == 0 {
        0.0
    } else {
        SLIP_THRESHOLDS[lo - 1]
    }
}

static MOTION: Mutex<Option<Motion>> = Mutex::new(None);

static INSTALLED: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// When true (VR hand-steering suppression active without a drawn weapon), write `STEER`
/// even inside `CENTER_EPSILON` so VR hand-grab input cannot steer around center.
static HOLD_CENTER: AtomicBool = AtomicBool::new(false);
static PLAYER_VEHICLE: AtomicUsize = AtomicUsize::new(0);
/// The player's vehicle is a motorcycle (`vehicleBikeBaseObject`).
static BIKE: AtomicBool = AtomicBool::new(false);
/// The player car's `GetCurrentSpeed()` (m/s, forward, negative in reverse), f32 bits.
static SPEED: AtomicU32 = AtomicU32::new(0);
static STEER: AtomicU32 = AtomicU32::new(0);
static THROTTLE: AtomicU32 = AtomicU32::new(0);
static BRAKE: AtomicU32 = AtomicU32::new(0);

static PLAYER_CALLS: AtomicU32 = AtomicU32::new(0);
static WRITES: AtomicU32 = AtomicU32::new(0);
static INVALID: AtomicU32 = AtomicU32::new(0);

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

/// The vehicle the player is driving: the object pointer the detour receives, its speed, its
/// motion and whether it's a motorcycle. Call from the game thread.
fn player_vehicle() -> Option<(usize, f32, Option<Motion>, bool)> {
    let player: Ref<GameObject> =
        call!("GetPlayerObject;GameInstance" (GameInstance::new()) -> Ref<GameObject>).ok()?;
    if player.is_null() {
        return None;
    }
    let vehicle: WeakRef<VehicleObject> =
        call!("GetMountedVehicle;GameObject" (player) -> WeakRef<VehicleObject>).ok()?;
    let vehicle = vehicle.upgrade()?;
    if !call!(vehicle, "IsPlayerDriver" () -> bool).ok()? {
        return None;
    }
    // A script method: its RTTI name carries the signature suffix (NativeDB "GetCurrentSpeed;").
    let speed = call!(vehicle, "GetCurrentSpeed;" () -> f32).unwrap_or(0.0);
    let motion = (|| {
        let velocity = call!(vehicle, "GetLinearVelocity" () -> Vector4).ok()?;
        let forward = call!(vehicle, "GetWorldForward" () -> Vector4).ok()?;
        // Right of forward, flat (as in telemetry.lua).
        let length = forward.x.hypot(forward.y);
        if length < 1e-3 {
            return None;
        }
        let (fx, fy) = (forward.x / length, forward.y / length);
        Some(Motion {
            v_x: velocity.x * fx + velocity.y * fy,
            v_y: velocity.x * fy - velocity.y * fx,
            heading: fy.atan2(fx),
            world_velocity: [velocity.x, velocity.y, velocity.z],
            forward: [fx, fy],
            in_air: call!(vehicle, "IsInAir" () -> bool).unwrap_or(false),
            wheel_slip: wheel_slip(&vehicle),
        })
    })();
    let bike = vehicle.is_a::<BikeObject>();
    let instance: &IScriptable = unsafe { vehicle.instance() }?.as_ref();
    Some((instance as *const IScriptable as usize, speed, motion, bike))
}

/// Refresh which vehicle the player drives. Call every tick from the game thread.
pub fn track_player_vehicle() {
    let (vehicle, speed, motion, bike) = player_vehicle().unwrap_or((0, 0.0, None, false));
    PLAYER_VEHICLE.store(vehicle, Ordering::Release);
    BIKE.store(bike, Ordering::Relaxed);
    store(&SPEED, speed);
    *MOTION.lock().unwrap_or_else(|e| e.into_inner()) = motion;
}

/// The player car's motion (`None` when not driving or unreadable), as of the last
/// `track_player_vehicle`.
pub fn motion() -> Option<Motion> {
    *MOTION.lock().unwrap_or_else(|e| e.into_inner())
}

/// The player car's forward speed in m/s (0 when not driving), as of the last
/// `track_player_vehicle`.
pub fn speed() -> f32 {
    load(&SPEED)
}

/// Publish the wheel (-1..1, already scaled to the steering range) and pedals (0..1),
/// and turn direct injection on. When `hold_center` is true, `steer` is written even inside
/// [`CENTER_EPSILON`] so VR hand-grab steering does not leak through while centered.
pub fn publish(steer: f32, throttle: f32, brake: f32, hold_center: bool) {
    store(&STEER, steer.clamp(-1.0, 1.0));
    store(&THROTTLE, throttle.clamp(0.0, 1.0));
    store(&BRAKE, brake.clamp(0.0, 1.0));
    HOLD_CENTER.store(hold_center, Ordering::Relaxed);
    ACTIVE.store(true, Ordering::Release);
}

/// A native game system, looked up by its interface type first (where the game registers
/// systems), then its class. Null if absent. Call from the game thread.
fn system(interface: &str, class: &str) -> Ref<ScriptableSystem> {
    let rtti = RttiSystem::get();
    let game = GameEngine::get().game_instance();
    [interface, class]
        .into_iter()
        .filter_map(|name| rtti.get_class(CName::new(name)))
        .map(|class| game.get_system(class.as_type()))
        .find(|system| !system.is_null())
        .unwrap_or_default()
}

/// Whether photo mode is on. Photo mode doesn't stop `UpdateVehicleCameraInput`, so the FFB
/// watchdog misses it. `None` = couldn't ask.
pub fn photo_mode() -> Option<bool> {
    let system = system("gameIPhotoModeSystem", "gamePhotoModeSystem");
    let system = unsafe { system.instance() }?;
    call!(system, "IsPhotoModeActive" () -> bool).ok()
}

/// The time system's paused state (false in the hub menus: map, inventory...).
/// `None` = couldn't ask.
pub fn paused() -> Option<bool> {
    let system = system("gameITimeSystem", "gameTimeSystem");
    let system = unsafe { system.instance() }?;
    call!(system, "IsPausedState" () -> bool).ok()
}

/// The world's active time dilation (1 = normal), for the radial menu and the scanner,
/// which slow time without pausing. No reason given, so presumably the combined value.
/// `None` = couldn't ask.
pub fn time_dilation() -> Option<f32> {
    let system = system("gameITimeSystem", "gameTimeSystem");
    let system = unsafe { system.instance() }?;
    call!(system, "GetActiveTimeDilation" (CName::default(), false) -> f32).ok()
}

/// The player car's object address (0 when not driving), as of the last
/// `track_player_vehicle`. For the memory scan (memscan.rs).
pub fn player_vehicle_ptr() -> usize {
    PLAYER_VEHICLE.load(Ordering::Relaxed)
}

/// Whether the player is riding a motorcycle (as of the last `track_player_vehicle`).
pub fn bike() -> bool {
    BIKE.load(Ordering::Relaxed)
}

/// Whether the player is driving a car (as of the last `track_player_vehicle`).
pub fn driving() -> bool {
    PLAYER_VEHICLE.load(Ordering::Relaxed) != 0
}

/// How many times the game has updated the player car's driving inputs. The FFB watchdog
/// (ffb.rs) closes the gate when this stops changing.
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
    if !ACTIVE.load(Ordering::Acquire) {
        return;
    }

    let wheel = load(&STEER);
    let turn_out = resolve_turn(wheel, turn, HOLD_CENTER.load(Ordering::Relaxed));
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
}
