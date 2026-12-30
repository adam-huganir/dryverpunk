//! The parking brake against the old gearbox's.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox as old;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::parking_brake::{ParkingBrake, ParkingBrakeChange};

mod common;
use common::{Random, TICK};

#[test]
fn latches_and_lets_go_as_before() {
    let mut brake = ParkingBrake::default();
    let mut old_brake = old::ParkBrake::default();
    let mut car = Car::default();
    let mut controls = Controls::default();
    let mut raw = RawControls::default();
    let mut in_gear = false;
    let mut random = Random::new();
    let start = Instant::now();
    let (mut latched, mut let_go, mut pulled_away) = (0, 0, 0);

    for tick in 0..500_000 {
        let now = start + TICK * tick;
        if random.below(100) == 0 {
            raw.handbrake_button = i32::from(random.below(2) == 0);
        }
        if random.below(200) == 0 {
            let speeds = [0.0, 0.0, 0.0, 0.49, -0.49, 0.51, -3.0, 20.0, f32::NAN];
            car.motion.speed_m_s = speeds[random.below(9) as usize];
        }
        if random.below(200) == 0 {
            raw.throttle =
                AxisRange::PEDAL.value_at([0.0, 0.0, 0.14, 0.16, 1.0][random.below(5) as usize]);
        }
        if random.below(100) == 0 {
            raw.clutch = AxisRange::PEDAL.value_at(random.below(2) as f32);
        }
        if random.below(100) == 0 {
            in_gear = random.below(2) == 0;
        }
        controls.update(&raw, now);

        let change = brake.update(&controls, &car, in_gear, now);
        let pulls_away = old::pulls_away(
            controls.throttle.position(),
            controls.clutch.pressed(),
            in_gear,
            true,
        );
        let was_latched = old_brake.on();
        old_brake.update(
            raw.handbrake_button == 1,
            car.motion.speed_m_s,
            pulls_away,
            now,
        );
        assert_eq!(brake.latched(), old_brake.on(), "tick {tick}: {raw:?}");
        assert_eq!(change.is_some(), was_latched != old_brake.on());
        match change {
            Some(ParkingBrakeChange::Latched) => latched += 1,
            Some(ParkingBrakeChange::LetGo) => let_go += 1,
            Some(ParkingBrakeChange::PulledAway) => pulled_away += 1,
            None => {}
        }
    }
    println!("latched {latched}, let go {let_go}, pulled away {pulled_away}");
    assert!([latched, let_go, pulled_away].iter().all(|n| *n > 50));
}

#[test]
fn a_dead_engine_does_not_pull_away() {
    let mut brake = ParkingBrake::default();
    let mut car = Car::default();
    let mut controls = Controls::default();
    let start = Instant::now();
    let mut raw = RawControls {
        handbrake_button: 1,
        ..RawControls::default()
    };
    for now in [start, start + Duration::from_secs(1)] {
        controls.update(&raw, now);
        brake.update(&controls, &car, true, now);
    }
    assert!(brake.latched());

    car.engine.simulated.switch_off(start);
    raw.handbrake_button = 0;
    raw.throttle = AxisRange::PEDAL.max;
    controls.update(&raw, start + Duration::from_secs(2));
    brake.update(&controls, &car, true, start + Duration::from_secs(2));
    assert!(brake.latched());
}
