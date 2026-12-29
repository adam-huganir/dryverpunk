//! Stall speeds against the old gearbox's.

use std::time::Instant;

use dryverpunk_core::gearbox::{self as old, GearBands};
use dryverpunk_input::gearbox::clutch::ClutchMode;
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::stall::StallConfig;

mod common;
use common::{car_with, old_stall_config};

const NAN: f32 = f32::NAN;

// The Type-66 Avenger, then gears with a value missing: min speed, max speed, min RPM, max RPM.
const MIN_SPEEDS: [f32; 11] = [
    0.0, 12.0, 21.0, 27.0, 32.0, 36.0, 39.0, NAN, 10.0, 10.0, 10.0,
];
const MAX_SPEEDS: [f32; 11] = [
    14.0, 22.0, 28.0, 33.0, 37.0, 40.0, 44.5, 30.0, NAN, 30.0, 30.0,
];
const MIN_RPMS: [f32; 11] = [
    4488.0, 4620.0, 4824.0, 5168.0, 5382.0, 5600.0, 5832.0, 3000.0, 3000.0, NAN, 3000.0,
];
const MAX_RPMS: [f32; 11] = [
    6600.0, 6600.0, 6700.0, 6800.0, 6900.0, 7000.0, 8100.0, 8000.0, 8000.0, 8000.0, NAN,
];
const BANDS: GearBands = GearBands {
    min_speeds: &MIN_SPEEDS,
    max_speeds: &MAX_SPEEDS,
    min_rpms: &MIN_RPMS,
    max_rpms: &MAX_RPMS,
};

fn same(new: Option<f32>, old: f32) -> bool {
    new.map_or(old.is_nan(), |new| {
        (new - old).abs() <= 1e-3 * old.abs().max(1.0)
    })
}

#[test]
fn matches_the_old_stall_speeds() {
    let forward = MIN_SPEEDS.len() as i32;
    for idle_rpm in [0.0, 800.0, 1500.0] {
        let car = car_with(&BANDS, (idle_rpm, 8100.0));
        for (clutch_mode, strict) in [
            (ClutchMode::Assisted, false),
            (ClutchMode::DualClutch, false),
            (ClutchMode::Strict, true),
        ] {
            for max_share_of_min_speed in [0.25, 0.5, 1.0] {
                let config = StallConfig {
                    max_share_of_min_speed,
                    ..old_stall_config()
                };
                for throttle in [0.0, 0.04, 0.06, 1.0] {
                    let raw = RawControls {
                        throttle: AxisRange::PEDAL.value_at(throttle),
                        ..RawControls::default()
                    };
                    let mut controls = Controls::default();
                    controls.update(&raw, Instant::now());
                    let old = old::stall_speeds(
                        forward,
                        &BANDS,
                        (idle_rpm, 8100.0),
                        max_share_of_min_speed,
                        strict,
                        controls.throttle.position(),
                    );
                    for (gear, old) in (1..).zip(old) {
                        let new = car
                            .gearbox()
                            .gear(gear)
                            .and_then(|gear| gear.stall_speed_for(&controls, clutch_mode, &config));
                        assert!(
                            same(new, old),
                            "gear {gear}, {clutch_mode:?}, idle {idle_rpm}, throttle {throttle}, \
                             share {max_share_of_min_speed}: {new:?}, was {old}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn an_upshift_just_under_the_minimum_speed_holds_with_strict_clutch() {
    let car = car_with(&BANDS, (800.0, 8100.0));
    let stall_speed_m_s = car
        .gearbox()
        .gear(7)
        .and_then(|gear| {
            gear.stall_speed_for(
                &Controls::default(),
                ClutchMode::Strict,
                &StallConfig::default(),
            )
        })
        .unwrap();
    let min_speed_m_s = MIN_SPEEDS[6];
    assert!(stall_speed_m_s < min_speed_m_s * 0.95);
    assert!(stall_speed_m_s > min_speed_m_s * 0.85);
}
