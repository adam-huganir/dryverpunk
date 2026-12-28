//! The paddles, or a sequential shifter: R, N, 1 and up, one step per press.

use std::time::Instant;

use super::lever::HShifter;
use super::shifter::{Selection, Shifter, ShifterInput, Source, Step};
use crate::gearbox::clutch::ClutchMode;
use dryverpunk_core::input::Gear;

const DEFAULT_PADDLES_FIRST_TO_NEUTRAL_MAX_SPEED_M_S: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
pub struct PaddlesConfig {
    /// 1st to neutral needs the clutch from this speed.
    pub neutral_max_speed_m_s: f32,
}

impl Default for PaddlesConfig {
    fn default() -> Self {
        PaddlesConfig {
            neutral_max_speed_m_s: DEFAULT_PADDLES_FIRST_TO_NEUTRAL_MAX_SPEED_M_S,
        }
    }
}

pub struct Paddles {
    pub config: PaddlesConfig,
    selection: Selection,
    /// With both in use, a lever move sets the gear too.
    h_shifter: Option<HShifter>,
}

impl Paddles {
    /// In neutral.
    pub fn new(config: PaddlesConfig, h_shifter: Option<HShifter>) -> Self {
        Self {
            config,
            selection: Selection {
                gear: Gear::Neutral,
                source: Source::Paddles,
            },
            h_shifter,
        }
    }

    /// The gear one step from `gear`, or `gear` if the car is too fast for it.
    fn step(&self, gear: Gear, step: Step, input: &ShifterInput) -> Gear {
        match (gear, step) {
            (Gear::Forward(n), Step::Down) => {
                if n > 1 {
                    let over_revs = input
                        .car
                        .gearbox()
                        .gear(n - 1)
                        .is_some_and(|gear| gear.over_revs(true, &input.config.refusal));
                    if over_revs {
                        gear
                    } else {
                        Gear::Forward(n - 1)
                    }
                } else {
                    if input.car.drivetrain.clutch.disengaged_by_pedal
                        || input.car.motion.speed_m_s.abs() < self.config.neutral_max_speed_m_s
                    {
                        Gear::Neutral
                    } else {
                        gear
                    }
                }
            }
            (Gear::Forward(n), Step::Up) => {
                if n < input.car.gearbox().top_gear() {
                    Gear::Forward(n + 1)
                } else {
                    gear
                }
            }
            (Gear::Neutral, Step::Up) => {
                if input.car.motion.rolling_against(Gear::Forward(1)) {
                    gear
                } else {
                    Gear::Forward(1)
                }
            }
            (Gear::Neutral, Step::Down) => {
                if input.car.motion.rolling_against(Gear::Reverse) {
                    gear
                } else {
                    Gear::Reverse
                }
            }
            (Gear::Reverse, Step::Up) => Gear::Neutral,
            (Gear::Reverse, Step::Down) => gear,
        }
    }

    /// Steps down from a gear that would lug.
    fn fit_speed(&self, mut gear: Gear, input: &ShifterInput) -> Gear {
        while let Gear::Forward(n) = gear
            && n > 1
            && let Some(forward_gear) = input.car.gearbox().gear(n)
            && let Some(stall_speed_m_s) = forward_gear.stall_speed_for(
                input.controls.throttle.position(),
                ClutchMode::DualClutch,
                &input.config.stall,
            )
            && input.car.motion.speed_m_s < stall_speed_m_s
        {
            gear = Gear::Forward(n - 1);
        }
        gear
    }
}

impl Shifter for Paddles {
    type Position = Selection;

    fn update(&mut self, input: &ShifterInput, now: Instant) -> Selection {
        let lever_gear = self
            .h_shifter
            .as_mut()
            .and_then(|shifter| shifter.moved(input, now));
        if let Some(gear) = lever_gear {
            self.selection = Selection {
                gear,
                source: Source::Lever,
            };
        }

        if let Some(step) = input.controls.shift_step(input.menu_open) {
            let gear = self.step(self.selection.gear, step, input);
            // A refused step leaves a lever gear the lever's.
            if gear != self.selection.gear {
                self.selection = Selection {
                    gear,
                    source: Source::Paddles,
                };
            }
        }

        if self.selection.source == Source::Paddles {
            self.selection.gear = self.fit_speed(self.selection.gear, input);
        }
        self.selection
    }

    fn restart(&mut self, position: Selection) {
        self.selection = position;
        if let Some(h_shifter) = &mut self.h_shifter {
            h_shifter.restart(position);
        }
    }
}
