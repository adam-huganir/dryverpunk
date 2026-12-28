//! Random drives through the old paddles and the new ones: the same gear on every tick, except
//! that a downshift that would over-rev is refused instead of waiting.

use std::time::Instant;

use dryverpunk_core::gearbox::{self as old, OverRev, Sequential};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::control::DrivetrainConfig;
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::paddles::{Paddles, PaddlesConfig};
use dryverpunk_input::gearbox::refusal::RefusalConfig;
use dryverpunk_input::gearbox::shifter::{Selection, Shifter, ShifterInput, Source};

mod common;
use common::avenger::{BANDS, FORWARD, MAX_SPEEDS, RANGE, car};
use common::{Random, limiter_speeds};

fn number(gear: Gear) -> i32 {
    match gear {
        Gear::Reverse => -1,
        Gear::Neutral => 0,
        Gear::Forward(n) => i32::from(n),
    }
}

#[test]
fn matches_the_old_paddles() {
    let mut car = car();
    let limiter_speeds = limiter_speeds(&BANDS, RANGE);
    let mut random = Random::new();
    let now = Instant::now();
    let (mut up, mut down, mut refused, mut skipped, mut reverse, mut top) = (0, 0, 0, 0, 0, 0);

    for guard in [false, true] {
        let over_rev = OverRev {
            max_speeds: &MAX_SPEEDS,
            limiter_speeds: &limiter_speeds,
            forward: FORWARD,
            guard,
        };
        let config = DrivetrainConfig {
            refusal: RefusalConfig {
                over_rev_guard: guard,
                ..RefusalConfig::default()
            },
            ..DrivetrainConfig::default()
        };
        let mut old_paddles = Sequential::default();
        let mut new_paddles = Paddles::new(PaddlesConfig::default(), None);
        let mut raw = RawControls::default();
        let mut controls = Controls::default();
        let mut clutch_disengaged = false;
        let (mut speed_m_s, mut acceleration) = (0.0_f32, 0.0_f32);

        for tick in 0..500_000 {
            if random.below(60) == 0 {
                acceleration = random.share() - 0.5;
            }
            speed_m_s = (speed_m_s + acceleration).clamp(-8.0, 55.0);
            // Into a wall.
            if random.below(2000) == 0 {
                speed_m_s = 0.0;
            }
            if random.below(80) == 0 {
                raw.throttle = AxisRange::PEDAL.value_at(random.below(2) as f32);
            }
            if random.below(80) == 0 {
                clutch_disengaged = !clutch_disengaged;
            }
            // One at a time: both at once is a new rule.
            let mut down_pressed = false;
            match random.below(12) {
                0 => raw.paddle_up = 1 - raw.paddle_up,
                1 => {
                    raw.paddle_down = 1 - raw.paddle_down;
                    down_pressed = raw.paddle_down == 1;
                }
                _ => {}
            }

            controls.update(&raw, now);

            let before = old_paddles.gear();
            let (paddle_up, paddle_down) = (raw.paddle_up == 1, raw.paddle_down == 1);
            if down_pressed && old::downshift_waits(before, speed_m_s, &over_rev) {
                old_paddles.hold(paddle_up, paddle_down);
                refused += 1;
            } else {
                old_paddles.clutch(clutch_disengaged);
                old_paddles.update(paddle_up, paddle_down, None, FORWARD, speed_m_s);
            }
            let stall_speeds = old::stall_speeds(
                FORWARD,
                &BANDS,
                RANGE,
                config.stall.max_share_of_min_speed,
                false,
                controls.throttle.position(),
            );
            let expected = old_paddles.fit(&stall_speeds, speed_m_s);

            car.motion.speed_m_s = speed_m_s;
            car.drivetrain.clutch.disengaged_by_pedal = clutch_disengaged;
            let input = ShifterInput {
                controls: &controls,
                car: &car,
                config: &config,
                menu_open: false,
            };
            let selection = new_paddles.update(&input, now);
            assert_eq!(
                selection.gear, expected,
                "tick {tick}, guard {guard}, from {before:?} at {speed_m_s} m/s, {raw:?}"
            );

            let change = number(expected) - number(before);
            up += u32::from(change > 0);
            down += u32::from(change < 0);
            skipped += u32::from(change < -1);
            reverse += u32::from(expected == Gear::Reverse);
            top += u32::from(expected == Gear::Forward(7));
        }
    }
    println!(
        "up {up}, down {down}, refused {refused}, skipped {skipped}, reverse {reverse}, top {top}"
    );
    assert!(
        [up, down, refused, skipped, reverse, top]
            .iter()
            .all(|n| *n > 50)
    );
}

/// Ticks at one speed with these paddles (up, down), from `gear`.
fn drive(gear: Gear, ticks: &[(f32, bool, bool)]) -> Vec<Gear> {
    let mut car = car();
    let mut controls = Controls::default();
    let mut paddles = Paddles::new(PaddlesConfig::default(), None);
    paddles.restart(Selection {
        gear,
        source: Source::Paddles,
    });
    ticks
        .iter()
        .map(|&(speed_m_s, paddle_up, paddle_down)| {
            let now = Instant::now();
            let raw = RawControls {
                paddle_up: i32::from(paddle_up),
                paddle_down: i32::from(paddle_down),
                ..RawControls::default()
            };
            controls.update(&raw, now);
            car.motion.speed_m_s = speed_m_s;
            let input = ShifterInput {
                controls: &controls,
                car: &car,
                config: &DrivetrainConfig::default(),
                menu_open: false,
            };
            paddles.update(&input, now).gear
        })
        .collect()
}

#[test]
fn a_refused_downshift_needs_another_pull() {
    let gears = drive(
        Gear::Forward(3),
        &[
            (44.0, false, true),
            (20.0, false, true),
            (20.0, false, false),
            (20.0, false, true),
        ],
    );
    assert_eq!(gears, [3, 3, 3, 2].map(Gear::Forward));
}

#[test]
fn it_pulls_away_from_a_stop() {
    let gears = drive(
        Gear::Neutral,
        &[(0.0, true, false), (0.0, false, false), (1.0, false, false)],
    );
    assert_eq!(gears, [Gear::Forward(1); 3]);
}

#[test]
fn stopping_in_a_high_gear_ends_in_1st() {
    assert_eq!(
        drive(Gear::Forward(6), &[(0.0, false, false)]),
        [Gear::Forward(1)]
    );
}
