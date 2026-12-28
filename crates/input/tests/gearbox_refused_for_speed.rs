//! Gears refused for the car's speed, against the old gearbox, through `DrivetrainControl`.

use std::time::Instant;

use dryverpunk_core::gearbox::{self as old, OverRev, OverRevHold};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::control::{DrivetrainConfig, DrivetrainControl};
use dryverpunk_input::gearbox::input::{AxisRange, RawControls};
use dryverpunk_input::gearbox::refusal::{RefusalConfig, Refused};

mod common;
use common::avenger::{BANDS, FORWARD, MAX_SPEEDS, RANGE, car};
use common::{
    LeverOrPaddle, Random, controls_with_instant_lever, gates_in, limiter_speeds, old_number,
};

#[test]
fn refuses_for_speed_as_before() {
    for guard in [false, true] {
        drive(guard);
    }
}

fn drive(guard: bool) {
    let mut control = DrivetrainControl::new(
        DrivetrainConfig {
            refusal: RefusalConfig {
                over_rev_guard: guard,
                ..RefusalConfig::default()
            },
            ..DrivetrainConfig::default()
        },
        Box::new(LeverOrPaddle),
    );
    let mut car = car();

    let limiter_speeds = limiter_speeds(&BANDS, RANGE);
    let over_rev = OverRev {
        max_speeds: &MAX_SPEEDS,
        limiter_speeds: &limiter_speeds,
        forward: FORWARD,
        guard,
    };
    let mut hold = OverRevHold::default();
    let (mut gear_in, mut last_forward) = (Gear::Neutral, 0);

    let mut random = Random::new();
    let now = Instant::now();
    let mut raw = RawControls::default();
    let mut lever = Gear::Neutral;
    let mut controls = controls_with_instant_lever();
    let (mut speed_m_s, mut acceleration) = (0.0_f32, 0.0_f32);
    let (mut over_revs, mut reverses, mut only_remembered, mut kept_in) = (0, 0, 0, 0);

    for tick in 0..500_000 {
        if random.below(60) == 0 {
            acceleration = random.share() - 0.5;
        }
        speed_m_s = (speed_m_s + acceleration).clamp(-8.0, 55.0);
        if random.below(40) == 0 {
            lever = random.gear();
            raw.shifter = gates_in(lever);
        }
        if random.below(30) == 0 {
            raw.clutch = AxisRange::PEDAL.max * random.below(2) as i32;
        }
        if random.below(200) == 0 {
            raw.paddle_up = 1 - raw.paddle_up;
        }

        let selected = Some(lever);
        let written = Some(old_number(gear_in));
        let too_fast = old::refuses_over_rev(selected, written, last_forward, speed_m_s, &over_rev)
            || old::refuses_reverse(selected, written, speed_m_s);
        let old_refused = hold
            .update(too_fast, selected, raw.paddle_up == 0, raw.clutch > 0, now)
            .then_some(if selected == Some(Gear::Reverse) {
                Refused::RollingForward
            } else {
                Refused::OverRev
            });
        // In with the clutch pressed too.
        gear_in = if old_refused.is_some() {
            Gear::Neutral
        } else {
            lever
        };
        if let Gear::Forward(n) = gear_in {
            last_forward = i32::from(n);
        }

        car.motion.speed_m_s = speed_m_s;
        controls.update(&raw, now);
        let decision = control.update(&controls, &mut car, false, now);
        let at = format!("tick {tick} at {speed_m_s} m/s, guard {guard}, {raw:?}");
        assert_eq!(decision.refused, old_refused, "{at}");
        assert_eq!(car.drivetrain.gearbox.current_gear, gear_in, "{at}");
        assert!(
            old_refused.is_none() || decision.game_gear.is_none(),
            "{at}"
        );

        over_revs += u32::from(old_refused == Some(Refused::OverRev));
        reverses += u32::from(old_refused == Some(Refused::RollingForward));
        only_remembered += u32::from(old_refused.is_some() && !too_fast);
        kept_in += u32::from(matches!(gear_in, Gear::Forward(n)
                if old::over_revs(i32::from(n), speed_m_s, &over_rev, false)));
    }
    println!(
        "over-revs {over_revs}, reverses {reverses}, only remembered {only_remembered}, kept in {kept_in}"
    );
    assert!(
        [over_revs, reverses, only_remembered, kept_in]
            .iter()
            .all(|n| *n > 50)
    );
}
