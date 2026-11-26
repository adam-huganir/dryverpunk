//! Car physics readout (docs/tasks/10-wheel-physics.md): the game's per-wheel runtime data
//! and the rigid body, read from memory each tick for the CET CSV.
//!
//! Layout from the RED4ext SDK fork used by Let There Be Flight (jackhumbert, MIT, commit
//! 21efd42, said to match game 2.5): `vehicle::BaseObject` holds `physics` at `+0x2D0` (a
//! `vehicle::WheeledPhysics` for cars) and `physicsData` at `+0x2D8` (`vehicle::PhysicsData`,
//! the rigid body). `WheeledPhysics` holds the drive model's parameters (`maxWheelTurnDeg` at
//! `+0xC10`) and four wheel blocks (`physicsVehiclePhysicsInsert2`, the wheel's runtime data)
//! at `+0x5E0`, `0x188` bytes each. Only the rigid body's back-pointer and masses are
//! confirmed on 2.5 (by Kineticle); the rest is checked here: `maxWheelTurnDeg` must match
//! the TweakDB value CET reads.
//!
//! Reads go through `ReadProcessMemory` (memscan.rs), so a wrong pointer fails the read
//! instead of crashing; the values are then NaN. The physics runs on its own threads, so a
//! value can be a step old or torn. Wheel order (front left first?) is unconfirmed.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::memscan::{looks_like_pointer, read};

const PHYSICS: usize = 0x2D0;
const PHYSICS_DATA: usize = 0x2D8;
/// In `WheeledPhysics`.
const MAX_WHEEL_TURN: usize = 0xC10;
const WHEELS: usize = 0x5E0;
const WHEEL_SIZE: usize = 0x188;
/// In `PhysicsData`.
const DATA_VELOCITY: usize = 0x18;
const DATA_VEHICLE: usize = 0x180;
const DATA_TOTAL_MASS: usize = 0x1BC;
const DATA_CHASSIS_MASS: usize = 0x1C0;

/// Per-wheel floats: (name, offset in the wheel block). Named ones are the SDK's names; the
/// `u..` ones are unnamed floats the SDK marks "related to torque?" or leaves blank, kept to
/// look for wheel spin speed or slip (wheelspin and lock-up, task 08.7).
const WHEEL_FIELDS: [(&str, usize); 23] = [
    ("turnAngle", 0xF8),
    ("visualDisplacement", 0x114),
    ("springCompression", 0x118),
    ("swaybarDisplacement", 0x11C),
    ("dampedSpringForce", 0x120),
    ("relatedToInAir", 0xB4),
    ("groundTime", 0x12C),
    ("uF0", 0xF0),
    ("uF4", 0xF4),
    ("uFC", 0xFC),
    ("u124", 0x124),
    ("u128", 0x128),
    ("u15C", 0x15C),
    ("u160", 0x160),
    ("u164", 0x164),
    ("u168", 0x168),
    ("u16C", 0x16C),
    ("u170", 0x170),
    ("u174", 0x174),
    ("u178", 0x178),
    ("u17C", 0x17C),
    ("u180", 0x180),
    ("u184", 0x184),
];

/// Car-level values before the wheels.
const CAR_FIELDS: [&str; 5] = [
    "maxWheelTurnDeg",
    "data backptr ok",
    "total mass",
    "chassis mass",
    "data |v|",
];
const COUNT: usize = CAR_FIELDS.len() + 4 * WHEEL_FIELDS.len();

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
            for w in 0..4 {
                let base = physics + WHEELS + w * WHEEL_SIZE;
                for (i, (_, off)) in WHEEL_FIELDS.iter().enumerate() {
                    v[CAR_FIELDS.len() + w * WHEEL_FIELDS.len() + i] = f32_at(base + off);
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
        "phys: maxWheelTurnDeg {mem:.2} vs TweakDB {} {check}  |  body back-pointer {}  mass {:.0} kg  |v| {:.1}  |  w0 turn {:.3} spring {:.3}",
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
        value(5),
        value(5 + 2),
    )
}
