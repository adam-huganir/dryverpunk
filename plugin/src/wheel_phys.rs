//! Car physics readout (docs/tasks/10-wheel-physics.md; offsets in docs/memory-layout.md): the game's per-wheel runtime data
//! and the rigid body, read from memory each tick for the CET CSV.
//!
//! Layout from the RED4ext SDK fork used by Let There Be Flight (jackhumbert, MIT, commit
//! 21efd42, said to match game 2.5): `vehicle::BaseObject` holds `physics` at `+0x2D0` (a
//! `vehicle::WheeledPhysics` for cars) and `physicsData` at `+0x2D8` (`vehicle::PhysicsData`,
//! the rigid body). Checked on 2.5 (2026-11-26, find and memory scan
//! `memscan-1795714431`; docs/memory-layout.md):
//!
//! - `WheeledPhysics`: `maxWheelTurnDeg` at `+0xC50` (fork `+0xC10`); the commanded steering
//!   angle and input at `+0xF4`/`+0xF8` and again at `+0xE40`/`+0xE44`, with the inner and outer
//!   front wheel angles at `+0xE38`/`+0xE3C`.
//! - Four wheel blocks (`physicsVehiclePhysicsInsert2`) from `+0x5E0` as in the fork, but
//!   `0x190` bytes each (fork `0x188`): each holds the rigid body pointer at `+0x40`, found
//!   at `0x620`, `0x7B0`, `0x940`, `0xAD0`. Fields after it sit 8 bytes later than the fork's.
//!   The steering angle (+0x104, degrees, left positive) is confirmed; w0 is front left, w1
//!   front right (the inside wheel turns more). The rest are the fork's names moved by 8,
//!   checked only by their ranges.
//! - The rigid body's back-pointer and masses (Kineticle, and here).
//!
//! Reads go through `ReadProcessMemory` (memscan.rs), so a wrong pointer fails the read
//! instead of crashing; the values are then NaN. The physics runs on its own threads, so a
//! value can be a step old or torn.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::memscan::{looks_like_pointer, read};

const PHYSICS: usize = 0x2D0;
const PHYSICS_DATA: usize = 0x2D8;
/// In `WheeledPhysics` (2.5).
const MAX_WHEEL_TURN: usize = 0xC50;
const WHEELS: usize = 0x5E0;
const WHEEL_SIZE: usize = 0x190;
/// In `PhysicsData`.
const DATA_VELOCITY: usize = 0x18;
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

/// Per-wheel floats: (name, offset in the 2.5 wheel block). `steerAngle` is confirmed; the
/// others are the fork's names at the fork's offset + 8, from their ranges in one recording.
/// The `u..` ones are unnamed in the fork (some "related to torque?"), kept to look for wheel
/// spin speed or slip (wheelspin and lock-up, task 08.7).
const WHEEL_FIELDS: [(&str, usize); 27] = [
    ("steerAngle", 0x104),
    ("rotation", 0x108),
    ("visualDisplacement", 0x11C),
    ("springCompression", 0x120),
    ("swaybarDisplacement", 0x124),
    ("dampedSpringForce", 0x128),
    ("relatedToInAir", 0xBC),
    ("groundTime", 0x134),
    ("uE8", 0xE8),
    ("uEC", 0xEC),
    ("uF0", 0xF0),
    ("uF4", 0xF4),
    ("uF8", 0xF8),
    ("uFC", 0xFC),
    ("u100", 0x100),
    ("u118", 0x118),
    ("u12C", 0x12C),
    ("u130", 0x130),
    ("u164", 0x164),
    ("u168", 0x168),
    ("u16C", 0x16C),
    ("u170", 0x170),
    ("u174", 0x174),
    ("u178", 0x178),
    ("u17C", 0x17C),
    ("u180", 0x180),
    ("u18C", 0x18C),
];

/// Car-level values before the wheels.
const CAR_FIELDS: [&str; 5] = [
    "maxWheelTurnDeg",
    "data backptr ok",
    "total mass",
    "chassis mass",
    "data |v|",
];
/// Index of the first steering value, then of the first wheel value.
const PHYS_START: usize = CAR_FIELDS.len();
const WHEEL_START: usize = PHYS_START + PHYS_FIELDS.len();
const COUNT: usize = WHEEL_START + 4 * WHEEL_FIELDS.len();

static VALUES: [AtomicU32; COUNT] = [const { AtomicU32::new(0x7FC0_0000) }; COUNT];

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

/// Read everything for `vehicle` (0 = not driving: all NaN). Returns `maxWheelTurnDeg` for the
/// overlay.
pub fn update(vehicle: usize) -> f32 {
    let mut v = [f32::NAN; COUNT];
    if vehicle != 0 {
        if let Some(physics) = ptr_at(vehicle + PHYSICS) {
            v[0] = f32_at(physics + MAX_WHEEL_TURN);
            for (i, (_, off)) in PHYS_FIELDS.iter().enumerate() {
                v[PHYS_START + i] = f32_at(physics + off);
            }
            for w in 0..4 {
                let base = physics + WHEELS + w * WHEEL_SIZE;
                for (i, (_, off)) in WHEEL_FIELDS.iter().enumerate() {
                    v[WHEEL_START + w * WHEEL_FIELDS.len() + i] = f32_at(base + off);
                }
            }
        }
        if let Some(data) = ptr_at(vehicle + PHYSICS_DATA) {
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
    v[0]
}

/// Overlay line: the `maxWheelTurnDeg` check against TweakDB and the rigid body check.
pub fn status(tweakdb_max_turn: Option<f32>) -> String {
    let mem = value(0);
    let check = match tweakdb_max_turn {
        _ if mem.is_nan() => "unreadable",
        None => "no TweakDB value yet",
        Some(t) if (t - mem).abs() < 0.01 => "MATCH",
        Some(_) => "MISMATCH",
    };
    format!(
        "phys: maxWheelTurnDeg {mem:.2} vs TweakDB {} {check}  |  body back-pointer {}  mass {:.0} kg  |v| {:.1}  |  front wheels {:+.1} {:+.1} deg  springs {:.3} {:.3}",
        tweakdb_max_turn.map_or("-".into(), |t| format!("{t:.2}")),
        if value(1).is_nan() {
            "-"
        } else if value(1) > 0.5 {
            "ok"
        } else {
            "WRONG"
        },
        value(2),
        value(4),
        value(WHEEL_START),
        value(WHEEL_START + WHEEL_FIELDS.len()),
        value(WHEEL_START + 3),
        value(WHEEL_START + WHEEL_FIELDS.len() + 3),
    )
}
