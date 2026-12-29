//! The automatic clutch against the old gearbox's. The handbrake with the throttle released is
//! new: it opens the clutch at any speed.

use std::time::Instant;

use dryverpunk_core::gearbox::{self as old, Inputs};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::{AutoClutch, ClutchConfig};
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};

mod common;
use common::Random;

#[test]
fn opens_as_before_and_for_handbrake_turns() {
    let mut random = Random::new();
    let config = ClutchConfig::default();
    let mut auto_clutch = AutoClutch::default();
    let mut old_latch = false;
    let mut car = Car::default();
    let mut controls = Controls::default();
    let now = Instant::now();
    let (mut opened, mut closed, mut handbrake_turns) = (0, 0, 0);

    for tick in 0..500_000 {
        let raw = RawControls {
            brake: AxisRange::PEDAL.value_at(random.share()),
            throttle: if random.below(2) == 0 {
                0
            } else {
                AxisRange::PEDAL.value_at(random.share())
            },
            handbrake: i32::from(random.below(5) == 0),
            ..RawControls::default()
        };
        controls.update(&raw, now);
        car.motion.speed_m_s = random.below(601) as f32 / 10.0 - 20.0;
        let stall_speed_m_s = (random.below(3) > 0).then(|| random.below(151) as f32 / 10.0);

        let old = old::decide(
            Gear::Forward(1),
            1,
            &mut 1,
            &mut old_latch,
            false,
            false,
            &Inputs {
                shifter: Some(Gear::Forward(1)),
                clutch_in: false,
                slipping: false,
                choked: false,
                dead: false,
                own_clutch: false,
                was_stalled: false,
                revving: false,
                brake: controls.brake.position(),
                throttle: controls.throttle.position(),
                handbrake: raw.handbrake == 1,
                speed: car.motion.speed_m_s,
                forward_gears: Some(1),
                min_speeds: &[0.0],
                strict_clutch: false,
                stall_speeds: &[stall_speed_m_s.unwrap_or(f32::NAN)],
                refused: None,
                hill_hold: false,
                paddles: true,
                blocked: false,
                throttle_start: true,
            },
        )
        .auto_clutch;
        let handbrake_turn = raw.handbrake == 1 && controls.throttle.position() <= 0.1;

        let open = auto_clutch.update(&controls, &car, stall_speed_m_s, &config);
        assert_eq!(
            open,
            old || handbrake_turn,
            "tick {tick} at {} m/s, stall speed {stall_speed_m_s:?}, {raw:?}",
            car.motion.speed_m_s
        );
        opened += u32::from(open);
        closed += u32::from(!open);
        handbrake_turns += u32::from(handbrake_turn && !old);
    }
    assert!([opened, closed, handbrake_turns].iter().all(|n| *n > 50));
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
