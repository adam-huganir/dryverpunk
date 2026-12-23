//! Stall speeds against the old gearbox's.

use dryverpunk_core::gearbox::{self as old, GearBands};
use dryverpunk_input::gearbox::clutch::ClutchMode;
use dryverpunk_input::gearbox::gear_table::GearTable;
use dryverpunk_input::gearbox::input::Car;
use dryverpunk_input::gearbox::stall::{StallConfig, stall_speed_for};
use dryverpunk_logic::car::{EngineSpec, GearSpec};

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

fn same(new: Option<f32>, old: f32) -> bool {
    new.map_or(old.is_nan(), |new| {
        (new - old).abs() <= 1e-3 * old.abs().max(1.0)
    })
}

#[test]
fn matches_the_old_stall_speeds() {
    let gears: Vec<GearSpec> = (0..MIN_SPEEDS.len())
        .map(|i| GearSpec {
            min_speed_m_s: MIN_SPEEDS[i],
            max_speed_m_s: MAX_SPEEDS[i],
            min_rpm: MIN_RPMS[i],
            max_rpm: MAX_RPMS[i],
            torque_multiplier: 1.0,
        })
        .collect();
    let bands = GearBands {
        min_speeds: &MIN_SPEEDS,
        max_speeds: &MAX_SPEEDS,
        min_rpms: &MIN_RPMS,
        max_rpms: &MAX_RPMS,
    };
    for idle_rpm in [0.0, 800.0, 1500.0] {
        let engine = EngineSpec {
            idle_rpm,
            max_rpm: 8100.0,
            ..EngineSpec::default()
        };
        let car = Car {
            speed_m_s: 0.0,
            rpm: None,
            pitch_rad: None,
            gears: GearTable {
                gears: &gears,
                engine: &engine,
            },
        };
        for (clutch_mode, strict) in [
            (ClutchMode::Assisted, false),
            (ClutchMode::DualClutch, false),
            (ClutchMode::Strict, true),
        ] {
            for max_share_of_min_speed in [0.25, 0.5, 1.0] {
                let config = StallConfig {
                    max_share_of_min_speed,
                    ..StallConfig::default()
                };
                for throttle in [0.0, 0.04, 0.06, 1.0] {
                    let old = old::stall_speeds(
                        gears.len() as i32,
                        &bands,
                        (idle_rpm, 8100.0),
                        max_share_of_min_speed,
                        strict,
                        throttle,
                    );
                    for (gear, old) in (1..).zip(old) {
                        let new = stall_speed_for(gear, throttle, clutch_mode, &car, &config);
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
