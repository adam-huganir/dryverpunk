//! The engine revving with the clutch pressed, against the old gearbox.

use std::time::Instant;

use dryverpunk_core::gearbox as old;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::rev_match::FreeRev;

mod common;
use common::Random;
use common::avenger::{RANGE, car};

#[test]
fn revs_as_before() {
    let mut free_rev = FreeRev::default();
    let mut old_free_rev = old::FreeRev::default();
    let mut car = car();
    let mut raw = RawControls::default();
    let mut controls = Controls::default();
    let mut random = Random::new();
    let mut active = false;
    let mut last_rpm = None;
    let (mut rising, mut falling, mut unknown) = (0, 0, 0);

    for tick in 0..500_000 {
        if random.below(80) == 0 {
            active = random.below(3) != 0;
        }
        if random.below(40) == 0 {
            raw.throttle = AxisRange::PEDAL.value_at(random.share());
        }
        if random.below(10) == 0 {
            // Also outside the engine's range.
            car.engine.rpm = (random.below(10) != 0).then(|| random.share() * 10_000.0);
        }
        let dt = [0.0, 0.005, 0.016, 0.033, 0.3][random.below(5) as usize];
        controls.update(&raw, Instant::now());

        let new = free_rev.update(active, &controls, &car, dt);
        let old = old_free_rev.update(
            active,
            car.engine.rpm.unwrap_or(f32::NAN),
            controls.throttle.position(),
            RANGE,
            dt,
        );
        let same = match (new, old) {
            (Some(new), Some(old)) => (new - old).abs() < 0.01,
            (new, old) => new == old,
        };
        assert!(same, "tick {tick}: {new:?}, was {old:?}");

        rising += u32::from(last_rpm.is_some() && new > last_rpm);
        falling += u32::from(new.is_some() && new < last_rpm);
        unknown += u32::from(active && new.is_none());
        last_rpm = new;
    }
    println!("rising {rising}, falling {falling}, unknown {unknown}");
    assert!([rising, falling, unknown].iter().all(|n| *n > 50));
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
