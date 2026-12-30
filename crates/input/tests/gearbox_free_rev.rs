//! The engine revving with the clutch pressed.

use std::time::Instant;

use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::rev_match::FreeRev;

mod common;
use common::avenger::{RANGE, car};
use common::controls_with;

#[test]
fn it_takes_a_quarter_second_to_rise_and_longer_to_fall() {
    let mut free_rev = FreeRev::default();
    let mut car = car();
    let (idle_rpm, max_rpm) = RANGE;
    let share = |rpm| (rpm - idle_rpm) / (max_rpm - idle_rpm);
    let covered = 1.0 - (-1.0_f32).exp(); // about 63%

    car.engine.rpm = Some(idle_rpm);
    let risen = share(rev(&mut free_rev, &car, 1.0, 0.25));
    assert!((risen - covered).abs() < 0.01, "{risen}");

    let mut free_rev = FreeRev::default();
    car.engine.rpm = Some(max_rpm);
    let fallen = share(rev(&mut free_rev, &car, 0.0, 0.6));
    assert!((1.0 - fallen - covered).abs() < 0.01, "{fallen}");
}

#[test]
fn a_hitch_counts_as_a_tenth_of_a_second() {
    let mut car = car();
    car.engine.rpm = Some(RANGE.0);
    let controls = controls_with(&RawControls {
        throttle: AxisRange::PEDAL.max,
        ..RawControls::default()
    });
    let after = |dt| FreeRev::default().update(true, &controls, &car, dt);
    assert_eq!(after(0.3), after(0.1));
    assert!(after(0.1) > after(0.05));
}

#[test]
fn it_needs_to_know_the_engine_and_stays_in_its_range() {
    let mut car = car();
    let update = |car: &Car| FreeRev::default().update(true, &Controls::default(), car, 0.0);
    assert_eq!(update(&car), None);
    car.engine.rpm = Some(10_000.0);
    assert_eq!(update(&car), Some(RANGE.1));
    car.engine.spec.max_rpm = car.engine.spec.idle_rpm;
    assert_eq!(update(&car), None);
}

/// The engine speed after revving this long with this throttle.
fn rev(free_rev: &mut FreeRev, car: &Car, throttle: f32, seconds: f32) -> f32 {
    const DT: f32 = 0.01;
    let raw = RawControls {
        throttle: AxisRange::PEDAL.value_at(throttle),
        ..RawControls::default()
    };
    let mut controls = Controls::default();
    controls.update(&raw, Instant::now());
    (0..(seconds / DT).round() as u32)
        .filter_map(|_| free_rev.update(true, &controls, car, DT))
        .last()
        .expect("an engine speed")
}

#[test]
fn it_follows_the_throttle_and_rises_faster_than_it_falls() {
    let mut free_rev = FreeRev::default();
    let mut car = car();
    let (idle_rpm, max_rpm) = RANGE;
    car.engine.rpm = Some(idle_rpm);
    let share = |rpm| (rpm - idle_rpm) / (max_rpm - idle_rpm);

    assert!(share(rev(&mut free_rev, &car, 1.0, 0.25)) > 0.6);
    assert!(share(rev(&mut free_rev, &car, 1.0, 3.0)) > 0.99);
    assert!(share(rev(&mut free_rev, &car, 0.0, 0.25)) > 0.6);
    assert!(share(rev(&mut free_rev, &car, 0.0, 5.0)) < 0.01);
}

#[test]
fn pressing_the_clutch_again_starts_from_the_engines_own_speed() {
    let mut free_rev = FreeRev::default();
    let mut car = car();
    car.engine.rpm = Some(3000.0);
    rev(&mut free_rev, &car, 1.0, 3.0);

    assert_eq!(
        free_rev.update(false, &Controls::default(), &car, 0.01),
        None
    );
    let rpm = rev(&mut free_rev, &car, 0.0, 0.01);
    assert!((2900.0..3000.0).contains(&rpm), "{rpm}");
}
