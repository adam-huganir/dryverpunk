//! The buzz for a refused gear, against the old gearbox. New: it stops when the gear goes in or
//! the lever leaves it, also for a gear refused without the clutch.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox::{self as old, ClutchToShift, GearBands, OverRev, OverRevHold};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::ClutchMode;
use dryverpunk_input::gearbox::refusal::{RefusalConfig, RefusalInput, Refusals};
use dryverpunk_input::gearbox::shifter::{Selection, Source};
use dryverpunk_logic::car::{EngineSpec, GearSpec};

// The Type-66 Avenger.
const MIN_SPEEDS: [f32; 7] = [0.0, 12.0, 21.0, 27.0, 32.0, 36.0, 39.0];
const MAX_SPEEDS: [f32; 7] = [14.0, 22.0, 28.0, 33.0, 37.0, 40.0, 44.5];
const MIN_RPMS: [f32; 7] = [4488.0, 4620.0, 4824.0, 5168.0, 5382.0, 5600.0, 5832.0];
const MAX_RPMS: [f32; 7] = [6600.0, 6600.0, 6700.0, 6800.0, 6900.0, 7000.0, 8100.0];
const RANGE: (f32, f32) = (800.0, 8100.0);

/// xorshift64
struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

#[test]
fn buzzes_as_before() {
    let bands = GearBands {
        min_speeds: &MIN_SPEEDS,
        max_speeds: &MAX_SPEEDS,
        min_rpms: &MIN_RPMS,
        max_rpms: &MAX_RPMS,
    };
    let limiter_speeds: Vec<f32> = (1..=7)
        .map(|gear| old::limiter_speed(gear, &bands, RANGE).unwrap_or(f32::NAN))
        .collect();
    let over_rev = OverRev {
        max_speeds: &MAX_SPEEDS,
        limiter_speeds: &limiter_speeds,
        forward: 7,
        guard: false,
    };
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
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
        let mut old_no_clutch = ClutchToShift::default();
        let mut old_speed = OverRevHold::default();
        let mut car = Car::default();
        car.engine.spec = EngineSpec {
            idle_rpm: RANGE.0,
            max_rpm: RANGE.1,
            ..EngineSpec::default()
        };
        car.drivetrain.gearbox.gears = (0..MIN_SPEEDS.len())
            .map(|i| GearSpec {
                min_speed_m_s: MIN_SPEEDS[i],
                max_speed_m_s: MAX_SPEEDS[i],
                min_rpm: MIN_RPMS[i],
                max_rpm: MAX_RPMS[i],
                torque_multiplier: 1.0,
            })
            .collect();

        let start = Instant::now();
        let (mut lever, mut clutch_down) = (Gear::Neutral, false);
        let mut last_not_refused = start;
        let mut old_buzzed_at: Option<Instant> = None;
        let (mut speed_buzzes, mut no_clutch_buzzes) = (0, 0);
        for tick in 0..300_000_u32 {
            let now = start + Duration::from_millis(10) * tick;
            if random.below(60) == 0 {
                lever = match random.below(9) {
                    0 => Gear::Reverse,
                    1 => Gear::Neutral,
                    n => Gear::Forward(n as u8 - 1),
                };
            }
            if random.below(100) == 0 {
                car.motion.speed_m_s = random.below(500) as f32 / 10.0 - 5.0;
            }
            if random.below(60) == 0 {
                clutch_down = !clutch_down;
            }
            car.drivetrain.clutch.disengaged_by_pedal = clutch_down;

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
