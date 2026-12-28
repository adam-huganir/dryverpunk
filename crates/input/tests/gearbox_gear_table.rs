//! The gear table against the old gearbox's formulas.

use dryverpunk_core::gearbox::{self as old, GearBands};
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_logic::car::{EngineSpec, GearSpec};

const NAN: f32 = f32::NAN;
const ENGINE: EngineSpec = EngineSpec {
    idle_rpm: 800.0,
    max_rpm: 8100.0,
    max_torque_nm: 0.0,
    flywheel_inertia: 0.0,
    shift_time_s: 0.0,
};
const RANGE: (f32, f32) = (ENGINE.idle_rpm, ENGINE.max_rpm);

// The Type-66 Avenger, then gears with values missing or out of order.
const MIN_SPEEDS: [f32; 11] = [
    0.0, 12.0, 21.0, 27.0, 32.0, 36.0, 39.0, 30.0, NAN, 10.0, 10.0,
];
const MAX_SPEEDS: [f32; 11] = [
    14.0, 22.0, 28.0, 33.0, 37.0, 40.0, 44.5, 20.0, 30.0, 30.0, NAN,
];
const MIN_RPMS: [f32; 11] = [
    4488.0, 4620.0, 4824.0, 5168.0, 5382.0, 5600.0, 5832.0, 3000.0, 3000.0, 3000.0, 3000.0,
];
const MAX_RPMS: [f32; 11] = [
    6600.0, 6600.0, 6700.0, 6800.0, 6900.0, 7000.0, 8100.0, 8000.0, 8000.0, NAN, 8000.0,
];

fn car() -> Car {
    let mut car = Car::default();
    car.engine.spec = ENGINE;
    car.drivetrain.gearbox.gears = (0..MIN_SPEEDS.len())
        .map(|i| GearSpec {
            min_speed_m_s: MIN_SPEEDS[i],
            max_speed_m_s: MAX_SPEEDS[i],
            min_rpm: MIN_RPMS[i],
            max_rpm: MAX_RPMS[i],
            torque_multiplier: 1.0,
        })
        .collect();
    car
}

fn nearly_equal(new: Option<f32>, old: Option<f32>) -> bool {
    match (new, old) {
        (Some(new), Some(old)) => (new - old).abs() <= 1e-3 * old.abs().max(1.0),
        (new, old) => new.is_none() && old.is_none(),
    }
}

#[test]
fn matches_the_old_formulas() {
    let car = car();
    let gearbox = car.gearbox();
    let bands = GearBands {
        min_speeds: &MIN_SPEEDS,
        max_speeds: &MAX_SPEEDS,
        min_rpms: &MIN_RPMS,
        max_rpms: &MAX_RPMS,
    };
    assert_eq!(gearbox.top_gear(), 11);
    for gear in 0..=12 {
        let old_gear = i32::from(gear);
        for step in -600..=600 {
            let speed = step as f32 / 10.0;
            let matched = old::matched_rpm(old_gear, speed, &bands, RANGE);
            let error = matched.map(|m| old::rev_error(3000.0, m, RANGE));
            assert!(
                nearly_equal(gearbox.rpm_for(gear, speed), matched),
                "{gear} at {speed}"
            );
            assert!(
                nearly_equal(gearbox.rpm_error_for(gear, speed, 3000.0), error),
                "{gear} at {speed}"
            );
        }
        let limiter = old::limiter_speed(old_gear, &bands, RANGE);
        assert!(
            nearly_equal(gearbox.speed_for(gear, ENGINE.max_rpm), limiter),
            "{gear}"
        );
    }
}

#[test]
fn a_gear_over_idle_at_a_standstill_meets_it_below_zero() {
    let car = car();
    let gearbox = car.gearbox();
    assert!(
        gearbox
            .speed_for(2, ENGINE.idle_rpm)
            .is_some_and(|v| v < 0.0)
    );
    assert!(
        gearbox
            .speed_for(3, ENGINE.idle_rpm)
            .is_some_and(|v| v > 0.0)
    );
}
