//! Random drives through the old paddles and the new ones: the same gear on every tick, except
//! that a downshift that would over-rev is refused instead of waiting.

use std::time::Instant;

use dryverpunk_core::gearbox::{self as old, GearBands, OverRev, Sequential};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::gear_table::GearTable;
use dryverpunk_input::gearbox::input::{Car, Controls};
use dryverpunk_input::gearbox::paddles::{Paddles, PaddlesConfig};
use dryverpunk_input::gearbox::refusal::RefusalConfig;
use dryverpunk_input::gearbox::shifter::{Selection, Shifter, ShifterInput, Source};
use dryverpunk_input::gearbox::stall::StallConfig;
use dryverpunk_logic::car::{EngineSpec, GearSpec};

// The Type-66 Avenger.
const MIN_SPEEDS: [f32; 7] = [0.0, 12.0, 21.0, 27.0, 32.0, 36.0, 39.0];
const MAX_SPEEDS: [f32; 7] = [14.0, 22.0, 28.0, 33.0, 37.0, 40.0, 44.5];
const MIN_RPMS: [f32; 7] = [4488.0, 4620.0, 4824.0, 5168.0, 5382.0, 5600.0, 5832.0];
const MAX_RPMS: [f32; 7] = [6600.0, 6600.0, 6700.0, 6800.0, 6900.0, 7000.0, 8100.0];
const RANGE: (f32, f32) = (800.0, 8100.0);
const FORWARD: i32 = 7;

const BANDS: GearBands = GearBands {
    min_speeds: &MIN_SPEEDS,
    max_speeds: &MAX_SPEEDS,
    min_rpms: &MIN_RPMS,
    max_rpms: &MAX_RPMS,
};

fn gears() -> Vec<GearSpec> {
    (0..MIN_SPEEDS.len())
        .map(|i| GearSpec {
            min_speed_m_s: MIN_SPEEDS[i],
            max_speed_m_s: MAX_SPEEDS[i],
            min_rpm: MIN_RPMS[i],
            max_rpm: MAX_RPMS[i],
            torque_multiplier: 1.0,
        })
        .collect()
}

fn engine() -> EngineSpec {
    EngineSpec {
        idle_rpm: RANGE.0,
        max_rpm: RANGE.1,
        ..EngineSpec::default()
    }
}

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

fn number(gear: Gear) -> i32 {
    match gear {
        Gear::Reverse => -1,
        Gear::Neutral => 0,
        Gear::Forward(n) => i32::from(n),
    }
}

#[test]
fn matches_the_old_paddles() {
    let (gears, engine, stall) = (gears(), engine(), StallConfig::default());
    let limiter_speeds: Vec<f32> = (1..=FORWARD)
        .map(|gear| old::limiter_speed(gear, &BANDS, RANGE).unwrap_or(f32::NAN))
        .collect();
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let now = Instant::now();
    let (mut up, mut down, mut refused, mut skipped, mut reverse, mut top) = (0, 0, 0, 0, 0, 0);

    for guard in [false, true] {
        let over_rev = OverRev {
            max_speeds: &MAX_SPEEDS,
            limiter_speeds: &limiter_speeds,
            forward: FORWARD,
            guard,
        };
        let refusal = RefusalConfig {
            over_rev_guard: guard,
            ..RefusalConfig::default()
        };
        let mut old_paddles = Sequential::default();
        let mut new_paddles = Paddles::new(PaddlesConfig::default(), None);
        let mut controls = Controls::default();
        let mut clutch_disengaged = false;
        let (mut speed_m_s, mut acceleration) = (0.0_f32, 0.0_f32);

        for tick in 0..500_000 {
            if random.below(60) == 0 {
                acceleration = random.below(101) as f32 / 100.0 - 0.5;
            }
            speed_m_s = (speed_m_s + acceleration).clamp(-8.0, 55.0);
            // Into a wall.
            if random.below(2000) == 0 {
                speed_m_s = 0.0;
            }
            if random.below(80) == 0 {
                controls.throttle = random.below(2) as f32;
            }
            if random.below(80) == 0 {
                clutch_disengaged = !clutch_disengaged;
            }
            // One at a time: both at once is a new rule.
            let mut down_pressed = false;
            match random.below(12) {
                0 => controls.paddle_up = !controls.paddle_up,
                1 => {
                    controls.paddle_down = !controls.paddle_down;
                    down_pressed = controls.paddle_down;
                }
                _ => {}
            }

            let before = old_paddles.gear();
            let (paddle_up, paddle_down) = (controls.paddle_up, controls.paddle_down);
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
                stall.max_share_of_min_speed,
                false,
                controls.throttle,
            );
            let expected = old_paddles.fit(&stall_speeds, speed_m_s);

            let car = Car {
                speed_m_s,
                rpm: None,
                pitch_rad: None,
                gears: GearTable {
                    gears: &gears,
                    engine: &engine,
                },
            };
            let input = ShifterInput {
                controls: &controls,
                car: &car,
                clutch_disengaged,
                refusal: &refusal,
                stall: &stall,
            };
            let selection = new_paddles.update(&input, now);
            assert_eq!(
                selection.gear, expected,
                "tick {tick}, guard {guard}, from {before:?} at {speed_m_s} m/s, {controls:?}"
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
    let (gears, engine) = (gears(), engine());
    let mut paddles = Paddles::new(PaddlesConfig::default(), None);
    paddles.restart(Selection {
        gear,
        source: Source::Paddles,
    });
    ticks
        .iter()
        .map(|&(speed_m_s, paddle_up, paddle_down)| {
            let controls = Controls {
                paddle_up,
                paddle_down,
                ..Controls::default()
            };
            let car = Car {
                speed_m_s,
                rpm: None,
                pitch_rad: None,
                gears: GearTable {
                    gears: &gears,
                    engine: &engine,
                },
            };
            let input = ShifterInput {
                controls: &controls,
                car: &car,
                clutch_disengaged: false,
                refusal: &RefusalConfig::default(),
                stall: &StallConfig::default(),
            };
            paddles.update(&input, Instant::now()).gear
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
