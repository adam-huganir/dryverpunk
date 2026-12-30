//! Revving up as a gear comes in and how long the gear waits for it.

use std::time::{Duration, Instant};

use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::rev_match::{GearEngageWait, RevMatchThrottle};

#[test]
fn the_throttle_revs_the_engine_up_to_just_under_the_gears_speed() {
    // Over the gear's speed is positive, in shares of the engine's range.
    for (rpm_error, rev_rate_per_s, throttle) in [
        (-0.6, 0.0, 1.0),
        (-0.21, 0.0, 1.0),
        // Less the nearer it is.
        (-0.15, 0.0, 0.65),
        (-0.11, 0.0, 0.37),
        (-0.09, 0.0, 0.0),
        (0.3, 0.0, 0.0),
        // A rising engine keeps going by itself.
        (-0.80, 2.5, 1.0),
        (-0.46, 2.5, 1.0),
        (-0.44, 2.5, 0.0),
        (-0.15, 1.0, 0.0),
        (-0.15, 0.48, 0.65),
        (-0.15, 0.52, 0.0),
        // A falling one is further below than it reads.
        (-0.06, -0.7, 0.51),
        // A jump in the reading.
        (-0.72, 20.0, 1.0),
        (-0.68, 20.0, 0.0),
        (0.4, -20.0, 0.0),
    ] {
        let rev_match = RevMatchThrottle {
            rpm_error,
            rev_rate_per_s,
        };
        let new = rev_match.throttle();
        assert!((new - throttle).abs() < 1e-3, "{rev_match:?}: {new}");
    }
}

#[test]
fn a_gear_goes_in_a_little_under_its_speed() {
    for (rpm_error, rev_rate_per_s, waits) in [
        (-0.11, 0.0, true),
        (-0.09, 0.0, false),
        (0.04, 0.0, false),
        (0.06, 0.0, true),
        // Sooner while the engine rises, later while it falls.
        (-0.22, 2.5, false),
        (-0.23, 2.5, true),
        (-0.06, -0.7, true),
    ] {
        let rev_match = RevMatchThrottle {
            rpm_error,
            rev_rate_per_s,
        };
        assert_eq!(rev_match.gear_should_wait(), waits, "{rev_match:?}");
    }
}

/// Whether 3rd or another gear may still wait at each time (ms) with this error.
fn waits<const N: usize>(ticks: [(u64, u8, f32); N]) -> [bool; N] {
    let mut wait = GearEngageWait::default();
    let start = Instant::now();
    ticks.map(|(ms, gear, rpm_error)| {
        let now = start + Duration::from_millis(ms);
        wait.update(gear, Some(rpm_error), &Controls::default(), now)
    })
}

#[test]
fn revving_up_too_far_gets_only_the_short_wait() {
    assert_eq!(
        waits([(0, 3, -0.4), (100, 3, 0.08), (179, 3, 0.08), (180, 3, 0.08)]),
        [true, true, true, false]
    );
}

#[test]
fn another_gear_starts_afresh() {
    assert_eq!(
        waits([
            (0, 3, -0.15),
            (100, 2, -0.6),
            (349, 2, -0.6),
            (350, 2, -0.6)
        ]),
        [true, true, true, false]
    );
}

#[test]
fn clearing_it_starts_afresh() {
    let mut wait = GearEngageWait::default();
    let controls = Controls::default();
    let start = Instant::now();
    let later = start + Duration::from_millis(200);
    assert!(wait.update(3, Some(-0.15), &controls, start));
    assert!(!wait.update(3, Some(-0.15), &controls, later));
    wait.clear();
    assert!(wait.update(3, Some(-0.15), &controls, later));
}

/// How long 3rd waits with the engine staying this far off its speed.
fn time_waited(rpm_error: Option<f32>, throttle: f32) -> Duration {
    let mut wait = GearEngageWait::default();
    let mut controls = Controls::default();
    let raw = RawControls {
        throttle: AxisRange::PEDAL.value_at(throttle),
        ..RawControls::default()
    };
    let start = Instant::now();
    (0..1000)
        .map(Duration::from_millis)
        .find(|elapsed| {
            let now = start + *elapsed;
            controls.update(&raw, now);
            !wait.update(3, rpm_error, &controls, now)
        })
        .expect("the gear goes in")
}

#[test]
fn a_gear_waits_longer_the_more_revs_it_needs() {
    assert_eq!(time_waited(Some(-0.15), 0.0), Duration::from_millis(120));
    assert_eq!(time_waited(Some(-0.40), 0.0), Duration::from_millis(185));
    assert_eq!(time_waited(Some(-0.90), 0.0), Duration::from_millis(250));
}

#[test]
fn a_gear_waits_for_a_fast_engine_to_fall_with_the_throttle_released() {
    assert_eq!(time_waited(Some(0.2), 0.0), Duration::from_millis(500));
    assert_eq!(time_waited(Some(0.2), 1.0), Duration::from_millis(80));
    assert_eq!(time_waited(None, 0.0), Duration::from_millis(80));
}

#[test]
fn crossing_the_gears_speed_starts_another_wait_up_to_a_limit() {
    let mut wait = GearEngageWait::default();
    let controls = Controls::default();
    let start = Instant::now();
    let mut waits_at = |ms, rpm_error| {
        wait.update(
            3,
            Some(rpm_error),
            &controls,
            start + Duration::from_millis(ms),
        )
    };
    assert!(waits_at(0, 0.2));
    assert!(waits_at(490, 0.1));
    assert!(waits_at(495, -0.9));
    assert!(waits_at(740, -0.9));
    // Too fast again, which would get another 500 ms.
    assert!(waits_at(744, 0.1));
    assert!(!waits_at(750, 0.1));
}
