//! Revving up as a gear comes in and how long the gear waits for it, against the old gearbox.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox::{self as old, SeatWait};
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::rev_match::{GearEngageWait, RevMatchThrottle};

mod common;
use common::Random;

/// Never lands within the half millisecond that the old gearbox rounded its wait by.
const TICK: Duration = Duration::from_micros(16_667);

#[test]
fn revs_up_as_before() {
    let (mut full, mut partial, mut none, mut waits) = (0, 0, 0, 0);
    for rpm_error in (-1000..=500).map(|n| n as f32 / 1000.0) {
        for rev_rate_per_s in (-70..=70).map(|n| n as f32 / 10.0) {
            let rev_match = RevMatchThrottle {
                rpm_error,
                rev_rate_per_s,
            };
            let throttle = rev_match.throttle();
            let old_throttle = old::blip_throttle(rpm_error, rev_rate_per_s);
            assert!(
                (throttle - old_throttle).abs() < 1e-5,
                "{rev_match:?}: {throttle}, was {old_throttle}"
            );
            let should_wait = rev_match.gear_should_wait();
            assert_eq!(
                should_wait,
                old::engine_off_the_gears_speed(rpm_error, rev_rate_per_s),
                "{rev_match:?}"
            );
            match throttle {
                0.0 => none += 1,
                1.0 => full += 1,
                _ => partial += 1,
            }
            waits += u32::from(should_wait);
        }
    }
    println!("full {full}, partial {partial}, none {none}, waits {waits}");
    assert!([full, partial, none, waits].iter().all(|n| *n > 1000));
}

#[test]
fn waits_as_before() {
    let mut wait = GearEngageWait::default();
    let mut old_wait = SeatWait::default();
    let mut raw = RawControls::default();
    let mut controls = Controls::default();
    let mut random = Random::new();
    let start = Instant::now();
    let mut gear = 1;
    let mut rpm_error = None;
    let mut waiting_since = None;
    let (mut below, mut falling) = (0, 0);

    for tick in 0..500_000 {
        let now = start + TICK * tick;
        if random.below(60) == 0 {
            gear = random.below(7) as u8 + 1;
        }
        if random.below(25) == 0 {
            // -1 to 1, in hundredths.
            rpm_error = (random.below(8) != 0).then(|| (random.below(201) as f32 - 100.0) / 100.0);
        }
        if random.below(60) == 0 {
            // Not 0.1 itself, where rounding decides.
            let throttle = [0.0, 0.0, 0.12, 1.0][random.below(4) as usize];
            raw.throttle = AxisRange::PEDAL.value_at(throttle);
        }
        controls.update(&raw, now);
        if random.below(60) == 0 {
            wait.clear();
            old_wait.clear();
            waiting_since = None;
        }

        let new = wait.update(gear, rpm_error, &controls, now);
        let old = old_wait.update(
            i32::from(gear),
            rpm_error.unwrap_or(f32::NAN),
            controls.throttle.position(),
            now,
        );
        assert_eq!(new, old, "tick {tick}, gear {gear}, {rpm_error:?}, {raw:?}");

        if new {
            let waited = now - *waiting_since.get_or_insert(now);
            let past_rpm_write = waited > Duration::from_millis(100);
            below += u32::from(past_rpm_write && rpm_error.is_some_and(|error| error < 0.0));
            falling += u32::from(past_rpm_write && rpm_error.is_some_and(|error| error > 0.0));
        } else {
            waiting_since = None;
        }
    }
    println!("below {below}, falling {falling}");
    assert!([below, falling].iter().all(|n| *n > 1000));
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
