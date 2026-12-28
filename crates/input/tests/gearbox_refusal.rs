//! Refused gears against the old gearbox's rules.

use dryverpunk_core::gearbox::{self as old, GearBands, OverRev};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Motion;
use dryverpunk_input::gearbox::refusal::RefusalConfig;

mod common;
use common::{car_with, limiter_speeds};

// The Type-66 Avenger, with an unknown top speed, engine speed and low end in the last four.
const MIN_SPEEDS: [f32; 11] = [
    0.0, 12.0, 21.0, 27.0, 32.0, 36.0, 39.0, 10.0, 10.0, 30.0, 0.0,
];
const MAX_SPEEDS: [f32; 11] = [
    14.0,
    22.0,
    28.0,
    33.0,
    37.0,
    40.0,
    44.5,
    f32::NAN,
    30.0,
    20.0,
    50.0,
];
const MIN_RPMS: [f32; 11] = [
    4488.0, 4620.0, 4824.0, 5168.0, 5382.0, 5600.0, 5832.0, 3000.0, 3000.0, 3000.0, 3000.0,
];
const MAX_RPMS: [f32; 11] = [
    6600.0,
    6600.0,
    6700.0,
    6800.0,
    6900.0,
    7000.0,
    8100.0,
    8000.0,
    f32::NAN,
    8000.0,
    8000.0,
];
const RANGE: (f32, f32) = (800.0, 8100.0);
const BANDS: GearBands = GearBands {
    min_speeds: &MIN_SPEEDS,
    max_speeds: &MAX_SPEEDS,
    min_rpms: &MIN_RPMS,
    max_rpms: &MAX_RPMS,
};

#[test]
fn over_revs_as_in_the_old_gearbox() {
    let forward = MIN_SPEEDS.len() as i32;
    let limiter_speeds = limiter_speeds(&BANDS, RANGE);

    let mut car = car_with(&BANDS, RANGE);

    let (mut refused, mut allowed) = (0, 0);
    for guard in [false, true] {
        let old_car = OverRev {
            max_speeds: &MAX_SPEEDS,
            limiter_speeds: &limiter_speeds,
            forward,
            guard,
        };
        let config = RefusalConfig {
            over_rev_guard: guard,
            ..RefusalConfig::default()
        };
        for step in -900..=900 {
            // Off the round numbers, where rounding decides.
            let speed_m_s = step as f32 / 10.0 + 0.013;
            car.motion.speed_m_s = speed_m_s;
            for gear in 0..=12 {
                for downshift in [false, true] {
                    let new = car
                        .gearbox()
                        .gear(gear)
                        .is_some_and(|gear| gear.over_revs(downshift, &config));
                    assert_eq!(
                        new,
                        old::over_revs(i32::from(gear), speed_m_s, &old_car, downshift),
                        "gear {gear}, {speed_m_s} m/s, guard {guard}, downshift {downshift}"
                    );
                    *(if new { &mut refused } else { &mut allowed }) += 1;
                }
            }
        }
    }
    assert!(refused > 1000 && allowed > 1000);
}

#[test]
fn reverse_is_allowed_as_in_the_old_gearbox() {
    for speed in [-20.0, -1.0, 0.0, 0.99, 1.0, 1.01, 20.0, f32::NAN] {
        let motion = Motion {
            speed_m_s: speed,
            pitch_rad: None,
        };
        assert_eq!(
            !motion.rolling_against(Gear::Reverse),
            old::reverse_allowed(speed),
            "{speed}"
        );
    }
}
