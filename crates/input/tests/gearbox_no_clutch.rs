//! The lever moved without the clutch, against the old gearbox.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox::{self as old, ClutchToShift, GearBands};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::ClutchMode;
use dryverpunk_input::gearbox::refusal::{RefusalConfig, RefusalInput, Refusals, Refused};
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
fn blocks_a_lever_move_without_the_clutch_as_before() {
    let bands = GearBands {
        min_speeds: &MIN_SPEEDS,
        max_speeds: &MAX_SPEEDS,
        min_rpms: &MIN_RPMS,
        max_rpms: &MAX_RPMS,
    };
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    for (clutch_mode, lever_needs_clutch) in [
        (ClutchMode::Strict, false),
        (ClutchMode::Assisted, true),
        (ClutchMode::Assisted, false),
    ] {
        let on = clutch_mode == ClutchMode::Strict || lever_needs_clutch;
        let config = RefusalConfig {
            lever_needs_clutch,
            ..RefusalConfig::default()
        };
        let mut refusals = Refusals::default();
        let mut old_rule = ClutchToShift::default();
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
        let mut gear = Gear::Neutral;
        let (mut clutch_down, mut paddles) = (false, false);
        let (mut blocked_ticks, mut revs_fitted, mut let_in) = (0, 0, 0);
        for tick in 0..500_000_u32 {
            let now = start + Duration::from_millis(10) * tick;
            let moved = random.below(60) == 0;
            if moved {
                // A lever move takes over from the paddles.
                paddles = false;
                gear = match random.below(9) {
                    0 => Gear::Reverse,
                    1 => Gear::Neutral,
                    n => Gear::Forward(n as u8 - 1),
                };
                // Under the speeds that refuse a gear by themselves.
                let speed = match gear {
                    Gear::Forward(n) => MAX_SPEEDS[usize::from(n) - 1],
                    _ => 0.5,
                };
                car.motion.speed_m_s = speed * random.below(101) as f32 / 100.0;
            }
            if random.below(60) == 0 {
                clutch_down = !clutch_down;
            }
            if !moved && random.below(200) == 0 {
                paddles = true;
            }
            let matched = match gear {
                Gear::Forward(n) => {
                    old::matched_rpm(i32::from(n), car.motion.speed_m_s, &bands, RANGE)
                }
                _ => None,
            };
            // Often near the gear's, sometimes unknown.
            car.engine.rpm = match random.below(10) {
                0 => None,
                1..=5 => matched.map(|rpm| rpm * (0.9 + 0.2 * random.below(101) as f32 / 100.0)),
                _ => Some(800.0 + random.below(7300) as f32),
            };
            car.drivetrain.clutch.disengaged_by_pedal = clutch_down;

            let revs_fit = old::revs_fit(
                gear,
                car.engine.rpm.unwrap_or(f32::NAN),
                car.motion.speed_m_s,
                &bands,
                RANGE,
            );
            let blocked = old_rule.update(gear, clutch_down, revs_fit, on, paddles, true, now);
            let refused = refusals.update(
                &RefusalInput {
                    selection: Selection {
                        gear,
                        source: if paddles {
                            Source::Paddles
                        } else {
                            Source::Lever
                        },
                    },
                    clutch_mode: if paddles {
                        ClutchMode::DualClutch
                    } else {
                        clutch_mode
                    },
                },
                &config,
                &car,
                now,
            );
            assert_eq!(
                refused,
                blocked.then_some(Refused::NoClutch),
                "tick {tick}: {gear:?}, clutch {clutch_down}, paddles {paddles}, {clutch_mode:?}"
            );
            car.drivetrain.gearbox.current_gear = if blocked { Gear::Neutral } else { gear };

            blocked_ticks += u32::from(blocked);
            revs_fitted += u32::from(moved && revs_fit && !clutch_down && !blocked);
            let_in += u32::from(moved && gear != Gear::Neutral && !blocked);
        }
        println!(
            "{clutch_mode:?}: blocked {blocked_ticks}, revs fitted {revs_fitted}, let in {let_in}"
        );
        assert_eq!(blocked_ticks > 50, on);
        assert!(revs_fitted > 50 && let_in > 50);
    }
}
