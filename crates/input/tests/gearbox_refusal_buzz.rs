//! The buzz for a refused gear, against the old gearbox. New: it stops when the gear goes in or
//! the lever leaves it, also for a gear refused without the clutch.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox::{self as old, ClutchToShift, OverRev, OverRevHold};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::clutch::ClutchMode;
use dryverpunk_input::gearbox::input::{AxisRange, RawControls};
use dryverpunk_input::gearbox::refusal::{RefusalConfig, RefusalInput, Refusals};
use dryverpunk_input::gearbox::shifter::{Selection, Source};

mod common;
use common::avenger::{BANDS, MAX_SPEEDS, RANGE, car};
use common::{Random, controls_with_instant_lever, gates_in, limiter_speeds};

#[test]
fn buzzes_as_before() {
    let limiter_speeds = limiter_speeds(&BANDS, RANGE);
    let over_rev = OverRev {
        max_speeds: &MAX_SPEEDS,
        limiter_speeds: &limiter_speeds,
        forward: 7,
        guard: false,
    };
    let mut random = Random::new();
    for (clutch_mode, lever_needs_clutch) in [
        (ClutchMode::Assisted, false),
        (ClutchMode::Assisted, true),
        (ClutchMode::Strict, false),
    ] {
        let strict = clutch_mode == ClutchMode::Strict;
        let config = RefusalConfig {
            lever_needs_clutch,
            ..RefusalConfig::default()
        };
        let mut refusals = Refusals::default();
        let mut controls = controls_with_instant_lever();
        let mut old_no_clutch = ClutchToShift::default();
        let mut old_speed = OverRevHold::default();
        let mut car = car();

        let start = Instant::now();
        let (mut lever, mut clutch_down) = (Gear::Neutral, false);
        let mut last_not_refused = start;
        let mut old_buzzed_at: Option<Instant> = None;
        let (mut speed_buzzes, mut no_clutch_buzzes) = (0, 0);
        for tick in 0..300_000_u32 {
            let now = start + Duration::from_millis(10) * tick;
            if random.below(60) == 0 {
                lever = random.gear();
            }
            if random.below(100) == 0 {
                car.motion.speed_m_s = random.below(500) as f32 / 10.0 - 5.0;
            }
            if random.below(60) == 0 {
                clutch_down = !clutch_down;
            }
            let raw = RawControls {
                clutch: if clutch_down { AxisRange::PEDAL.max } else { 0 },
                shifter: gates_in(lever),
                ..RawControls::default()
            };
            controls.update(&raw, now);

            let gear_in = car.drivetrain.gearbox.current_gear;
            let written = Some(match gear_in {
                Gear::Neutral => -1,
                Gear::Reverse => 0,
                Gear::Forward(n) => i32::from(n),
            });
            let speed_m_s = car.motion.speed_m_s;
            let last_forward = car
                .drivetrain
                .gearbox
                .last_forward_gear
                .map_or(0, i32::from);
            let too_fast =
                old::refuses_over_rev(Some(lever), written, last_forward, speed_m_s, &over_rev)
                    || old::refuses_reverse(Some(lever), written, speed_m_s);
            old_speed.update(too_fast, Some(lever), true, clutch_down, now);
            // The engine speed is unknown, so the revs never fit.
            let on = strict || lever_needs_clutch;
            old_no_clutch.update(lever, clutch_down, false, on, false, true, now);

            let refused = refusals.update(
                &RefusalInput {
                    selection: Selection {
                        gear: lever,
                        source: Source::Lever,
                    },
                    clutch_mode,
                    controls: &controls,
                },
                &config,
                &car,
                now,
            );
            if refused.is_none() {
                last_not_refused = now;
            }
            let speed_buzz = old_speed.grinding(now);
            let no_clutch_buzz = !strict && old_no_clutch.grinding(now);
            let at = format!(
                "tick {tick}: {lever:?} at {speed_m_s} m/s, clutch {clutch_down}, {clutch_mode:?}, needs {lever_needs_clutch}"
            );
            if speed_buzz || no_clutch_buzz {
                old_buzzed_at = Some(now);
            }
            if refusals.buzzing(now) {
                // It can run on from one refused gear into the next.
                assert!(
                    old_buzzed_at.is_some_and(|at| now - at < config.refusal_buzz_time),
                    "{at}"
                );
            } else {
                // The old one resumed a stopped buzz if the next gear was refused in its time.
                assert!(
                    !(speed_buzz || no_clutch_buzz)
                        || now - last_not_refused < config.refusal_buzz_time,
                    "{at}"
                );
            }
            speed_buzzes += u32::from(speed_buzz && refusals.buzzing(now));
            no_clutch_buzzes += u32::from(no_clutch_buzz && refusals.buzzing(now));

            let gearbox = &mut car.drivetrain.gearbox;
            gearbox.current_gear = if refused.is_some() {
                Gear::Neutral
            } else {
                lever
            };
            if let Gear::Forward(n) = gearbox.current_gear {
                gearbox.last_forward_gear = Some(n);
            }
        }
        println!("{clutch_mode:?}: speed {speed_buzzes}, no clutch {no_clutch_buzzes}");
        assert!(speed_buzzes > 50);
        assert_eq!(no_clutch_buzzes > 50, lever_needs_clutch);
    }
}
