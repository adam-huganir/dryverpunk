//! The speeds the gears stall under.

use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::input::RawControls;
use dryverpunk_input::gearbox::stall::StallConfig;
use dryverpunk_logic::car::GearSpec;

mod common;
use common::avenger::{self, RANGE};
use common::{car_with, controls_with, gear_spec, pedal};

fn stall_speed(car: &Car, gear: u8, throttle: f32) -> Option<f32> {
    let controls = controls_with(&RawControls {
        throttle: pedal(throttle),
        ..RawControls::default()
    });
    car.gearbox()
        .gear(gear)?
        .stall_speed_for(&controls, &StallConfig::default())
}

fn near(speed_m_s: Option<f32>, expected: f32) -> bool {
    speed_m_s.is_some_and(|speed_m_s| (speed_m_s - expected).abs() < 1e-3)
}

#[test]
fn a_gear_stalls_at_idle_and_a_little_over_it_without_the_throttle() {
    let car = avenger::car();
    for (gear, with_throttle, without) in [
        (1, 1.697, 2.471),
        (3, 5.985, 7.347),
        (4, 10.941, 12.283),
        (7, 26.797, 27.682),
    ] {
        for (throttle, expected) in [
            (1.0, with_throttle),
            (0.052, with_throttle),
            (0.048, without),
            (0.0, without),
        ] {
            let speed_m_s = stall_speed(&car, gear, throttle);
            assert!(
                near(speed_m_s, expected),
                "gear {gear}, throttle {throttle}: {speed_m_s:?}"
            );
        }
    }
}

#[test]
fn a_gear_over_idle_at_a_standstill_stalls_only_without_the_throttle() {
    let car = avenger::car();
    assert_eq!(stall_speed(&car, 2, 1.0), None);
    assert!(near(stall_speed(&car, 2, 0.0), 2.667));
}

#[test]
fn a_real_ratio_stalls_at_its_idle_speed_in_every_gear() {
    const TOP_SPEEDS: [f32; 6] = [12.0, 20.0, 28.0, 36.0, 44.0, 52.0];
    let gears =
        TOP_SPEEDS.map(|top_speed| gear_spec((top_speed / 2.0, top_speed), (4000.0, 8000.0)));
    let car = car_with(&gears, (800.0, 8000.0));
    for (gear, top_speed_m_s) in (1..).zip(TOP_SPEEDS) {
        assert!(near(stall_speed(&car, gear, 1.0), top_speed_m_s / 10.0));
    }
}

#[test]
fn an_unknown_gear_or_idle_never_stalls() {
    let unknown: [GearSpec; 2] = [
        gear_spec((10.0, f32::NAN), (3000.0, 8000.0)),
        gear_spec((10.0, 30.0), (3000.0, f32::NAN)),
    ];
    let car = car_with(&unknown, RANGE);
    for gear in [1, 2] {
        assert_eq!(stall_speed(&car, gear, 0.0), None, "gear {gear}");
    }
    let car = car_with(&avenger::GEARS, (0.0, RANGE.1));
    for gear in 1..=7 {
        assert_eq!(stall_speed(&car, gear, 0.0), None, "gear {gear}");
    }
}
