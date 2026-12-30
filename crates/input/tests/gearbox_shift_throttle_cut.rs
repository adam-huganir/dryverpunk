//! The throttle cut between gears.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::input::{Controls, RawControls};
use dryverpunk_input::gearbox::rev_match::ShiftThrottleCut;

mod common;
use common::{TICK, car_at, pedal};

const DRIVING_M_S: f32 = 20.0;

/// Whether each tick cuts, driving in this gear with this throttle.
fn cuts<const N: usize>(ticks: [(Gear, f32); N]) -> [bool; N] {
    let mut cut = ShiftThrottleCut::default();
    let mut controls = Controls::default();
    let car = car_at(DRIVING_M_S);
    let mut now = Instant::now();
    ticks.map(|(gear, throttle)| {
        now += TICK;
        let raw = RawControls {
            throttle: pedal(throttle),
            ..RawControls::default()
        };
        controls.update(&raw, now);
        cut.update(gear, &controls, &car, now)
    })
}

#[test]
fn a_flat_upshift_is_cut_until_the_next_gear() {
    assert_eq!(
        cuts([
            (Gear::Forward(2), 1.0),
            (Gear::Neutral, 1.0),
            (Gear::Neutral, 1.0),
            (Gear::Forward(3), 1.0),
        ]),
        [false, true, true, false]
    );
}

#[test]
fn revving_up_before_a_downshift_is_never_cut() {
    assert_eq!(
        cuts([
            (Gear::Forward(4), 0.0),
            (Gear::Neutral, 0.0),
            (Gear::Neutral, 0.6),
            (Gear::Forward(3), 0.6),
        ]),
        [false; 4]
    );
}

/// Whether it still cuts this long after leaving `gear`, flat out.
fn cuts_after(gear: Gear, speed_m_s: f32, clutch: f32, ms: u64) -> bool {
    let mut cut = ShiftThrottleCut::default();
    let mut controls = Controls::default();
    let car = car_at(speed_m_s);
    let raw = RawControls {
        throttle: pedal(1.0),
        clutch: pedal(clutch),
        ..RawControls::default()
    };
    let left_at = Instant::now();
    controls.update(&raw, left_at);
    cut.update(gear, &controls, &car, left_at);
    cut.update(Gear::Neutral, &controls, &car, left_at);
    let later = left_at + Duration::from_millis(ms);
    cut.update(Gear::Neutral, &controls, &car, later)
}

#[test]
fn it_ends_after_half_a_second_in_neutral() {
    assert!(cuts_after(Gear::Forward(2), DRIVING_M_S, 0.0, 490));
    assert!(!cuts_after(Gear::Forward(2), DRIVING_M_S, 0.0, 500));
}

#[test]
fn it_only_cuts_between_forward_gears_without_the_clutch_and_rolling() {
    assert!(cuts_after(Gear::Forward(2), 3.1, 0.0, 10));
    assert!(!cuts_after(Gear::Forward(2), 2.9, 0.0, 10));
    assert!(!cuts_after(Gear::Forward(2), DRIVING_M_S, 1.0, 10));
    assert!(!cuts_after(Gear::Reverse, -DRIVING_M_S, 0.0, 10));
    assert!(!cuts_after(Gear::Neutral, DRIVING_M_S, 0.0, 10));
}

#[test]
fn the_throttle_let_go_or_pressed_further_ends_it() {
    let (second, neutral) = (Gear::Forward(2), Gear::Neutral);
    assert_eq!(
        cuts([
            (second, 1.0),
            (neutral, 1.0),
            (neutral, 0.0),
            (neutral, 0.8)
        ]),
        [false, true, false, false]
    );
    assert_eq!(
        cuts([
            (second, 0.5),
            (neutral, 0.5),
            (neutral, 0.64),
            (neutral, 0.66),
            (neutral, 0.5),
        ]),
        [false, true, true, false, false]
    );
}
