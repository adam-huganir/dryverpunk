//! Road speed and engine speed in each gear.

use dryverpunk_input::gearbox::car::Car;
use dryverpunk_logic::car::GearSpec;

mod common;
use common::avenger::{RANGE, car};
use common::{car_with, gear_spec};

const NAN: f32 = f32::NAN;

fn rpm_for(car: &Car, gear: u8, speed_m_s: f32) -> Option<f32> {
    car.gearbox().gear(gear)?.rpm_for(speed_m_s)
}

fn speed_for(car: &Car, gear: u8, rpm: f32) -> Option<f32> {
    car.gearbox().gear(gear)?.speed_for(rpm)
}

fn near(value: Option<f32>, expected: f32) -> bool {
    value.is_some_and(|value| (value - expected).abs() <= 1e-3 * expected.abs().max(1.0))
}

#[test]
fn the_engine_speed_is_on_a_line_between_the_gears_ends() {
    let car = car();
    for (gear, speed_m_s, rpm) in [
        (2, 12.0, 4620.0),
        (2, 17.0, 5610.0),
        (2, 22.0, 6600.0),
        (2, -17.0, 5610.0),
        // Carried on past both ends, within idle and max.
        (2, 0.0, 2244.0),
        (2, 25.0, 7194.0),
        (3, 3.0, 800.0),
        (1, 30.0, 8100.0),
        // 1st from a standstill, where the game's engine speed for it is wrong.
        (1, 7.0, 3300.0),
    ] {
        let new = rpm_for(&car, gear, speed_m_s);
        assert!(near(new, rpm), "gear {gear} at {speed_m_s} m/s: {new:?}");
    }
}

#[test]
fn the_road_speed_for_an_engine_speed_is_the_way_back() {
    let car = car();
    for (gear, rpm, speed_m_s) in [
        (1, 8100.0, 17.182),
        (2, 6600.0, 22.0),
        (3, 800.0, 5.985),
        // It turns faster than idle even at a standstill.
        (2, 800.0, -7.293),
    ] {
        let new = speed_for(&car, gear, rpm);
        assert!(near(new, speed_m_s), "gear {gear} at {rpm} rpm: {new:?}");
    }
}

#[test]
fn the_error_is_a_share_of_the_engines_range() {
    let car = car();
    let gearbox = car.gearbox();
    let third = gearbox.gear(3).unwrap();
    // It needs 5,628 rpm.
    assert!(near(third.rpm_error_for(24.0, 5628.0 + 730.0), 0.1));
    assert!(near(third.rpm_error_for(24.0, 5628.0 - 730.0), -0.1));
}

#[test]
fn a_gear_with_a_value_missing_uses_what_it_has() {
    let known = gear_spec((10.0, 30.0), (3000.0, 8000.0));
    let with = |change: fn(&mut GearSpec)| {
        let mut gear = known;
        change(&mut gear);
        car_with(&[gear], RANGE)
    };
    // Without a low end the line runs from 0.
    for car in [
        with(|gear| gear.min_speed_m_s = NAN),
        with(|gear| gear.min_speed_m_s = 40.0),
        with(|gear| gear.min_rpm = NAN),
        with(|gear| gear.min_rpm = 9000.0),
    ] {
        assert!(near(rpm_for(&car, 1, 15.0), 4000.0));
    }
    // Without an engine speed at the top, up to the engine's maximum.
    let car = with(|gear| (gear.max_rpm, gear.min_speed_m_s) = (NAN, 0.0));
    assert!(near(rpm_for(&car, 1, 15.0), 4050.0));
    assert_eq!(speed_for(&car, 1, 4050.0), None);
    // One that can't be right.
    let car = with(|gear| gear.max_rpm = 700.0);
    assert_eq!(speed_for(&car, 1, 4050.0), None);
    let car = with(|gear| (gear.max_speed_m_s, gear.min_speed_m_s) = (1.05, 0.0));
    assert!(near(rpm_for(&car, 1, 1.05), 8000.0));
    // Nothing without a top speed.
    for car in [
        with(|gear| gear.max_speed_m_s = NAN),
        with(|gear| (gear.max_speed_m_s, gear.min_speed_m_s) = (0.95, 0.0)),
    ] {
        assert_eq!(rpm_for(&car, 1, 15.0), None);
        assert_eq!(speed_for(&car, 1, 4000.0), None);
    }
}

#[test]
fn gears_count_from_1_to_the_top_gear() {
    let car = car();
    assert_eq!(car.gearbox().top_gear(), 7);
    assert_eq!(rpm_for(&car, 0, 10.0), None);
    assert!(rpm_for(&car, 7, 10.0).is_some());
    assert_eq!(rpm_for(&car, 8, 10.0), None);
}
