//! When to play the car's gear-change sound.

use dryverpunk_core::input::Gear;

use super::car::Car;
use super::engine::EngineState;
use super::shifter::Step;

/// Under this speed, neutral forgets the last gear.
const STANDSTILL_MAX_SPEED_M_S: f32 = 0.3;

/// A gear going in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShiftCue {
    /// The game has a sound for each.
    pub direction: Step,
    pub gear: Gear,
    pub with_exhaust: bool,
}

/// Finds the gears going in. Neutral makes no sound.
pub struct ShiftCues {
    last_tick_gear: Gear,
    /// Kept through neutral, until the car stands still.
    last_non_neutral_gear: Option<Gear>,
}

impl ShiftCues {
    /// `gear`: already in, so it makes no sound.
    pub fn new(gear: Gear) -> Self {
        Self {
            last_tick_gear: gear,
            last_non_neutral_gear: (gear != Gear::Neutral).then_some(gear),
        }
    }

    /// The gear that went in, on the tick it does, whatever the clutch does.
    pub fn update(&mut self, car: &Car) -> Option<ShiftCue> {
        let gear = car.gearbox().current_gear;
        let changed = gear != self.last_tick_gear;
        self.last_tick_gear = gear;
        if gear == Gear::Neutral {
            if car.motion.speed_m_s.abs() < STANDSTILL_MAX_SPEED_M_S {
                self.last_non_neutral_gear = None;
            }
            return None;
        }
        if !changed {
            return None;
        }

        let last_gear = self.last_non_neutral_gear.replace(gear);
        let direction = match (last_gear, gear) {
            (_, Gear::Reverse) => Step::Down,
            (Some(Gear::Forward(last_gear)), Gear::Forward(gear)) if gear < last_gear => Step::Down,
            _ => Step::Up,
        };
        let engine_running = car.engine.simulated.state() == EngineState::Running;
        Some(ShiftCue {
            direction,
            gear,
            with_exhaust: last_gear.is_some() && engine_running,
        })
    }
}
