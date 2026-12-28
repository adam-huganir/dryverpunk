//! The PRND selector: the game shifts the forward gears.

use std::time::Instant;

use super::car::Car;
use super::input::Controls;
use super::lever::Lever;
use super::pedals::GamePedals;
use super::shifter::{PaddlePresses, Shifter, ShifterInput, Step};

const DEFAULT_CREEP_THROTTLE: f32 = 0.25;
const DEFAULT_CREEP_MAX_SPEED_M_S: f32 = 1.5;
const DEFAULT_CREEP_MAX_BRAKE: f32 = 0.05;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Prnd {
    Park,
    Reverse,
    #[default]
    Neutral,
    Drive,
}

impl Prnd {
    fn step(self, step: Step) -> Self {
        todo!()
    }

    /// The car is slow enough to go into this position.
    fn allowed_at(self, speed_m_s: f32) -> bool {
        todo!()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PrndConfig {
    /// In D and R at a standstill.
    pub creep_throttle: f32,
    /// The creep has faded out at this speed.
    pub creep_max_speed_m_s: f32,
    /// The brake over this stops the creep.
    pub creep_max_brake: f32,
}

impl Default for PrndConfig {
    fn default() -> Self {
        Self {
            creep_throttle: DEFAULT_CREEP_THROTTLE,
            creep_max_speed_m_s: DEFAULT_CREEP_MAX_SPEED_M_S,
            creep_max_brake: DEFAULT_CREEP_MAX_BRAKE,
        }
    }
}

pub struct PrndSelector {
    pub config: PrndConfig,
    paddle_presses: PaddlePresses,
    lever: Lever,
    position: Prnd,
    /// Waiting for the car to slow down.
    pending_lever_move: Option<Prnd>,
}

impl PrndSelector {
    pub fn game_pedals(&self, controls: &Controls, car: &Car) -> GamePedals {
        todo!()
    }

    /// Park holds the game's handbrake.
    pub fn holds_handbrake(&self) -> bool {
        todo!()
    }
}

impl Shifter for PrndSelector {
    type Position = Prnd;

    fn update(&mut self, input: &ShifterInput, now: Instant) -> Prnd {
        todo!()
    }

    fn restart(&mut self, position: Prnd) {
        todo!()
    }
}
