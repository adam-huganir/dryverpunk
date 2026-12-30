//! The vehicle the player is driving, looked up on the game thread each tick
//! (`GetPlayerObject` → `GetMountedVehicle` → `IsPlayerDriver`), and its state for the FFB and
//! gearbox: speed, velocity and heading, in the air, the game's wheel slip (`IsSkidding`), the
//! collision force (`GetCollisionForce`), whether the game's autodrive drives it
//! (`IsAutoDriveModeEnabled`, a native, so it works without the redscript HUD). Also
//! exposes the car's address (`player_vehicle_ptr`) for the input hook, the memory scan and
//! the gearbox.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};

use atomic_float::AtomicF32;
use dryverpunk_logic::car::{Axes, Motion, Vec3};
use red4ext_rs::call;
use red4ext_rs::types::{GameInstance, IScriptable, Ref, WeakRef};
use red4ext_rs_bindings::{BikeObject, GameObject, VehicleObject};

use super::types::Vector4;

/// `IsSkidding` thresholds searched each tick, ascending.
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
pub(super) static PLAYER_VEHICLE: AtomicUsize = AtomicUsize::new(0);
/// The player car's transmission object (`[vehicle + TRANSMISSION]`, 0 when not driving or
/// unreadable). Read by `gear_hook` so only the player's driven vehicle has its automatic
/// gear changes suppressed.
pub(super) static PLAYER_TRANSMISSION: AtomicUsize = AtomicUsize::new(0);
/// The player's vehicle is a motorcycle (`vehicleBikeBaseObject`).
static BIKE: AtomicBool = AtomicBool::new(false);
/// The game's autodrive on the player's car: 0 unknown, 1 off, 2 on.
static AUTODRIVE: AtomicU8 = AtomicU8::new(0);
/// The player car's `GetCurrentSpeed()` (m/s, forward, negative in reverse).
static SPEED: AtomicF32 = AtomicF32::new(0.0);

/// What [`player_vehicle`] reads: the car's address, speed, motion, whether it's a bike, and
/// whether autodrive drives it.
type Seen = (usize, f32, Option<Motion>, bool, Option<bool>);

/// The vehicle the player is driving: the object pointer the detour receives, its speed, its
/// motion and whether it's a motorcycle. Call from the game thread.
fn player_vehicle() -> Option<Seen> {
    let game = GameInstance::new()?;
    let player: Ref<GameObject> =
        call!("GetPlayerObject;GameInstance" (game) -> Ref<GameObject>).ok()?;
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
        let pitch = forward.z.clamp(-1.0, 1.0).asin();
        let (roll, axes) = match (
            call!(vehicle, "GetWorldRight" () -> Vector4).ok(),
            call!(vehicle, "GetWorldUp" () -> Vector4).ok(),
        ) {
            (Some(right), Some(up)) => (
                (-right.z).atan2(up.z),
                Axes {
                    right: Vec3::new(right.x, right.y, right.z),
                    up: Vec3::new(up.x, up.y, up.z),
                    forward: Vec3::new(forward.x, forward.y, forward.z),
                },
            ),
            _ => (0.0, Axes::flat([fx, fy])),
        };
        Some(Motion {
            forward_speed_m_s: velocity.x * fx + velocity.y * fy,
            right_speed_m_s: velocity.x * fy - velocity.y * fx,
            heading_rad: fy.atan2(fx),
            pitch_rad: pitch,
            roll_rad: roll,
            world_velocity_m_s: Vec3::new(velocity.x, velocity.y, velocity.z),
            flat_forward: [fx, fy],
            axes,
            in_air: call!(vehicle, "IsInAir" () -> bool).unwrap_or(false),
            skid: wheel_slip(&vehicle),
            collision_force: call!(vehicle, "GetCollisionForce" () -> Vector4)
                .map(|f| Vec3::new(f.x, f.y, f.z))
                .unwrap_or_default(),
        })
    })();
    let bike = vehicle.is_a::<BikeObject>();
    // The vehicle's own flag, which the game's scripts check to stop autodrive on a teleport or
    // a hit (`VehicleObject.OnTeleport`, `OnHit`).
    let autodrive = call!(vehicle, "IsAutoDriveModeEnabled" () -> bool).ok();
    let instance: &IScriptable = unsafe { vehicle.instance() }?.as_ref();
    Some((
        instance as *const IScriptable as usize,
        speed,
        motion,
        bike,
        autodrive,
    ))
}

/// Refresh which vehicle the player drives. Call every tick from the game thread. Always none
/// when the game exe is no known build (`super::offsets::build`).
pub fn track_player_vehicle() {
    let (vehicle, speed, motion, bike, autodrive) = super::offsets::build::current()
        .and_then(|_| player_vehicle())
        .unwrap_or((0, 0.0, None, false, None));
    let transmission = (vehicle != 0)
        .then(|| super::mem::ptr_at(vehicle + super::offsets::TRANSMISSION))
        .flatten()
        .unwrap_or(0);
    PLAYER_TRANSMISSION.store(transmission, Ordering::Release);
    PLAYER_VEHICLE.store(vehicle, Ordering::Release);
    BIKE.store(bike, Ordering::Relaxed);
    AUTODRIVE.store(
        match autodrive {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        },
        Ordering::Relaxed,
    );
    SPEED.store(speed, Ordering::Relaxed);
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
    SPEED.load(Ordering::Relaxed)
}

/// The player car's object address (0 when not driving), as of the last
/// `track_player_vehicle`. For the memory scan, the car physics and the gearbox.
pub fn player_vehicle_ptr() -> usize {
    PLAYER_VEHICLE.load(Ordering::Relaxed)
}

/// Whether the game's autodrive drives the player's car (`IsAutoDriveModeEnabled`), as of the
/// last `track_player_vehicle`; `None` when not driving or the call failed.
pub fn autodrive() -> Option<bool> {
    match AUTODRIVE.load(Ordering::Relaxed) {
        1 => Some(false),
        2 => Some(true),
        _ => None,
    }
}

/// Whether the player is riding a motorcycle (as of the last `track_player_vehicle`).
pub fn bike() -> bool {
    BIKE.load(Ordering::Relaxed)
}

/// Whether the player is driving a car (as of the last `track_player_vehicle`).
pub fn driving() -> bool {
    PLAYER_VEHICLE.load(Ordering::Relaxed) != 0
}
