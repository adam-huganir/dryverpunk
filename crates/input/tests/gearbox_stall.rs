//! Stall speeds against the old gearbox's, without its limits from the minimum speed.

use std::time::Instant;

use dryverpunk_core::gearbox::{self as old, GearBands};
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};

mod common;
use common::{car_with, stall_speeds};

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

const MAX_RPM: f32 = 8100.0;
/// High enough that the old gearbox's limit does nothing.
const NO_LIMIT: f32 = 1e6;

fn controls_with_throttle(throttle: f32) -> Controls {
    let raw = RawControls {
        throttle: AxisRange::PEDAL.value_at(throttle),
        ..RawControls::default()
    };
    let mut controls = Controls::default();
    controls.update(&raw, Instant::now());
    controls
}

#[test]
fn a_gear_stalls_where_it_turns_the_engine_at_idle() {
    for idle_rpm in [800.0, 1500.0] {
        let car = car_with(&BANDS, (idle_rpm, MAX_RPM));
        for throttle in [0.0, 0.04, 0.06, 1.0] {
            let controls = controls_with_throttle(throttle);
            let old = old::stall_speeds(
                MIN_SPEEDS.len() as i32,
                &BANDS,
                (idle_rpm, MAX_RPM),
                NO_LIMIT,
                false,
                controls.throttle.position(),
            );
            let new = stall_speeds(&car, &controls);
            // The old limit is 0 in 1st.
            for gear in 1..7 {
                let (new, old) = (new[gear], old[gear]);
                let same = (new - old).abs() <= 1e-3 * old.abs().max(1.0);
                assert!(
                    same || (new.is_nan() && old.is_nan()),
                    "gear {}, idle {idle_rpm}, throttle {throttle}: {new}, was {old}",
                    gear + 1
                );
            }
        }
    }
}

#[test]
fn a_real_ratio_stalls_at_its_idle_speed_in_every_gear() {
    const TOP_SPEEDS: [f32; 6] = [12.0, 20.0, 28.0, 36.0, 44.0, 52.0];
    const IDLE_RPM: f32 = 800.0;
    const TOP_RPM: f32 = 8000.0;
    let car = car_with(
        &GearBands {
            min_speeds: &TOP_SPEEDS.map(|top_speed| top_speed / 2.0),
            max_speeds: &TOP_SPEEDS,
            min_rpms: &[TOP_RPM / 2.0; 6],
            max_rpms: &[TOP_RPM; 6],
        },
        (IDLE_RPM, TOP_RPM),
    );
    let stall_speeds = stall_speeds(&car, &controls_with_throttle(1.0));
    for (stall_speed_m_s, top_speed_m_s) in stall_speeds.into_iter().zip(TOP_SPEEDS) {
        let idle_speed_m_s = top_speed_m_s * IDLE_RPM / TOP_RPM;
        assert!((stall_speed_m_s - idle_speed_m_s).abs() < 1e-3);
    }
}

#[test]
fn an_unknown_idle_never_stalls() {
    let car = car_with(&BANDS, (0.0, MAX_RPM));
    let stall_speeds = stall_speeds(&car, &Controls::default());
    assert!(stall_speeds.iter().all(|speed| speed.is_nan()));
}
