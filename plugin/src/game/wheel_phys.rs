//! Car physics readout: the game's per-wheel runtime data and the rigid body, read from memory
//! each tick for the FFB and `.drvp` recordings (the `phys` stream) (docs/tasks/10-wheel-physics.md).
//!
//! Game 2.5 layout, based on the RED4ext SDK fork used by Let There Be Flight (jackhumbert,
//! MIT); offsets and how each was checked are in docs/internals/memory-layout.md:
//!
//! - `vehicle::BaseObject` holds `physics` (`vehicle::WheeledPhysics` for cars) at `+0x2D0`
//!   and `physicsData` (`vehicle::PhysicsData`, the rigid body) at `+0x2D8`.
//! - `WheeledPhysics`: `maxWheelTurnDeg` at `+0xC50`; the commanded steering angle and input
//!   at `+0xF4`/`+0xF8` and again at `+0xE40`/`+0xE44`, the inner and outer front wheel angles
//!   at `+0xE38`/`+0xE3C`.
//! - Four wheel blocks from `+0x5E0`, `0x190` bytes each, fronts first (w0 front left, w1
//!   front right): the rigid body pointer at `+0x40`, the surface at `+0xA0`, the steering
//!   angle at `+0x104` (degrees, left positive) and the fields in `WHEEL_FIELDS`.
//!
//! Reads go through `ReadProcessMemory` (`mem.rs`), so a wrong pointer fails the read
//! instead of crashing; the values are then NaN. The physics runs on its own threads, so a
//! value can be a step old or torn.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::log::{info, warn};
use dryverpunk_core::car::Chassis;
use dryverpunk_core::drvp;
use red4ext_rs::PluginOps;
use red4ext_rs::types::CName;

use super::mem::{f32_at, ptr_at, read};
use super::steer_taper::taper_own_max;
use crate::Dryverpunk;
use crate::atomic::AtomicF32;

/// Where the rigid body pointer is on 2.5; `locate` checks it and searches when it's wrong.
const PHYSICS_DATA: usize = 0x2D8;
/// The wheeled physics pointer sits just before the rigid body's.
const PHYSICS_BEFORE_DATA: usize = 8;
/// Where `locate` searches the vehicle for the rigid body pointer, as Direct Wheel's probe
/// does (`rtti_offsets.cpp`, MIT; docs/references/direct-wheel-comparison.md).
const SEARCH: std::ops::Range<usize> = 0x200..0x400;
/// While nothing is found (physics not set up yet on mount, or the layout moved), search
/// again only every this many ticks.
const SEARCH_EVERY: u32 = 60;
/// In `WheeledPhysics` (2.5).
pub(super) const MAX_WHEEL_TURN: usize = 0xC50;
const WHEELS: usize = 0x5E0;
const WHEEL_SIZE: usize = 0x190;
/// A wheel's angular velocity, rad/s, in its block (from Hardwired; not a CSV column).
const WHEEL_SPEED: usize = 0xE4;
/// Four `vehicle::Wheel` setup structs inside `WheeledPhysics` (fronts 0/1, rears 2/3;
/// docs/internals/memory-layout.md#wheel-setup).
const WHEEL_SETUPS: usize = 0x110;
const WHEEL_SETUP_SIZE: usize = 0x130;
const SETUP_TOTAL_TRAVEL: usize = 0x64;
const SETUP_TIRE_RADIUS: usize = 0x6C;
const SETUP_DROOP: usize = 0xD0;
const SETUP_COMP_LEN: usize = 0xD4;
/// In `PhysicsData`.
const DATA_VELOCITY: usize = 0x18;
/// Angular velocity z (rad/s, counter-clockwise from above): the yaw rate.
const DATA_YAW_RATE: usize = 0x2C;
/// The body's world position (the center of mass).
const DATA_POSITION: usize = 0x170;
const DATA_VEHICLE: usize = 0x180;
const DATA_TOTAL_MASS: usize = 0x1BC;
const DATA_CHASSIS_MASS: usize = 0x1C0;

/// Steering in `WheeledPhysics`: (name, offset). Found by correlation with the wheel.
const PHYS_FIELDS: [(&str, usize); 6] = [
    ("steer target deg", 0xF4),
    ("steer input", 0xF8),
    ("steer deg", 0xE40),
    ("steer input 2", 0xE44),
    ("inner wheel deg", 0xE38),
    ("outer wheel deg", 0xE3C),
];

/// Per-wheel floats: (name, offset in the 2.5 wheel block;
/// docs/internals/memory-layout.md#wheel-runtime-data). The names with `?` fit their behavior
/// but aren't proven; the `u..` ones are unknown.
const WHEEL_FIELDS: [(&str, usize); 25] = [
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
];

/// Index of `springCompression` in `WHEEL_FIELDS`.
const SPRING_COMPRESSION_FIELD: usize = 8;
/// Index of `dampedSpringForce` in `WHEEL_FIELDS`.
const DAMPER_FORCE_FIELD: usize = 9;
/// Index of `load` in `WHEEL_FIELDS`.
const LOAD_FIELD: usize = 2;
/// Indices of the ground speed along the wheel (`groundSpeed?`, `+0xF4`) and across it
/// (`groundSpeedAcross?`, `+0xF8`) in `WHEEL_FIELDS`.
const GROUND_ALONG_FIELD: usize = 5;
const GROUND_ACROSS_FIELD: usize = 15;

/// Highest wheel contact a plausible motorcycle read may have: motorcycles can read slightly
/// above 1. Cars stay within 0..1.
const BIKE_CONTACT_MAX: f32 = 1.5;

/// Whether a chassis read looks like a car's or a motorcycle's wheel data (2.5 layout): each
/// contact 0..1, or 0..[`BIKE_CONTACT_MAX`] on two wheels (a fraction on rough ground, so it
/// can't check the layout alone), each load finite and between 0 and m·g, and with any wheel
/// touching the loads summing to at least `0.05` m·g. Downforce takes the sum over m·g at
/// speed, but one wheel stays well under it. Rejects other layouts (a stale pointer) whose
/// small floats would otherwise read as wheels on the ground. A motorcycle passes: its
/// wheels 2 and 3 read all zeros.
fn plausible(contact: [f32; 4], load: [f32; 4], mass: f32, two_wheels: bool) -> bool {
    let weight = mass * 9.81;
    let total: f32 = load.iter().sum();
    let contact_max = if two_wheels { BIKE_CONTACT_MAX } else { 1.0 };
    mass > 0.0
        && contact.iter().all(|c| (0.0..=contact_max).contains(c))
        && load
            .iter()
            .all(|l| l.is_finite() && (0.0..=weight).contains(l))
        && (contact.iter().all(|c| *c == 0.0) || total >= 0.05 * weight)
}

/// The wheel's surface (`physMaterial`, a CName hash) in the wheel block. An unknown hash
/// looks up as "" (the SDK's `CNamePool::Get` never returns null).
const SURFACE: usize = 0xA0;

/// This tick's chassis (`None` when not driving or unreadable), and the axle distances held
/// for the current car. The wheel positions and the body position aren't updated at the same
/// moment, so moving they disagree by up to about 0.2 m along the car; the distances are
/// taken near standstill and held.
/// Wheel positions also go to infinity while a wheel is in the air.
static CHASSIS: Mutex<Option<Chassis>> = Mutex::new(None);
static AXLES: Mutex<Axles> = Mutex::new(Axles {
    vehicle: 0,
    distances: None,
    settled: false,
});
/// Speed (m/s) under which the axle distances are measured.
const AXLE_SPEED: f32 = 0.5;

/// The axle distances held for a car: front and rear from the center of mass, and whether
/// they were measured near standstill.
struct Axles {
    /// The vehicle they were measured on; another one (or none) clears them.
    vehicle: usize,
    distances: Option<(f32, f32)>,
    settled: bool,
}

/// This tick's chassis state from the engine, for the FFB.
pub fn chassis() -> Option<Chassis> {
    *CHASSIS.lock().unwrap_or_else(|e| e.into_inner())
}

fn vec3_at(addr: usize) -> [f32; 3] {
    [0, 4, 8].map(|o| f32_at(addr + o))
}

/// Read `(tire_radius, total_suspension_travel)` in meters from the `vehicle::Wheel` setup
/// struct for wheel `w`; either value is `0.0` when unreadable or outside plausible bounds.
fn wheel_setup(physics: usize, w: usize) -> (f32, f32) {
    let base = physics + WHEEL_SETUPS + w * WHEEL_SETUP_SIZE;
    let radius = f32_at(base + SETUP_TIRE_RADIUS);
    let tire_radius = if radius.is_finite() && (0.1..=1.5).contains(&radius) {
        radius
    } else {
        0.0
    };
    let total = f32_at(base + SETUP_TOTAL_TRAVEL);
    let travel = if total.is_finite() && (0.05..=2.0).contains(&total) {
        total
    } else {
        let sum = f32_at(base + SETUP_DROOP) + f32_at(base + SETUP_COMP_LEN);
        if sum.is_finite() && (0.05..=2.0).contains(&sum) {
            sum
        } else {
            0.0
        }
    };
    (tire_radius, travel)
}

/// Center of mass to the front and rear axle, from the wheel positions (four, or a
/// motorcycle's two) and the body's position, if they make sense.
fn axle_distances(p: &[[f32; 3]; 4], two_wheels: bool, com: [f32; 3]) -> Option<(f32, f32)> {
    let mid = |a: [f32; 3], b: [f32; 3]| [0, 1, 2].map(|i| (a[i] + b[i]) / 2.0);
    // Motorcycles get a lower floor: their wheelbase is shorter.
    let (front, rear, min_length) = if two_wheels {
        (p[0], p[1], 1.0)
    } else {
        (mid(p[0], p[1]), mid(p[2], p[3]), 1.5)
    };
    let axis = [0, 1, 2].map(|i| front[i] - rear[i]);
    let length = axis.iter().map(|x| x * x).sum::<f32>().sqrt();
    let to_com: f32 = (0..3).map(|i| (com[i] - rear[i]) * axis[i]).sum::<f32>() / length;
    let ok = length.is_finite()
        && (min_length..6.0).contains(&length)
        && (0.0..length).contains(&to_com);
    ok.then_some((length - to_com, to_com))
}

/// Per wheel: the surface name and its hash ("" and 0 when none).
static SURFACES: Mutex<[(String, u64); 4]> = Mutex::new([const { (String::new(), 0) }; 4]);

/// Car-level values before the wheels.
const CAR_FIELDS: [&str; 8] = [
    "maxWheelTurnDeg",
    "data backptr ok",
    "total mass",
    "chassis mass",
    "data |v|",
    "yaw rate left+",
    "front axle m",
    "rear axle m",
];
/// Index of the first steering value, then of the first wheel value.
const PHYS_START: usize = CAR_FIELDS.len();
const WHEEL_START: usize = PHYS_START + PHYS_FIELDS.len();
const COUNT: usize = WHEEL_START + 4 * WHEEL_FIELDS.len();

static VALUES: [AtomicF32; COUNT] = [const { AtomicF32::nan() }; COUNT];

/// The vehicle `locate` last found the rigid body pointer for, and its offset.
static LOCATED: Mutex<(usize, usize)> = Mutex::new((0, PHYSICS_DATA));
/// Ticks until the next search while nothing is found.
static SEARCH_WAIT: AtomicU32 = AtomicU32::new(0);
/// Searches in a row that found nothing; a warning at `WARN_AFTER` (about 5 s at 60 fps).
static FAILED_SEARCHES: AtomicU32 = AtomicU32::new(0);
const WARN_AFTER: u32 = 5;

/// Whether `[vehicle+offset]` is a rigid body pointing back at `vehicle` (its `+0x180`).
fn points_back(vehicle: usize, offset: usize) -> bool {
    let Some(data) = ptr_at(vehicle + offset) else {
        return false;
    };
    let mut b = [0u8; 8];
    read(data + DATA_VEHICLE, &mut b) && usize::from_le_bytes(b) == vehicle
}

/// The offsets of the wheeled physics and rigid body pointers in `vehicle`: 2.5's when the
/// rigid body there points back at the vehicle, else the first pointer in `SEARCH` whose
/// target does, with the wheeled physics 8 bytes before it. Found once per vehicle and
/// logged when it isn't 2.5's, so a patch that moves them by a few fields keeps working.
/// The fields inside the two objects are still fixed offsets.
fn locate(vehicle: usize) -> (usize, usize) {
    let mut located = LOCATED.lock().unwrap_or_else(|e| e.into_inner());
    let as_pair = |data: usize| (data - PHYSICS_BEFORE_DATA, data);
    if located.0 == vehicle {
        return as_pair(located.1);
    }
    if points_back(vehicle, PHYSICS_DATA) {
        FAILED_SEARCHES.store(0, Ordering::Relaxed);
        *located = (vehicle, PHYSICS_DATA);
        return as_pair(PHYSICS_DATA);
    }
    if SEARCH_WAIT
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |w| w.checked_sub(1))
        .is_ok()
    {
        return as_pair(PHYSICS_DATA);
    }
    SEARCH_WAIT.store(SEARCH_EVERY, Ordering::Relaxed);
    match SEARCH
        .step_by(8)
        .find(|&offset| points_back(vehicle, offset))
    {
        Some(offset) => {
            FAILED_SEARCHES.store(0, Ordering::Relaxed);
            info!(
                Dryverpunk::env(),
                "physics pointers found at +{:#X}/+{offset:#X}, not 2.5's +{:#X}/+{PHYSICS_DATA:#X} (docs/internals/memory-layout.md)",
                offset - PHYSICS_BEFORE_DATA,
                PHYSICS_DATA - PHYSICS_BEFORE_DATA
            );
            *located = (vehicle, offset);
            as_pair(offset)
        }
        None => {
            // Normal for a tick or two on mount, before the physics is set up.
            if FAILED_SEARCHES.fetch_add(1, Ordering::Relaxed) + 1 == WARN_AFTER {
                warn!(
                    Dryverpunk::env(),
                    "no rigid body pointing back at the vehicle in +{:#X}..+{:#X}; physics reads will fail (has the game been patched? docs/internals/memory-layout.md)",
                    SEARCH.start,
                    SEARCH.end
                );
            }
            as_pair(PHYSICS_DATA)
        }
    }
}

/// The offsets [`locate`] last found for `vehicle`, else 2.5's, without searching: for a
/// second reader in the same tick, so the search pacing and the warning count once per tick.
pub(super) fn located(vehicle: usize) -> (usize, usize) {
    let located = LOCATED.lock().unwrap_or_else(|e| e.into_inner());
    let data = if located.0 == vehicle {
        located.1
    } else {
        PHYSICS_DATA
    };
    (data - PHYSICS_BEFORE_DATA, data)
}

/// The value names, in `VALUES` order.
fn field_names() -> Vec<String> {
    let mut out: Vec<String> = CAR_FIELDS.iter().map(|n| (*n).to_owned()).collect();
    out.extend(PHYS_FIELDS.iter().map(|(n, _)| (*n).to_owned()));
    for w in 0..4 {
        out.extend(WHEEL_FIELDS.iter().map(|(n, _)| format!("w{w} {n}")));
    }
    out
}

/// The `phys` stream of a `.drvp` recording: every value read here, then each wheel's
/// surface (chassis wheel order: `w0`..`w3`).
pub fn schema() -> drvp::Schema {
    let mut s = drvp::Schema::rows(
        "phys",
        "The car physics read from memory (docs/tasks/10-wheel-physics.md); field names ending in ? or starting with u are unconfirmed",
    );
    for name in field_names() {
        s.add(&name, drvp::Ty::F32, "", "");
    }
    for w in 0..4 {
        s.add(
            &format!("w{w} surface"),
            drvp::Ty::Str,
            "",
            "Physics material name",
        );
    }
    s
}

/// Write one `phys` row: the values [`update`] read last.
pub fn write(w: &mut drvp::FieldWriter<'_>) {
    for v in &VALUES {
        w.f32(v.load());
    }
    for i in 0..4 {
        w.str(&surface_name(i));
    }
}

/// Read everything for `vehicle` (0 = not driving: all NaN); `bike` is the class check
/// (`player_vehicle::bike`).
pub fn update(vehicle: usize, bike: bool) {
    {
        let mut axles = AXLES.lock().unwrap_or_else(|e| e.into_inner());
        if axles.vehicle != vehicle {
            // Another vehicle may have different axles.
            *axles = Axles {
                vehicle,
                distances: None,
                settled: false,
            };
        }
    }
    let mut v = [f32::NAN; COUNT];
    let mut chassis = None;
    let mut surfaces: [(String, u64); 4] = Default::default();
    if vehicle != 0 {
        let (physics_at, data_at) = locate(vehicle);
        if let Some(physics) = ptr_at(vehicle + physics_at) {
            // The car's own lock, not the speed-taper patch's compensated value.
            v[0] = taper_own_max(physics).unwrap_or_else(|| f32_at(physics + MAX_WHEEL_TURN));
            for (i, (_, off)) in PHYS_FIELDS.iter().enumerate() {
                v[PHYS_START + i] = f32_at(physics + off);
            }
            for w in 0..4 {
                let base = physics + WHEELS + w * WHEEL_SIZE;
                for (i, (_, off)) in WHEEL_FIELDS.iter().enumerate() {
                    v[WHEEL_START + w * WHEEL_FIELDS.len() + i] = f32_at(base + off);
                }
                surfaces[w] = surface(base);
            }
        }
        if let (Some(physics), Some(data)) =
            (ptr_at(vehicle + physics_at), ptr_at(vehicle + data_at))
        {
            let wheel = |w: usize, i: usize| v[WHEEL_START + w * WHEEL_FIELDS.len() + i];
            let yaw_rate = f32_at(data + DATA_YAW_RATE);
            let steer_deg = [wheel(0, 0), wheel(1, 0)];
            let contact = [0, 1, 2, 3].map(|w| wheel(w, 3));
            let spring_compression = [0, 1, 2, 3].map(|w| wheel(w, SPRING_COMPRESSION_FIELD));
            let damper_force = [0, 1, 2, 3].map(|w| wheel(w, DAMPER_FORCE_FIELD));
            let load = [0, 1, 2, 3].map(|w| wheel(w, LOAD_FIELD));
            let ground_speed =
                [0, 1, 2, 3].map(|w| [wheel(w, GROUND_ALONG_FIELD), wheel(w, GROUND_ACROSS_FIELD)]);
            let mass = f32_at(data + DATA_TOTAL_MASS);
            let positions = [0, 1, 2, 3].map(|w| vec3_at(physics + WHEELS + w * WHEEL_SIZE));
            // A failed read is NaN, never zero, so it can't pass for a motorcycle. The class
            // and the layout must agree: a car whose rear wheels read zero (physics not set up
            // yet on mount) would otherwise be measured as a bike.
            let two_wheels = positions[2..].iter().all(|p| *p == [0.0; 3]);
            if two_wheels == bike
                && yaw_rate.is_finite()
                && steer_deg.iter().all(|s| s.is_finite())
                && plausible(contact, load, mass, two_wheels)
            {
                let mut axles = AXLES.lock().unwrap_or_else(|e| e.into_inner());
                let speed = vec3_at(data + DATA_VELOCITY)
                    .iter()
                    .map(|x| x * x)
                    .sum::<f32>()
                    .sqrt();
                let com = vec3_at(data + DATA_POSITION);
                if let Some(found) = axle_distances(&positions, two_wheels, com) {
                    // Moving: only a first guess until the car has stopped once. Near
                    // standstill: take it, then average further readings in.
                    axles.distances = match (axles.distances, speed < AXLE_SPEED, axles.settled) {
                        (None, _, _) | (Some(_), true, false) => Some(found),
                        (Some((f, r)), true, true) => {
                            Some((f + (found.0 - f) * 0.05, r + (found.1 - r) * 0.05))
                        }
                        (Some(held), false, _) => Some(held),
                    };
                    axles.settled |= speed < AXLE_SPEED;
                }
                v[5] = yaw_rate;
                if let Some((front, rear)) = axles.distances {
                    (v[6], v[7]) = (front, rear);
                }
                let setups = [0, 1, 2, 3].map(|w| {
                    if two_wheels && w >= 2 {
                        (0.0, 0.0)
                    } else {
                        wheel_setup(physics, w)
                    }
                });
                chassis = Some(Chassis {
                    yaw_rate,
                    steer_deg,
                    contact: contact.map(|c| c > 0.0),
                    damper_force,
                    ground_speed,
                    load,
                    wheel_speed: [0, 1, 2, 3]
                        .map(|w| f32_at(physics + WHEELS + w * WHEEL_SIZE + WHEEL_SPEED)),
                    velocity: vec3_at(data + DATA_VELOCITY),
                    spring_compression: spring_compression
                        .map(|c| if c.is_finite() { c.max(0.0) } else { 0.0 }),
                    suspension_travel: setups.map(|(_, travel)| travel),
                    tire_radius: setups.map(|(radius, _)| radius),
                    position: com.map(|c| if c.is_finite() { c } else { 0.0 }),
                    axles: axles.distances,
                    two_wheels,
                    mass,
                });
            }
        }
        if let Some(data) = ptr_at(vehicle + data_at) {
            let mut b = [0u8; 8];
            v[1] = if read(data + DATA_VEHICLE, &mut b) && usize::from_le_bytes(b) == vehicle {
                1.0
            } else {
                0.0
            };
            v[2] = f32_at(data + DATA_TOTAL_MASS);
            v[3] = f32_at(data + DATA_CHASSIS_MASS);
            let [x, y, z] = [0, 4, 8].map(|o| f32_at(data + DATA_VELOCITY + o));
            v[4] = (x * x + y * y + z * z).sqrt();
        }
    }
    for (slot, x) in VALUES.iter().zip(v) {
        slot.store(x);
    }
    *SURFACES.lock().unwrap_or_else(|e| e.into_inner()) = surfaces;
    *CHASSIS.lock().unwrap_or_else(|e| e.into_inner()) = chassis;
}

/// The surface under a wheel block: its name (or the hash in hex if the name pool doesn't
/// know it) and its hash.
fn surface(block: usize) -> (String, u64) {
    let mut b = [0u8; 8];
    if !read(block + SURFACE, &mut b) {
        return (String::new(), 0);
    }
    let hash = u64::from_le_bytes(b);
    if hash == 0 {
        return (String::new(), 0);
    }
    let name = CName::from(hash).as_str();
    let name = if name.is_empty() || name == "None" {
        format!("{hash:#x}")
    } else {
        name.to_string()
    };
    (name, hash)
}

/// Wheel `w`'s surface name ("" if unknown), for recordings.
pub fn surface_name(w: usize) -> String {
    SURFACES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(w)
        .map(|(name, _)| name.clone())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{
        COUNT, DAMPER_FORCE_FIELD, GROUND_ACROSS_FIELD, GROUND_ALONG_FIELD, LOAD_FIELD,
        SPRING_COMPRESSION_FIELD, WHEEL_FIELDS, axle_distances, plausible, schema,
    };
    use dryverpunk_core::car::Chassis;

    #[test]
    fn phys_stream_has_every_value_and_each_surface() {
        let s = schema();
        assert_eq!(s.channels.len(), COUNT + 4);
        assert_eq!(s.channels[COUNT].name, "w0 surface");
        let mut names: Vec<_> = s.channels.iter().map(|c| c.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), COUNT + 4, "duplicate names");
    }

    fn chassis(steer_deg: [f32; 2], contact: [bool; 4], two_wheels: bool) -> Chassis {
        Chassis {
            yaw_rate: 0.0,
            steer_deg,
            contact,
            damper_force: [0.0; 4],
            ground_speed: [[0.0; 2]; 4],
            load: [0.0; 4],
            wheel_speed: [0.0; 4],
            velocity: [0.0; 3],
            spring_compression: [0.0; 4],
            suspension_travel: [0.0; 4],
            tire_radius: [0.0; 4],
            position: [0.0; 3],
            axles: None,
            two_wheels,
            mass: 1500.0,
        }
    }

    #[test]
    fn motorcycle_front_is_wheel_zero() {
        // A car averages both front wheels; a motorcycle's wheel 1 is the rear (steer 0).
        let car = chassis([20.0, 10.0], [true; 4], false);
        assert!((car.road_wheel() + 15f32.to_radians()).abs() < 1e-6);
        let bike = chassis([20.0, 0.0], [true, true, false, false], true);
        assert!((bike.road_wheel() + 20f32.to_radians()).abs() < 1e-6);
        // A wheelie: the front is off with the rear down.
        assert!(chassis([0.0; 2], [false, true, false, false], true).front_off());
        assert!(!chassis([0.0; 2], [false, true, true, true], false).front_off());
        assert!(chassis([0.0; 2], [false, false, true, true], false).front_off());
    }

    #[test]
    fn axles_from_two_or_four_wheels() {
        // Along x: car axles at 3.0 and 0.0 with the center of mass at 1.2.
        let car = [
            [3.0, 0.9, 0.0],
            [3.0, -0.9, 0.0],
            [0.0, -0.9, 0.0],
            [0.0, 0.9, 0.0],
        ];
        let (f, r) = axle_distances(&car, false, [1.2, 0.0, 0.0]).unwrap();
        assert!((f - 1.8).abs() < 1e-5 && (r - 1.2).abs() < 1e-5);
        // Motorcycle: front wheel at 1.7, rear at 0, wheels 2 and 3 zero.
        let bike = [[1.7, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0; 3], [0.0; 3]];
        let (f, r) = axle_distances(&bike, true, [0.8, 0.0, 0.0]).unwrap();
        assert!((f - 0.9).abs() < 1e-5 && (r - 0.8).abs() < 1e-5);
        // A 1.3 m sport bike passes; the same length on a car doesn't.
        let short = [[1.3, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0; 3], [0.0; 3]];
        assert!(axle_distances(&short, true, [0.6, 0.0, 0.0]).is_some());
        let short_car = [
            [1.3, 0.9, 0.0],
            [1.3, -0.9, 0.0],
            [0.0, -0.9, 0.0],
            [0.0, 0.9, 0.0],
        ];
        assert!(axle_distances(&short_car, false, [0.6, 0.0, 0.0]).is_none());
    }

    #[test]
    fn ground_speed_field_indices() {
        assert_eq!(WHEEL_FIELDS[GROUND_ALONG_FIELD].1, 0xF4);
        assert_eq!(WHEEL_FIELDS[GROUND_ACROSS_FIELD].1, 0xF8);
    }

    #[test]
    fn load_field_index() {
        assert_eq!(WHEEL_FIELDS[LOAD_FIELD].0, "load");
        assert_eq!(
            WHEEL_FIELDS[SPRING_COMPRESSION_FIELD].0,
            "springCompression"
        );
        assert_eq!(WHEEL_FIELDS[DAMPER_FORCE_FIELD].0, "dampedSpringForce");
    }

    #[test]
    fn chassis_plausibility() {
        // 1,930 kg: m·g about 18,900 N.
        let parked = [4_700.0; 4];
        assert!(plausible([1.0; 4], parked, 1930.0, false));
        // Rough ground: fractional contact, real loads.
        assert!(plausible([0.88, 0.94, 0.88, 0.79], parked, 1930.0, false));
        // In the air: no contact, no load.
        assert!(plausible([0.0; 4], [0.0; 4], 1930.0, false));
        // Another layout: tiny floats as contact and load.
        assert!(!plausible([1e-30; 4], [1e-20; 4], 1930.0, false));
        // Downforce at speed: the sum over the car's weight (1.4 m·g), each wheel under it.
        assert!(plausible([1.0; 4], [6_600.0; 4], 1930.0, false));
        // One wheel over the car's weight, negative or NaN.
        assert!(!plausible(
            [1.0; 4],
            [20_000.0, 4_700.0, 4_700.0, 4_700.0],
            1930.0,
            false
        ));
        assert!(!plausible(
            [1.0; 4],
            [-5.0, 4_700.0, 4_700.0, 4_700.0],
            1930.0,
            false
        ));
        assert!(!plausible([1.0; 4], [f32::NAN; 4], 1930.0, false));
        assert!(!plausible([1.0; 4], parked, f32::NAN, false));
        // Contact out of range: over 1 on a car, over 1.5 on anything.
        assert!(!plausible([1.13, 1.0, 1.0, 1.0], parked, 1930.0, false));
        assert!(!plausible([1.6, 1.0, 0.0, 0.0], parked, 1930.0, true));
        // A motorcycle (380 kg, m·g about 3,730 N): two wheels, contact over 1, wheels 2 and 3
        // zero.
        let bike_load = [1_550.0, 1_950.0, 0.0, 0.0];
        assert!(plausible([1.13, 0.98, 0.0, 0.0], bike_load, 380.0, true));
    }
}
