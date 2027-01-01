//! Every game memory location Dryverpunk reads, writes or calls: field offsets, the input
//! hook's address hash and, per game build, code addresses (`build`). How each was found and
//! checked is in docs/internals/memory-layout.md.
//!
//! The constants here hold on every known build. When a build moves one, it moves into
//! `build::Build` with a value per build.

pub mod build;

/// RED4ext address hash of `vehicle::BaseObject::UpdateVehicleCameraInput`, the input hook.
pub const UPDATE_VEHICLE_CAMERA_INPUT: u32 = 501_486_464;
/// RED4ext address hash of `Transmission::ChangeGear`, the per-vehicle manual gearbox hook
/// (`bool (Transmission*, int, bool, bool)`). Present on both 2.50 (`0x81DB9C`) and 2.51 (`0x26B8970`).
pub const TRANSMISSION_CHANGE_GEAR: u32 = 2_988_707_990;

// `vehicle::BaseObject` driving inputs, f32 each (docs/internals/memory-layout.md).
pub const ACCELERATE: usize = 0x264; // 0..1
pub const DECELERATE: usize = 0x268; // 0..1
pub const FORWARD_AXIS: usize = 0x270; // accelerate - decelerate (plus anything else the game mixes in)
pub const TURN_X: usize = 0x278; // -1..1, right positive

// Pedal controller, at `[vehicle + PEDAL_CONTROLLER]` (docs/internals/memory-layout.md).
pub const PEDAL_CONTROLLER: usize = 0xBC0;
/// Back-pointer to `vehicle::BaseObject`.
pub const PEDAL_CONTROLLER_VEHICLE: usize = 0x00;
/// Forced braking active flag (`u8`: `0` inactive, `1` active).
pub const PEDAL_CONTROLLER_FORCE_BRAKES: usize = 0x20;
/// `vehicle::BaseObject`: secondary object checked by `IsForceBraking` (`+0x68` bit 2).
pub const VEH_FORCE_BRAKE_OBJ: usize = 0x538;
pub const FORCE_BRAKE_FLAGS: usize = 0x68;
pub const FORCE_BRAKE_FLAG_BIT: u32 = 1 << 2;

// Transmission, at `[vehicle + TRANSMISSION]`; what not to write:
// docs/internals/memory-layout.md.
pub const TRANSMISSION: usize = 0xBC8;
/// Back-pointer to `vehicle::BaseObject`.
pub const TRANSMISSION_VEHICLE: usize = 0x00;
/// Inline `GearData[8]` table (`0x30` bytes each): index `0` is reverse, `1..gearCount-1` forward.
pub const TRANSMISSION_GEARS: usize = 0x18;
pub const GEAR_DATA_SIZE: usize = 0x30;
pub const MAX_GEARS: usize = 8;
/// Fields inside one `GearData` entry.
pub const GEAR_MIN_SPEED: usize = 0x00;
pub const GEAR_MAX_SPEED: usize = 0x04;
pub const GEAR_MIN_RPM: usize = 0x08;
pub const GEAR_MAX_RPM: usize = 0x0C;
pub const GEAR_TORQUE_MUL: usize = 0x10;
/// The driven wheels' speed at the gear's top speed (RPM).
pub const GEAR_MAX_WHEEL_RPM: usize = 0x18;
/// The straight line the game runs the gear on: the engine speed at a wheel speed of 0 (RPM) and
/// the engine RPM per RPM of the driven wheels.
pub const GEAR_LINE_RPM: usize = 0x1C;
pub const GEAR_LINE_SLOPE: usize = 0x20;
pub const GEAR_IS_REVERSE: usize = 0x2C;
/// Total gear count (including reverse at index `0`).
pub const TRANSMISSION_GEAR_COUNT: usize = 0x198;
/// Driven tire radius (m), cached from the first driven wheel setup.
pub const TRANSMISSION_TIRE_RADIUS: usize = 0x1A0;
/// Active shift timer (`f32`): `-FLT_MAX` idle, counts down from `gearChangeTime` during a shift.
/// With the previous gear -1 and a forward target gear, the game's clutch is engaged
/// `1 - timer / SHIFT_TIME`.
pub const SHIFT_TIMER: usize = 0x1AC;
/// How long the game's gear change takes (s; TweakDB `gearChangeTime`).
pub const SHIFT_TIME: usize = 0x1B0;
pub const TARGET_GEAR: usize = 0x1C4;
pub const ENGAGED_GEAR: usize = 0x1C8;
pub const PREV_GEAR: usize = 0x1CC;
/// The engine speed the game sets after a shift (RPM).
pub const SHIFT_RPM: usize = 0x1D0;

// Engine, at `[vehicle + ENGINE]` (docs/internals/memory-layout.md).
pub const ENGINE: usize = 0xBD0;
/// Back-pointer to `vehicle::BaseObject`.
pub const ENGINE_VEHICLE: usize = 0x00;
/// Live physics-tick simulated engine RPM.
pub const ENGINE_RPM: usize = 0x14;
/// Smoothed/jittered display RPM (HUD and audio).
pub const ENGINE_DISPLAY_RPM: usize = 0x18;
/// Engine running flag (`0` off, `1` on).
pub const ENGINE_ON: usize = 0x60;
/// TweakDB `minRPM` (idle).
pub const ENGINE_MIN_RPM: usize = 0x68;
/// TweakDB `maxRPM` (redline).
pub const ENGINE_MAX_RPM: usize = 0x6C;
/// In the engine: the game's clutch, 0 open to 1 closed, recomputed every tick (read only).
pub const ENGINE_CLUTCH: usize = 0x34;
/// In the engine, for its tick (`clutch_hook.rs`, docs/internals/memory-layout.md):
/// the speed it sets the driven wheels to (RPM), its torque times the gear's ratio, its flywheel,
/// and the driven wheels' inertia, reaction and brake torque added up by the wheel tick, with the
/// ratio that divides the first two.
pub const ENGINE_WHEEL_TARGET: usize = 0x1C;
pub const ENGINE_WHEEL_INERTIA: usize = 0x20;
pub const ENGINE_TORQUE: usize = 0x24;
pub const ENGINE_WHEEL_REACTION: usize = 0x28;
pub const ENGINE_WHEEL_BRAKE: usize = 0x2C;
pub const ENGINE_WHEEL_RATIO: usize = 0x74;
pub const ENGINE_FLYWHEEL: usize = 0x78;
/// What the game multiplies its torque curve (0 to 1) by, read only: the engine's greatest torque
/// (Nm) and two factors in the engine, and one more in the `vehicle::BaseObject` (1 from the
/// start). What moves the factors isn't known.
pub const ENGINE_MAX_TORQUE: usize = 0x64;
pub const ENGINE_TORQUE_FACTORS: [usize; 2] = [0x54, 0x08];
pub const VEH_TORQUE_FACTOR: usize = 0xA48;
/// `vehicle::BaseObject`: the throttle the game drives the engine with, 0 to 1 (f32).
pub const VEH_THROTTLE: usize = 0x2B4;

/// `vehicle::BaseObject`: the car's audio object (`shift_sound.rs`,
/// docs/internals/memory-layout.md).
pub const VEH_AUDIO: usize = 0x608;
/// `vehicle::BaseObject`: the object the game starts the car's effects through; it begins with a
/// pointer to the car (checked before use).
pub const VEH_EFFECTS: usize = 0x5F8;
/// In the audio object: the sound emitter the game posts the car's events on, and the id (u64,
/// a key in the game's table of sound objects, not a pointer) its sound parameters go to
/// (`[+0x138]+0x48`).
pub const AUDIO_EMITTER: usize = 0x198;
pub const AUDIO_PARAM_OWNER: usize = 0x138;
pub const AUDIO_PARAM_ID: usize = 0x48;
/// In the audio object: which of its two sound sets is in use (u8), and the two.
pub const AUDIO_SET_PICK: usize = 0x41A;
pub const AUDIO_SET_PICKED: usize = 0x1B0;
pub const AUDIO_SET: usize = 0x1B8;
/// In the audio object: the gear as its sounds know it (i32: -1 reverse, 0 neutral, 1..).
pub const AUDIO_GEAR: usize = 0x4A4;
/// In a sound set: the events (CName) of a change up and down starting
/// (`audioVehicleMechanicalData` `gearUpBeginEvent`, `gearDownBeginEvent`).
pub const SET_GEAR_UP: usize = 0x238;
pub const SET_GEAR_DOWN: usize = 0x248;
/// The sound parameter that carries the gear, by the game's own number.
pub const PARAM_GEAR: u32 = 0x23;

/// `vehicle::BaseObject`: where the rigid body pointer is; `wheel_phys::locate` checks it and
/// searches when it's wrong.
pub const PHYSICS_DATA: usize = 0x2D8;
/// The wheeled physics pointer sits just before the rigid body's.
pub const PHYSICS_BEFORE_DATA: usize = 8;

// `WheeledPhysics`.
pub const MAX_WHEEL_TURN: usize = 0xC50;
/// Air resistance factor (TweakDB `airResistanceFactor`): the air drag function adds about
/// 1.15 × this × v² N against the velocity each step (`0x6E5670` on 2.50).
pub const AIR_DRAG: usize = 0xC90;
/// The brake (m/s²) the game puts on a car with no gear in, over 0.1 m/s (TweakDB
/// `lowVelStoppingDeceleration`).
pub const NEUTRAL_BRAKE: usize = 0xC98;
/// Active wheel count (`u32`: 4 on cars, 2 on motorcycles).
pub const WHEEL_COUNT: usize = 0x5D0;
/// Four wheel runtime blocks.
pub const WHEELS: usize = 0x5E0;
pub const WHEEL_SIZE: usize = 0x190;
/// In a wheel block: how fast the wheel turns (rad/s, positive rolling forward).
pub const WHEEL_SPIN: usize = 0xE4;
/// Four `vehicle::Wheel` setup structs (fronts 0/1, rears 2/3;
/// docs/internals/memory-layout.md).
pub const WHEEL_SETUPS: usize = 0x110;
pub const WHEEL_SETUP_SIZE: usize = 0x130;
pub const SETUP_TOTAL_TRAVEL: usize = 0x64;
pub const SETUP_TIRE_RADIUS: usize = 0x6C;
pub const SETUP_RIM_RADIUS: usize = 0x70;
pub const SETUP_TIRE_WIDTH: usize = 0x74;
pub const SETUP_ROLLING_RESISTANCE: usize = 0x80;
/// `frictionMulLongitudinal` and `frictionMulLateral`; which is which isn't confirmed.
pub const SETUP_FRICTION_LONGITUDINAL: usize = 0x84;
pub const SETUP_FRICTION_LATERAL: usize = 0x88;
pub const SETUP_MASS: usize = 0x94;
pub const SETUP_MAX_BRAKE_TORQUE: usize = 0xA0;
/// TweakDB `springStiffness` and `swaybarStiffness` × 1,635.
pub const SETUP_SPRING_STIFFNESS: usize = 0xA4;
pub const SETUP_SWAYBAR_STIFFNESS: usize = 0xA8;
pub const SETUP_SPRING_DAMPING: usize = 0xB4;
pub const SETUP_REBOUND_DAMPING: usize = 0xB8;
pub const SETUP_DROOP: usize = 0xD0;
pub const SETUP_COMP_LEN: usize = 0xD4;
/// Driven wheel flag (`u8`: `1` driven, `0` non-driven).
pub const SETUP_IS_DRIVE: usize = 0xE0;
pub const SETUP_IS_HANDBRAKE: usize = 0xE2;

/// The mean turning speed (rad/s, positive rolling forward) of the driven wheels among the
/// first `count` of the wheeled physics at `physics`, read through `u8_at` and `f32_at`: each
/// caller's own way into game memory (checked from the tick, direct inside the game's physics
/// step). `None` with no driven wheel or a read that fails.
pub fn driven_wheel_spin(
    physics: usize,
    count: usize,
    u8_at: impl Fn(usize) -> Option<u8>,
    f32_at: impl Fn(usize) -> Option<f32>,
) -> Option<f32> {
    let (mut sum, mut driven) = (0.0, 0.0);
    for w in 0..count {
        if u8_at(physics + WHEEL_SETUPS + w * WHEEL_SETUP_SIZE + SETUP_IS_DRIVE)? != 0 {
            sum += f32_at(physics + WHEELS + w * WHEEL_SIZE + WHEEL_SPIN)?;
            driven += 1.0;
        }
    }
    (driven > 0.0).then(|| sum / driven)
}
/// Steering in `WheeledPhysics`: (name, offset). Found by correlation with the wheel.
pub const PHYS_FIELDS: [(&str, usize); 6] = [
    ("steer target deg", 0xF4),
    ("steer input", 0xF8),
    ("steer deg", 0xE40),
    ("steer input 2", 0xE44),
    ("inner wheel deg", 0xE38),
    ("outer wheel deg", 0xE3C),
];

// In a wheel block.
/// The wheel's surface (`physMaterial`, a CName hash). An unknown hash looks up as "" (the
/// SDK's `CNamePool::Get` never returns null).
pub const SURFACE: usize = 0xA0;
/// Flat tire flag (`u8`: `0` intact, `1` flat; `VehicleDestruction_SetWheelState` /
/// `VehicleWheeledObject_GetFlatTireIndex`).
pub const WHEEL_IS_FLAT: usize = 0x158;
/// Per-wheel floats: (name, offset; docs/internals/memory-layout.md). The
/// names with `?` fit their behavior but aren't proven; the `u..` ones are unknown. The names
/// are `.drvp` columns, and `wheel_phys` indexes some by position.
pub const WHEEL_FIELDS: [(&str, usize); 26] = [
    ("steerAngle", 0x104),
    ("rotation", 0x108),
    ("load", 0xFC),
    ("contact", 0x100),
    ("slip?", 0x118),
    ("groundSpeed?", 0xF4),
    ("brakeTorque?", 0xE8),
    ("driveTorque?", 0xEC),
    ("springCompression", 0x120),
    ("dampedSpringForce", 0x128),
    ("swaybarDisplacement", 0x124),
    ("visualDisplacement", 0x11C),
    ("airTime", 0x134),
    ("uBC", 0xBC),
    ("uF0", 0xF0),
    ("groundSpeedAcross?", 0xF8),
    ("u12C", 0x12C),
    ("u130", 0x130),
    ("u164", 0x164),
    ("u168", 0x168),
    ("u170", 0x170),
    ("u178", 0x178),
    ("u17C", 0x17C),
    ("u180", 0x180),
    ("u18C", 0x18C),
    ("angularVel", WHEEL_SPIN),
];

// `PhysicsData`, the rigid body.
pub const DATA_VELOCITY: usize = 0x18;
/// Angular velocity z (rad/s, counter-clockwise from above): the yaw rate.
pub const DATA_YAW_RATE: usize = 0x2C;
/// The body's world position (the center of mass).
pub const DATA_POSITION: usize = 0x170;
/// Back-pointer to the vehicle.
pub const DATA_VEHICLE: usize = 0x180;
/// The body's bounding box in the car's own frame, m: its lowest and highest corner, each x
/// (width), y (length), z (height) and a fourth value. Eight vehicles on 2.50, 2026-12-18.
pub const DATA_BOX_MIN: usize = 0x190;
pub const DATA_BOX_MAX: usize = 0x1A0;
pub const DATA_TOTAL_MASS: usize = 0x1BC;
pub const DATA_CHASSIS_MASS: usize = 0x1C0;

// The steering speed taper's data (docs/internals/memory-layout.md);
// its code addresses are per build, in `build`.
/// `vehicle::BaseObject`: the curve set holder; the set is at its `+0x8`.
pub const VEH_CURVES: usize = 0x2E0;
/// `vehicle::BaseObject`: the vehicle state.
pub const VEH_STATE: usize = 0x5F0;
/// In the vehicle state: the speed the curve `c0` is evaluated at.
pub const STATE_SPEED_CURVE_X: usize = 0xCC;
/// `WheeledPhysics`: back-pointers to the vehicle.
pub const PHYS_OWNER_A: usize = 0x60;
pub const PHYS_OWNER_B: usize = 0x108;
/// `WheeledPhysics`: `useAlternativeTurnUpdate` (u8).
pub const PHYS_ALT_TURN: usize = 0xC5C;
/// In the curve set: the entries, their count, and the size of one.
pub const CURVE_SET_ENTRIES: usize = 0x40;
pub const CURVE_SET_COUNT: usize = 0x4C;
pub const CURVE_ENTRY_STRIDE: usize = 0x40;
