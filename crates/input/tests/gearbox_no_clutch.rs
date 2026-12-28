//! The lever moved without the clutch, against the old gearbox.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox::{self as old, ClutchToShift};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::clutch::ClutchMode;
use dryverpunk_input::gearbox::input::{AxisRange, RawControls};
use dryverpunk_input::gearbox::refusal::{RefusalConfig, RefusalInput, Refusals, Refused};
use dryverpunk_input::gearbox::shifter::{Selection, Source};

mod common;
use common::avenger::{BANDS, MAX_SPEEDS, RANGE, car};
use common::{Random, controls_with_instant_lever, gates_in};

#[test]
fn blocks_a_lever_move_without_the_clutch_as_before() {
    let mut random = Random::new();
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
        let mut controls = controls_with_instant_lever();
        let mut old_rule = ClutchToShift::default();
        let mut car = car();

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
                gear = random.gear();
                // Under the speeds that refuse a gear by themselves.
                let speed = match gear {
                    Gear::Forward(n) => MAX_SPEEDS[usize::from(n) - 1],
                    _ => 0.5,
                };
                car.motion.speed_m_s = speed * random.share();
            }
            if random.below(60) == 0 {
                clutch_down = !clutch_down;
            }
            if !moved && random.below(200) == 0 {
                paddles = true;
            }
            let matched = match gear {
                Gear::Forward(n) => {
                    old::matched_rpm(i32::from(n), car.motion.speed_m_s, &BANDS, RANGE)
                }
                _ => None,
            };
            // Often near the gear's, sometimes unknown.
            car.engine.rpm = match random.below(10) {
                0 => None,
                1..=5 => matched.map(|rpm| rpm * (0.9 + 0.2 * random.share())),
                _ => Some(800.0 + random.below(7300) as f32),
            };
            let raw = RawControls {
                clutch: if clutch_down { AxisRange::PEDAL.max } else { 0 },
                shifter: gates_in(gear),
                ..RawControls::default()
            };
            controls.update(&raw, now);

            let revs_fit = old::revs_fit(
                gear,
                car.engine.rpm.unwrap_or(f32::NAN),
                car.motion.speed_m_s,
                &BANDS,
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
                    controls: &controls,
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
