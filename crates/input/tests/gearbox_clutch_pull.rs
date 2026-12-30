//! The clutch pulling the engine up to a gear.

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::rev_match::ClutchPull;

mod common;
use common::avenger::{RANGE, car};

/// In 3rd at 24 m/s, with the engine at `rpm`.
fn pulled_from(rpm: f32, dt: f32) -> Option<f32> {
    let mut car = car();
    car.drivetrain.gearbox.current_gear = Gear::Forward(3);
    car.motion.speed_m_s = 24.0;
    car.engine.rpm = Some(rpm);
    ClutchPull::default().rpm(&car, dt)
}

#[test]
fn it_pulls_up_an_engine_well_below_the_gears_speed() {
    // The gear needs 5,628 rpm. Within 365, 5% of the engine's range, it is left alone.
    assert!(pulled_from(5250.0, 0.016).is_some());
    for rpm in [5270.0, 5628.0, 7000.0] {
        assert_eq!(pulled_from(rpm, 0.016), None, "{rpm} rpm");
    }
}

#[test]
fn it_pulls_five_engine_ranges_a_second_and_no_further_than_the_gear() {
    let near = |rpm: Option<f32>, expected: f32| (rpm.unwrap() - expected).abs() < 1.0;
    assert!(near(pulled_from(800.0, 0.0), 800.0));
    assert!(near(pulled_from(800.0, 0.016), 1384.0));
    // A longer tick is a hitch.
    assert!(near(pulled_from(800.0, 0.1), 4450.0));
    assert!(near(pulled_from(800.0, 0.3), 4450.0));
    assert!(near(pulled_from(5200.0, 0.1), 5628.0));
}

#[test]
fn an_idling_engine_is_up_to_the_gear_in_a_fraction_of_a_second() {
    const DT: f32 = 0.016;
    let clutch_pull = ClutchPull::default();
    let mut car = car();
    car.drivetrain.gearbox.current_gear = Gear::Forward(3);
    car.motion.speed_m_s = 24.0;
    car.engine.rpm = Some(RANGE.0);

    let mut ticks = 0;
    while let Some(rpm) = clutch_pull.rpm(&car, DT) {
        assert!(Some(rpm) > car.engine.rpm);
        car.engine.rpm = Some(rpm);
        ticks += 1;
        assert!(ticks < 100, "it never gets there");
    }
    let seconds = ticks as f32 * DT;
    assert!((0.1..0.3).contains(&seconds), "{seconds} s");
}

#[test]
fn nothing_is_pulled_without_a_forward_gear_or_an_engine_speed() {
    let clutch_pull = ClutchPull::default();
    let mut car = car();
    car.motion.speed_m_s = 24.0;
    car.engine.rpm = Some(RANGE.0);
    for gear in [Gear::Neutral, Gear::Reverse] {
        car.drivetrain.gearbox.current_gear = gear;
        assert_eq!(clutch_pull.rpm(&car, 0.016), None, "{gear:?}");
    }
    car.drivetrain.gearbox.current_gear = Gear::Forward(3);
    car.engine.rpm = None;
    assert_eq!(clutch_pull.rpm(&car, 0.016), None);
}
