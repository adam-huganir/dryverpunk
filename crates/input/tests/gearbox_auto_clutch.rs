//! When the automatic clutch opens.

use std::time::Instant;

use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::{AutoClutch, ClutchConfig};
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};

mod common;
use common::{car_at, controls_with, pedal};

/// Whether the clutch opens, without the handbrake.
fn opens(
    auto_clutch: &mut AutoClutch,
    (throttle, brake): (f32, f32),
    speed_m_s: f32,
    stall_speed_m_s: Option<f32>,
) -> bool {
    let controls = controls_with(&RawControls {
        throttle: pedal(throttle),
        brake: pedal(brake),
        ..RawControls::default()
    });
    let car = car_at(speed_m_s);
    auto_clutch.update(&controls, &car, stall_speed_m_s, &ClutchConfig::default())
}

#[test]
fn a_hard_brake_opens_it_anywhere_and_a_light_one_near_a_stop() {
    for (brake, speed_m_s, stall_speed_m_s, open) in [
        (0.65, 30.0, None, true),
        (0.55, 30.0, None, false),
        (0.2, 3.9, None, true),
        (0.2, 4.1, None, false),
        (0.2, -3.9, None, true),
        (0.05, 0.0, None, false),
        // In a gear that stalls sooner.
        (0.2, 14.9, Some(15.0), true),
        (0.2, 15.1, Some(15.0), false),
        (0.2, 3.9, Some(2.0), true),
    ] {
        let auto_clutch = &mut AutoClutch::default();
        assert_eq!(
            opens(auto_clutch, (0.0, brake), speed_m_s, stall_speed_m_s),
            open,
            "brake {brake} at {speed_m_s} m/s, stall speed {stall_speed_m_s:?}"
        );
    }
}

#[test]
fn after_a_hard_brake_it_stays_open_until_the_brake_is_released() {
    let auto_clutch = &mut AutoClutch::default();
    let brakes = [0.5, 0.7, 0.55, 0.65, 0.2, 0.05, 0.5];
    assert_eq!(
        brakes.map(|brake| opens(auto_clutch, (0.0, brake), 30.0, None)),
        [false, true, true, true, true, false, false]
    );
}

#[test]
fn too_slow_for_the_gear_it_stays_open_until_the_throttle() {
    let auto_clutch = &mut AutoClutch::default();
    let mut opens = |pedals, speed_m_s| opens(auto_clutch, pedals, speed_m_s, Some(20.0));
    assert!(!opens((0.0, 0.0), 19.0), "coasting doesn't open it");
    assert!(opens((0.0, 0.2), 15.0));
    assert!(opens((0.0, 0.0), 15.0));
    assert!(!opens((0.4, 0.0), 15.0));
    // Fast enough again.
    assert!(opens((0.0, 0.2), 15.0));
    assert!(!opens((0.0, 0.0), 21.0));
}

#[test]
fn a_hard_brake_with_the_throttle_pressed_keeps_the_gear_in() {
    let auto_clutch = &mut AutoClutch::default();
    assert!(!opens(auto_clutch, (0.5, 0.8), 30.0, None));
    assert!(opens(auto_clutch, (0.0, 0.8), 30.0, None));
    assert!(opens(auto_clutch, (0.5, 0.8), 30.0, None));
    assert!(!opens(auto_clutch, (0.5, 0.0), 30.0, None));
    assert!(opens(auto_clutch, (0.5, 0.3), 2.0, None), "near a stop");
}

#[test]
fn the_throttle_drives_through_the_handbrake_at_speed_only() {
    let open = |throttle, speed_m_s| {
        let mut car = Car::default();
        car.motion.speed_m_s = speed_m_s;
        let raw = RawControls {
            throttle: AxisRange::PEDAL.value_at(throttle),
            handbrake: 1,
            ..RawControls::default()
        };
        let mut controls = Controls::default();
        controls.update(&raw, Instant::now());
        AutoClutch::default().update(&controls, &car, None, &ClutchConfig::default())
    };
    assert!(open(0.0, 20.0));
    assert!(!open(1.0, 20.0));
    assert!(open(0.0, 0.0));
    assert!(open(1.0, 0.0));
}
