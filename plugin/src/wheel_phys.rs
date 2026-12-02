//! Car physics readout (docs/tasks/10-wheel-physics.md; offsets in docs/internals/memory-layout.md): the game's per-wheel runtime data
//! and the rigid body, read from memory each tick for the CET CSV.
//!
//! Layout from the RED4ext SDK fork used by Let There Be Flight (jackhumbert, MIT, commit
//! 21efd42, said to match game 2.5): `vehicle::BaseObject` holds `physics` at `+0x2D0` (a
//! `vehicle::WheeledPhysics` for cars) and `physicsData` at `+0x2D8` (`vehicle::PhysicsData`,
//! the rigid body). Checked on 2.5 (2026-11-26, find and memory scan
//! `memscan-1795714431`; docs/internals/memory-layout.md):
//!
//! - `WheeledPhysics`: `maxWheelTurnDeg` at `+0xC50` (fork `+0xC10`); the commanded steering
//!   angle and input at `+0xF4`/`+0xF8` and again at `+0xE40`/`+0xE44`, with the inner and outer
//!   front wheel angles at `+0xE38`/`+0xE3C`.
//! - Four wheel blocks (`physicsVehiclePhysicsInsert2`) from `+0x5E0` as in the fork, but
//!   `0x190` bytes each (fork `0x188`): each holds the rigid body pointer at `+0x40`, found
//!   at `0x620`, `0x7B0`, `0x940`, `0xAD0`, and the surface at `+0xA0`, both as in the fork;
//!   fields from somewhere after `+0xA8` sit 8 bytes later than the fork's.
//!   The steering angle (+0x104, degrees, left positive) is confirmed; w0 is front left, w1
//!   front right (the inside wheel turns more). The rest are the fork's names moved by 8,
//!   checked only by their ranges.
//! - The rigid body's back-pointer and masses (Kineticle, and here).
//!
//! Reads go through `ReadProcessMemory` (memscan.rs), so a wrong pointer fails the read
//! instead of crashing; the values are then NaN. The physics runs on its own threads, so a
//! value can be a step old or torn.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use red4ext_rs::PluginOps;
use red4ext_rs::log::{info, warn};
use red4ext_rs::types::CName;

use crate::Dryverpunk;
use crate::memscan::{looks_like_pointer, read};

/// Where the rigid body pointer is on 2.5; `locate` checks it and searches when it's wrong.
const PHYSICS_DATA: usize = 0x2D8;
/// The wheeled physics pointer sits just before the rigid body's: `+0x2C8`/`+0x2D0` on 2.31
/// (Direct Wheel's fallbacks), `+0x2D0`/`+0x2D8` on 2.5.
const PHYSICS_BEFORE_DATA: usize = 8;
/// Where `locate` searches the vehicle for the rigid body pointer, as Direct Wheel's probe
/// does (`rtti_offsets.cpp`, MIT; docs/references/direct-wheel-comparison.md).
const SEARCH: std::ops::Range<usize> = 0x200..0x400;
/// While nothing is found (physics not set up yet on mount, or the layout moved), search
/// again only every this many ticks.
const SEARCH_EVERY: u32 = 60;
/// In `WheeledPhysics` (2.5).
const MAX_WHEEL_TURN: usize = 0xC50;
const WHEELS: usize = 0x5E0;
const WHEEL_SIZE: usize = 0x190;
/// In `PhysicsData`.
const DATA_VELOCITY: usize = 0x18;
/// Angular velocity z (rad/s, counter-clockwise from above): the yaw rate. The fork's angular
/// velocity is at `+0x24`; z checked on 2.5 against the heading of the wheel positions (corr
/// 0.97 and 0.99, ratio 1.0, two cars).
const DATA_YAW_RATE: usize = 0x2C;
/// The body's world position (the center of mass): between the axles at car 1's front load
/// share (0.461) in its memory scan.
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

/// Per-wheel floats: (name, offset in the 2.5 wheel block), named from two recordings
/// (2026-11-26; docs/internals/memory-layout.md#wheel-runtime-data). `steerAngle`, `load` and
/// `contact` are clear; the names with `?` fit their behavior but aren't proven. The `u..`
/// ones are still unknown or constant.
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
    ("uF8", 0xF8),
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

/// Index of `dampedSpringForce` in `WHEEL_FIELDS`.
const DAMPER_FORCE_FIELD: usize = 9;
/// Index of `load` in `WHEEL_FIELDS`.
const LOAD_FIELD: usize = 2;

/// Highest wheel contact a plausible motorcycle read may have: the Arch read up to 1.13 on 7%
/// of ticks (`telemetry-20261127-164155.csv`). Cars stay within 0..1.
const BIKE_CONTACT_MAX: f32 = 1.5;

/// Whether a chassis read looks like a car's or a motorcycle's wheel data (2.5 layout): each
/// contact 0..1, or 0..[`BIKE_CONTACT_MAX`] on two wheels (a fraction on rough ground, so it
/// can't check the layout alone), each load finite and not negative, the loads summing to at
/// most `1.1` m·g (cars never exceeded 1.00 in 14 recordings, the Arch motorcycle 1.04), and
/// with any wheel touching at least `0.05` m·g (lowest seen about 0.2). Rejects other layouts
/// (a stale pointer) whose small floats would otherwise read as wheels on the ground. A
/// motorcycle passes: its wheels 2 and 3 read all zeros.
fn plausible(contact: [f32; 4], load: [f32; 4], mass: f32, two_wheels: bool) -> bool {
    let weight = mass * 9.81;
    let total: f32 = load.iter().sum();
    let contact_max = if two_wheels { BIKE_CONTACT_MAX } else { 1.0 };
    mass > 0.0
        && contact.iter().all(|c| (0.0..=contact_max).contains(c))
        && load.iter().all(|l| l.is_finite() && *l >= 0.0)
        && total <= 1.1 * weight
        && (contact.iter().all(|c| *c == 0.0) || total >= 0.05 * weight)
}

/// The wheel's surface (`physMaterial`, a CName hash) in the wheel block, at the fork's
/// offset (the 2.5 shift starts after it): in the Delamain's scan it took 4-6 values per
/// wheel and changed about 25 times in 46 s, while `+0xA8` stayed 0. An unknown hash looks
/// up as "" (the SDK's `CNamePool::Get` never returns null).
const SURFACE: usize = 0xA0;

/// The car state the FFB uses, read straight from the engine (task 10). Wheels: 0 front
/// left, 1 front right, 2 rear right, 3 rear left; on a motorcycle 0 front and 1 rear, with
/// 2 and 3 all zeros (docs/internals/memory-layout.md#motorcycles).
#[derive(Clone, Copy, Debug)]
pub struct Chassis {
    /// Yaw rate, rad/s, counter-clockwise from above (left turn positive).
    pub yaw_rate: f32,
    /// Front wheels' steering angles, degrees, left positive.
    pub steer_deg: [f32; 2],
    /// Each wheel touching the ground (contact above 0; the engine's value is a fraction, 0..1,
    /// below 1 on rough ground).
    pub contact: [bool; 4],
    /// Each wheel's damped spring force, N (`dampedSpringForce`): its fast part is the road's
    /// bumps and texture (docs/tasks/08-ffb/08.5-road-suspension.md).
    pub damper_force: [f32; 4],
    /// Center of mass to the front and rear axle, m (`None` until the wheel positions have
    /// been readable).
    pub axles: Option<(f32, f32)>,
    /// Two wheels (a motorcycle): wheels 2 and 3 sit at exactly (0, 0, 0).
    pub two_wheels: bool,
    /// The rigid body's total mass, kg (docs/internals/memory-layout.md#rigid-body).
    pub mass: f32,
}

impl Chassis {
    /// No wheel on the ground.
    pub fn airborne(&self) -> bool {
        self.contact.iter().all(|c| !c)
    }

    /// The front wheels: 0 and 1 on a car, 0 on a motorcycle.
    pub fn front_wheels(&self) -> &'static [usize] {
        if self.two_wheels { &[0] } else { &[0, 1] }
    }

    /// No front wheel on the ground.
    pub fn front_off(&self) -> bool {
        self.front_wheels().iter().all(|&w| !self.contact[w])
    }

    /// Mean front road-wheel angle, rad, right positive (the FFB's convention).
    pub fn road_wheel(&self) -> f32 {
        let front = self.front_wheels();
        -front
            .iter()
            .map(|&w| self.steer_deg[w])
            .sum::<f32>()
            .to_radians()
            / front.len() as f32
    }
}

/// This tick's chassis (`None` when not driving or unreadable), and the axle distances held
/// for the current car. The wheel positions and the body position aren't updated at the same
/// moment, so moving they disagree by up to about 0.2 m along the car (2026-11-26 drive:
/// front 1.29-1.72 m on the Delamain); the distances are taken near standstill and held.
/// Wheel positions also go to infinity while a wheel is in the air.
static CHASSIS: Mutex<Option<Chassis>> = Mutex::new(None);
static AXLES: Mutex<Option<(f32, f32)>> = Mutex::new(None);
/// Whether `AXLES` has been measured near standstill for this car.
static AXLES_SETTLED: Mutex<bool> = Mutex::new(false);
/// The vehicle `AXLES` was measured on; another one (or none) clears them.
static AXLES_VEHICLE: AtomicUsize = AtomicUsize::new(0);
/// Speed (m/s) under which the axle distances are measured.
const AXLE_SPEED: f32 = 0.5;

/// This tick's chassis state from the engine, for the FFB.
pub fn chassis() -> Option<Chassis> {
    *CHASSIS.lock().unwrap_or_else(|e| e.into_inner())
}

fn vec3_at(addr: usize) -> [f32; 3] {
    [0, 4, 8].map(|o| f32_at(addr + o))
}

/// Center of mass to the front and rear axle, from the wheel positions (four, or a
/// motorcycle's two: the Arch's wheelbase reads 1.70 m) and the body's position, if they make
/// sense.
fn axle_distances(p: &[[f32; 3]; 4], two_wheels: bool, com: [f32; 3]) -> Option<(f32, f32)> {
    let mid = |a: [f32; 3], b: [f32; 3]| [0, 1, 2].map(|i| (a[i] + b[i]) / 2.0);
    // Motorcycles get a lower floor: the Arch is 1.70 m, sport bikes are shorter.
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

static VALUES: [AtomicU32; COUNT] = [const { AtomicU32::new(0x7FC0_0000) }; COUNT];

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

fn f32_at(addr: usize) -> f32 {
    let mut b = [0u8; 4];
    if read(addr, &mut b) {
        f32::from_le_bytes(b)
    } else {
        f32::NAN
    }
}

fn ptr_at(addr: usize) -> Option<usize> {
    let mut b = [0u8; 8];
    let p = usize::from_le_bytes(read(addr, &mut b).then_some(b)?);
    looks_like_pointer(p).then_some(p)
}

/// The column names, comma-separated, each prefixed "phys ", in `value` index order.
pub fn names() -> String {
    let mut out: Vec<String> = CAR_FIELDS.iter().map(|n| format!("phys {n}")).collect();
    out.extend(PHYS_FIELDS.iter().map(|(n, _)| format!("phys {n}")));
    for w in 0..4 {
        out.extend(WHEEL_FIELDS.iter().map(|(n, _)| format!("phys w{w} {n}")));
    }
    out.join(",")
}

pub fn value(index: usize) -> f32 {
    VALUES
        .get(index)
        .map_or(f32::NAN, |v| f32::from_bits(v.load(Ordering::Relaxed)))
}

/// Read everything for `vehicle` (0 = not driving: all NaN); `bike` is the class check
/// (`vehicle_input::bike`). Returns `maxWheelTurnDeg` for the overlay.
pub fn update(vehicle: usize, bike: bool) -> f32 {
    if AXLES_VEHICLE.swap(vehicle, Ordering::Relaxed) != vehicle {
        // Another vehicle may have different axles.
        *AXLES.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *AXLES_SETTLED.lock().unwrap_or_else(|e| e.into_inner()) = false;
    }
    let mut v = [f32::NAN; COUNT];
    let mut chassis = None;
    let mut surfaces: [(String, u64); 4] = Default::default();
    if vehicle != 0 {
        let (physics_at, data_at) = locate(vehicle);
        if let Some(physics) = ptr_at(vehicle + physics_at) {
            v[0] = f32_at(physics + MAX_WHEEL_TURN);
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
            let damper_force = [0, 1, 2, 3].map(|w| wheel(w, DAMPER_FORCE_FIELD));
            let load = [0, 1, 2, 3].map(|w| wheel(w, LOAD_FIELD));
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
                let mut axles_settled = AXLES_SETTLED.lock().unwrap_or_else(|e| e.into_inner());
                let speed = vec3_at(data + DATA_VELOCITY)
                    .iter()
                    .map(|x| x * x)
                    .sum::<f32>()
                    .sqrt();
                if let Some(found) =
                    axle_distances(&positions, two_wheels, vec3_at(data + DATA_POSITION))
                {
                    // Moving: only a first guess until the car has stopped once. Near
                    // standstill: take it, then average further readings in.
                    *axles = match (*axles, speed < AXLE_SPEED, *axles_settled) {
                        (None, _, _) | (Some(_), true, false) => Some(found),
                        (Some((f, r)), true, true) => {
                            Some((f + (found.0 - f) * 0.05, r + (found.1 - r) * 0.05))
                        }
                        (Some(held), false, _) => Some(held),
                    };
                    *axles_settled |= speed < AXLE_SPEED;
                }
                v[5] = yaw_rate;
                if let Some((front, rear)) = *axles {
                    (v[6], v[7]) = (front, rear);
                }
                chassis = Some(Chassis {
                    yaw_rate,
                    steer_deg,
                    contact: contact.map(|c| c > 0.0),
                    damper_force,
                    axles: *axles,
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
        slot.store(x.to_bits(), Ordering::Relaxed);
    }
    *SURFACES.lock().unwrap_or_else(|e| e.into_inner()) = surfaces;
    *CHASSIS.lock().unwrap_or_else(|e| e.into_inner()) = chassis;
    v[0]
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

/// Wheel `w`'s surface name ("" if unknown), for the CSV.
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
    use super::{Chassis, LOAD_FIELD, WHEEL_FIELDS, axle_distances, plausible};

    fn chassis(steer_deg: [f32; 2], contact: [bool; 4], two_wheels: bool) -> Chassis {
        Chassis {
            yaw_rate: 0.0,
            steer_deg,
            contact,
            damper_force: [0.0; 4],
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
    fn load_field_index() {
        assert_eq!(WHEEL_FIELDS[LOAD_FIELD].0, "load");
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
        // Loads far over the car's weight, negative or NaN.
        assert!(!plausible([1.0; 4], [50_000.0; 4], 1930.0, false));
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
