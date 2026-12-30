//! Which speeds are too fast for a gear.

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::{Car, Motion};
use dryverpunk_input::gearbox::refusal::RefusalConfig;

mod common;
use common::avenger::{RANGE, car};
use common::{car_with, gear_spec};

fn over_revs(car: &mut Car, gear: u8, speed_m_s: f32, downshift: bool, guard: bool) -> bool {
    let config = RefusalConfig {
        over_rev_guard: guard,
        ..RefusalConfig::default()
    };
    car.motion.speed_m_s = speed_m_s;
    car.gearbox()
        .gear(gear)
        .is_some_and(|gear| gear.over_revs(downshift, &config))
}

#[test]
fn a_gear_is_refused_a_little_past_the_engines_limiter() {
    let car = &mut car();
    // The limiter at 17.18 m/s in 1st and 29.58 in 2nd.
    for (gear, highest) in [(1, 18.04), (2, 31.05)] {
        for downshift in [false, true] {
            assert!(!over_revs(car, gear, highest - 0.05, downshift, false));
            assert!(over_revs(car, gear, highest + 0.05, downshift, false));
            assert!(over_revs(car, gear, -highest - 0.05, downshift, false));
        }
    }
}

#[test]
fn the_guard_goes_by_the_gears_top_speed() {
    let car = &mut car();
    // 1st ends at 14 m/s.
    for (downshift, highest) in [(false, 17.5), (true, 13.58)] {
        assert!(!over_revs(car, 1, highest - 0.05, downshift, true));
        assert!(over_revs(car, 1, highest + 0.05, downshift, true));
    }
}

#[test]
fn the_top_gear_and_gears_the_car_lacks_never_over_rev() {
    let car = &mut car();
    for gear in [0, 7, 8] {
        for guard in [false, true] {
            assert!(!over_revs(car, gear, 90.0, true, guard), "gear {gear}");
        }
    }
}

#[test]
fn without_a_usable_limiter_speed_half_over_the_top_speed_is_too_fast() {
    let top = gear_spec((20.0, 60.0), (3000.0, 8000.0));
    for max_rpm in [f32::NAN, 8500.0] {
        // Unknown, or past the engine's maximum before its top speed.
        let gear = gear_spec((0.0, 30.0), (3000.0, max_rpm));
        let car = &mut car_with(&[gear, top], RANGE);
        assert!(!over_revs(car, 1, 44.9, false, false), "{max_rpm} rpm");
        assert!(over_revs(car, 1, 45.1, false, false), "{max_rpm} rpm");
    }
    let unknown = gear_spec((0.0, f32::NAN), (3000.0, 8000.0));
    let car = &mut car_with(&[unknown, top], RANGE);
    assert!(!over_revs(car, 1, 90.0, false, false));
}

#[test]
fn rolling_against_a_gear_is_too_fast_over_walking_pace() {
    for (gear, speed_m_s, against) in [
        (Gear::Reverse, 1.05, true),
        (Gear::Reverse, 0.95, false),
        (Gear::Reverse, -20.0, false),
        (Gear::Reverse, f32::NAN, false),
        (Gear::Forward(2), -1.05, true),
        (Gear::Forward(2), -0.95, false),
        (Gear::Forward(2), 20.0, false),
        (Gear::Neutral, 20.0, false),
        (Gear::Neutral, -20.0, false),
    ] {
        let motion = Motion {
            speed_m_s,
            pitch_rad: None,
        };
        assert_eq!(
            motion.rolling_against(gear),
            against,
            "{gear:?}, {speed_m_s}"
        );
    }
}
