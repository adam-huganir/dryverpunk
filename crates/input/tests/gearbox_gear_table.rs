//! The gear table against the old gearbox's formulas.

use dryverpunk_core::gearbox::{self as old, GearBands};
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_logic::car::EngineSpec;

mod common;
use common::car_with;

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
const BANDS: GearBands = GearBands {
    min_speeds: &MIN_SPEEDS,
    max_speeds: &MAX_SPEEDS,
    min_rpms: &MIN_RPMS,
    max_rpms: &MAX_RPMS,
};

fn car() -> Car {
    car_with(&BANDS, RANGE)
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
    assert_eq!(gearbox.top_gear(), 11);
    for gear in 0..=12 {
        let old_gear = i32::from(gear);
        for step in -600..=600 {
            let speed = step as f32 / 10.0;
            let matched = old::matched_rpm(old_gear, speed, &BANDS, RANGE);
            let error = matched.map(|m| old::rev_error(3000.0, m, RANGE));
            assert!(
                nearly_equal(
                    gearbox.gear(gear).and_then(|gear| gear.rpm_for(speed)),
                    matched
                ),
                "{gear} at {speed}"
            );
            assert!(
                nearly_equal(
                    gearbox
                        .gear(gear)
                        .and_then(|gear| gear.rpm_error_for(speed, 3000.0)),
                    error
                ),
                "{gear} at {speed}"
            );
        }
        let limiter = old::limiter_speed(old_gear, &BANDS, RANGE);
        assert!(
            nearly_equal(
                gearbox
                    .gear(gear)
                    .and_then(|gear| gear.speed_for(ENGINE.max_rpm)),
                limiter
            ),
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
            .gear(2)
            .and_then(|gear| gear.speed_for(ENGINE.idle_rpm))
            .is_some_and(|v| v < 0.0)
    );
    assert!(
        gearbox
            .gear(3)
            .and_then(|gear| gear.speed_for(ENGINE.idle_rpm))
            .is_some_and(|v| v > 0.0)
    );
}
