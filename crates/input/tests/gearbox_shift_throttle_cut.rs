//! The throttle cut between gears, against the old gearbox.

use std::time::Instant;

use dryverpunk_core::gearbox::ShiftLift;
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::rev_match::ShiftThrottleCut;

mod common;
use common::{Random, TICK, car_at};

const DRIVING_M_S: f32 = 20.0;

#[test]
fn cuts_as_before() {
    let mut cut = ShiftThrottleCut::default();
    let mut old_lift = ShiftLift::default();
    let mut car = car_at(DRIVING_M_S);
    let mut raw = RawControls::default();
    let mut controls = Controls::default();
    let mut gear = Gear::Neutral;
    let mut random = Random::new();
    let start = Instant::now();
    let (mut cuts, mut timed_out, mut revved_up) = (0, 0, 0);
    let (mut was_cut, mut last_throttle, mut last_speed_m_s) = (false, 0.0, 0.0);

    for tick in 0..500_000 {
        let now = start + TICK * tick;
        if random.below(25) == 0 {
            gear = if random.below(2) == 0 {
                Gear::Neutral
            } else {
                random.gear()
            };
        }
        if random.below(30) == 0 {
            // Not 0.1 itself, where rounding decides.
            let throttle = [0.0, 0.05, 0.12, 0.3, 0.4, 0.5, 0.6, 1.0][random.below(8) as usize];
            raw.throttle = AxisRange::PEDAL.value_at(throttle);
        }
        if random.below(60) == 0 {
            raw.clutch = AxisRange::PEDAL.value_at((random.below(4) / 3) as f32);
        }
        if random.below(60) == 0 {
            car.motion.speed_m_s = random.below(300) as f32 / 10.0 - 5.0;
        }
        controls.update(&raw, now);

        let throttle = controls.throttle.position();
        let new = cut.update(gear, &controls, &car, now);
        let old = old_lift.update(
            gear.forward()
                .map(i32::from)
                .or((gear == Gear::Reverse).then_some(0)),
            controls.clutch.pressed(),
            throttle,
            car.motion.speed_m_s,
            now,
        );
        assert_eq!(new, old, "tick {tick}, {gear:?}, throttle {throttle}");

        let speed_m_s = car.motion.speed_m_s;
        if was_cut && !new && gear == Gear::Neutral && !controls.clutch.pressed() {
            revved_up += u32::from(throttle > last_throttle && speed_m_s == last_speed_m_s);
            timed_out += u32::from(throttle == last_throttle && speed_m_s == last_speed_m_s);
        }
        cuts += u32::from(new && !was_cut);
        (was_cut, last_throttle, last_speed_m_s) = (new, throttle, speed_m_s);
    }
    println!("cuts {cuts}, timed out {timed_out}, revved up {revved_up}");
    assert!([cuts, timed_out, revved_up].iter().all(|n| *n > 50));
}

/// Whether each tick cuts, driving in this gear with this throttle.
fn cuts<const N: usize>(ticks: [(Gear, f32); N]) -> [bool; N] {
    let mut cut = ShiftThrottleCut::default();
    let mut controls = Controls::default();
    let car = car_at(DRIVING_M_S);
    let mut now = Instant::now();
    ticks.map(|(gear, throttle)| {
        now += TICK;
        let raw = RawControls {
            throttle: AxisRange::PEDAL.value_at(throttle),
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
