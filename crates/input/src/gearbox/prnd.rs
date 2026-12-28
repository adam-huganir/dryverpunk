//! The PRND selector: the game shifts the forward gears.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;

use super::car::Car;
use super::input::Controls;
use super::lever::{DEFAULT_LEVER_MIN_TIME_IN_POSITION, Lever};
use super::pedals::GamePedals;
use super::refusal::{WRONG_WAY_SPEED_M_S, reverse_allowed};
use super::shifter::{PaddlePresses, Shifter, ShifterInput, Step};

/// Rolling faster than this, the selector starts in D or R.
const START_IN_GEAR_MIN_SPEED_M_S: f32 = 1.0;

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
    /// Where to start in a car: it keeps going the way it rolls.
    pub fn starting_at(speed_m_s: f32) -> Self {
        if speed_m_s > START_IN_GEAR_MIN_SPEED_M_S {
            Self::Drive
        } else if speed_m_s < -START_IN_GEAR_MIN_SPEED_M_S {
            Self::Reverse
        } else {
            Self::Neutral
        }
    }

    /// The H-shifter has no park.
    fn from_lever(position: Gear) -> Self {
        match position {
            Gear::Reverse => Self::Reverse,
            Gear::Neutral => Self::Neutral,
            Gear::Forward(_) => Self::Drive,
        }
    }

    fn step(self, step: Step) -> Self {
        match (self, step) {
            (Self::Park, Step::Up) => Self::Reverse,
            (Self::Reverse, Step::Up) => Self::Neutral,
            (Self::Neutral | Self::Drive, Step::Up) => Self::Drive,
            (Self::Drive, Step::Down) => Self::Neutral,
            (Self::Neutral, Step::Down) => Self::Reverse,
            (Self::Reverse | Self::Park, Step::Down) => Self::Park,
        }
    }

    /// The car is slow enough to go into this position.
    fn allowed_at(self, speed_m_s: f32) -> bool {
        match self {
            Self::Park => speed_m_s.abs() < WRONG_WAY_SPEED_M_S,
            Self::Reverse => reverse_allowed(speed_m_s),
            Self::Neutral | Self::Drive => true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PrndConfig {
    /// How long the lever must hold a gear before it counts. Neutral counts at once.
    pub lever_min_time_in_position: Duration,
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
            lever_min_time_in_position: DEFAULT_LEVER_MIN_TIME_IN_POSITION,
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
    /// In neutral.
    pub fn new(config: PrndConfig) -> Self {
        Self {
            config,
            paddle_presses: PaddlePresses::default(),
            lever: Lever::default(),
            position: Prnd::Neutral,
            pending_lever_move: None,
        }
    }

    pub fn game_pedals(&self, controls: &Controls, car: &Car) -> GamePedals {
        let speed_m_s = car.motion.speed_m_s;
        let throttle = match self.position {
            Prnd::Park => return GamePedals::default(),
            Prnd::Neutral => 0.0,
            Prnd::Reverse => controls
                .throttle
                .max(self.creep_throttle(controls, -speed_m_s)),
            Prnd::Drive => controls
                .throttle
                .max(self.creep_throttle(controls, speed_m_s)),
        };
        let in_reverse = self.position == Prnd::Reverse;
        GamePedals::from_pedals(throttle, controls.brake, in_reverse, speed_m_s)
    }

    /// Like a torque converter's: all of it rolling against the gear.
    fn creep_throttle(&self, controls: &Controls, speed_along_gear_m_s: f32) -> f32 {
        if controls.handbrake || controls.brake > self.config.creep_max_brake {
            return 0.0;
        }
        let share_of_max_speed = speed_along_gear_m_s / self.config.creep_max_speed_m_s;
        self.config.creep_throttle * (1.0 - share_of_max_speed).clamp(0.0, 1.0)
    }

    /// Park holds the game's handbrake.
    pub fn holds_handbrake(&self) -> bool {
        self.position == Prnd::Park
    }
}

impl Shifter for PrndSelector {
    type Position = Prnd;

    fn update(&mut self, input: &ShifterInput, now: Instant) -> Prnd {
        let speed_m_s = input.car.motion.speed_m_s;
        let lever_position = self.lever.moved(
            input.controls.raw_lever_position,
            self.config.lever_min_time_in_position,
            now,
        );
        if let Some(position) = lever_position {
            self.pending_lever_move = Some(Prnd::from_lever(position));
        }
        if let Some(position) = self.pending_lever_move
            && position.allowed_at(speed_m_s)
        {
            self.position = position;
            self.pending_lever_move = None;
        }

        if let Some(step) = self.paddle_presses.update(input.controls) {
            // Even a refused press overrides the waiting lever move.
            self.pending_lever_move = None;
            let position = self.position.step(step);
            if position.allowed_at(speed_m_s) {
                self.position = position;
            }
        }
        self.position
    }

    /// The lever is ignored until it moves.
    fn restart(&mut self, position: Prnd) {
        self.position = position;
        self.lever.restart();
        self.pending_lever_move = None;
    }
}
