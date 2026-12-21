//! The player car's fixed values, read once per car from the engine's copies of its TweakDB
//! records (docs/internals/memory-layout.md).

use std::sync::Mutex;

use dryverpunk_logic::car::{EngineSpec, GearSpec, Layout, PerWheel, Spec, WheelSpec};
use red4ext_rs::PluginOps;
use serde::Serialize;

use crate::Dryverpunk;
use crate::log::info;

use super::mem::{f32_at, ptr_at, u8_at};
use super::offsets::{
    DATA_CHASSIS_MASS, DATA_TOTAL_MASS, ENGINE, ENGINE_FLYWHEEL, ENGINE_MAX_TORQUE, ENGINE_VEHICLE,
    SETUP_COMP_LEN, SETUP_DROOP, SETUP_FRICTION_LATERAL, SETUP_FRICTION_LONGITUDINAL,
    SETUP_IS_DRIVE, SETUP_IS_HANDBRAKE, SETUP_MASS, SETUP_MAX_BRAKE_TORQUE, SETUP_REBOUND_DAMPING,
    SETUP_RIM_RADIUS, SETUP_ROLLING_RESISTANCE, SETUP_SPRING_DAMPING, SETUP_SPRING_STIFFNESS,
    SETUP_SWAYBAR_STIFFNESS, SETUP_TIRE_RADIUS, SETUP_TIRE_WIDTH, SETUP_TOTAL_TRAVEL, SHIFT_TIME,
    TRANSMISSION, WHEEL_SETUP_SIZE, WHEEL_SETUPS,
};
use super::{engine, transmission};

/// A recording's `car` section.
#[derive(Serialize)]
pub struct CarMeta {
    pub name: String,
    /// The TweakDB record.
    pub record: String,
    pub layout: Layout,
    pub axles_m: Option<(f32, f32)>,
    /// `None` when it wasn't read by the time the metadata was due.
    pub spec: Option<Spec>,
}

/// The current car's spec, with the vehicle it was read from.
static SPEC: Mutex<Option<(usize, Spec)>> = Mutex::new(None);

/// The spec of the car being driven, once read.
pub fn spec() -> Option<Spec> {
    lock().as_ref().map(|(_, spec)| spec.clone())
}

fn lock() -> std::sync::MutexGuard<'static, Option<(usize, Spec)>> {
    SPEC.lock().unwrap_or_else(|e| e.into_inner())
}

/// No car.
pub fn clear() {
    *lock() = None;
}

/// Each tick, from `wheel_phys` once the physics are readable: reads the spec of a car not
/// read yet.
pub fn update(vehicle: usize, physics: usize, data: usize, wheels: usize, max_wheel_turn: f32) {
    let mut held = lock();
    if held.as_ref().is_some_and(|(v, _)| *v == vehicle) {
        return;
    }
    // Retried next tick until the engine and gears are readable.
    if let Some(spec) = read(vehicle, physics, data, wheels, max_wheel_turn) {
        info!(Dryverpunk::env(), "car spec: {spec:#?}");
        *held = Some((vehicle, spec));
    }
}

fn read(
    vehicle: usize,
    physics: usize,
    data: usize,
    wheels: usize,
    max_wheel_turn: f32,
) -> Option<Spec> {
    let gearbox = transmission::read_state(vehicle)?;
    let gears = (0..gearbox.min_speeds().len())
        .map(|i| GearSpec {
            min_speed_m_s: gearbox.min_speeds()[i],
            max_speed_m_s: gearbox.max_speeds()[i],
            min_rpm: gearbox.min_rpms()[i],
            max_rpm: gearbox.max_rpms()[i],
            torque_multiplier: gearbox.torque_muls()[i],
        })
        .collect();

    Some(Spec {
        mass_kg: positive(f32_at(data + DATA_TOTAL_MASS)),
        chassis_mass_kg: positive(f32_at(data + DATA_CHASSIS_MASS)),
        max_wheel_turn_deg: positive(max_wheel_turn),
        engine: read_engine(vehicle)?,
        gears,
        wheels: PerWheel(std::array::from_fn(|w| {
            if w < wheels {
                read_wheel(physics, w)
            } else {
                WheelSpec::default()
            }
        })),
    })
}

fn read_engine(vehicle: usize) -> Option<EngineSpec> {
    let (idle_rpm, max_rpm) = engine::read(vehicle)?.range();
    let base = ptr_at(vehicle + ENGINE)?;
    (ptr_at(base + ENGINE_VEHICLE) == Some(vehicle)).then_some(())?;
    let shift_time_s =
        ptr_at(vehicle + TRANSMISSION).map_or(0.0, |t| positive(f32_at(t + SHIFT_TIME)));
    Some(EngineSpec {
        idle_rpm,
        max_rpm,
        max_torque_nm: positive(f32_at(base + ENGINE_MAX_TORQUE)),
        flywheel_inertia: positive(f32_at(base + ENGINE_FLYWHEEL)),
        shift_time_s,
    })
}

fn read_wheel(physics: usize, w: usize) -> WheelSpec {
    let base = physics + WHEEL_SETUPS + w * WHEEL_SETUP_SIZE;
    let at = |offset| positive(f32_at(base + offset));
    let travel = match at(SETUP_TOTAL_TRAVEL) {
        t if (0.05..=2.0).contains(&t) => t,
        _ => match at(SETUP_DROOP) + at(SETUP_COMP_LEN) {
            sum if (0.05..=2.0).contains(&sum) => sum,
            _ => 0.0,
        },
    };
    let radius = at(SETUP_TIRE_RADIUS);
    WheelSpec {
        driven: u8_at(base + SETUP_IS_DRIVE) == Some(1),
        handbrake: u8_at(base + SETUP_IS_HANDBRAKE) == Some(1),
        tire_radius_m: if (0.1..=1.5).contains(&radius) {
            radius
        } else {
            0.0
        },
        rim_radius_m: at(SETUP_RIM_RADIUS),
        tire_width_m: at(SETUP_TIRE_WIDTH),
        suspension_travel_m: travel,
        mass_kg: at(SETUP_MASS),
        rolling_resistance: at(SETUP_ROLLING_RESISTANCE),
        friction_longitudinal: at(SETUP_FRICTION_LONGITUDINAL),
        friction_lateral: at(SETUP_FRICTION_LATERAL),
        max_brake_torque_nm: at(SETUP_MAX_BRAKE_TORQUE),
        spring_stiffness: at(SETUP_SPRING_STIFFNESS),
        spring_damping: at(SETUP_SPRING_DAMPING),
        rebound_damping: at(SETUP_REBOUND_DAMPING),
        swaybar_stiffness: at(SETUP_SWAYBAR_STIFFNESS),
    }
}

/// A finite non-negative reading, else 0.
fn positive(value: f32) -> f32 {
    if value.is_finite() && value >= 0.0 {
        value
    } else {
        0.0
    }
}
