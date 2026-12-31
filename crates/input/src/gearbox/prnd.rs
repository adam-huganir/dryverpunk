//! The PRND selector: the game shifts the forward gears.

use std::time::Instant;

use dryverpunk_core::input::Gear;

use super::car::{Car, Motion};
use super::input::Controls;
use super::lever::gear_in;
use super::pedals::GamePedals;
use super::shifter::{Shifter, ShifterInput, Step};

/// Rolling faster than this, the selector starts in D or R.
const START_IN_GEAR_MIN_SPEED_M_S: f32 = 1.0;
/// Park goes in under this speed.
const PARK_MAX_SPEED_M_S: f32 = 1.0;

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
    pub fn letter(self) -> char {
        match self {
            Self::Park => 'P',
            Self::Reverse => 'R',
            Self::Neutral => 'N',
            Self::Drive => 'D',
        }
    }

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

    /// Where to start when the driver takes the car over from autodrive: ready to go on.
    pub fn after_autodrive(speed_m_s: f32) -> Self {
        match Self::starting_at(speed_m_s) {
            Self::Reverse => Self::Reverse,
            Self::Park | Self::Neutral | Self::Drive => Self::Drive,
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
    fn allowed_at(self, motion: &Motion) -> bool {
        match self {
            Self::Park => motion.speed_m_s.abs() < PARK_MAX_SPEED_M_S,
            Self::Reverse => !motion.rolling_against(Gear::Reverse),
            Self::Neutral | Self::Drive => true,
        }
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
    position: Prnd,
    /// Waiting for the car to slow down.
    pending_lever_move: Option<Prnd>,
}

impl PrndSelector {
    /// In neutral.
    pub fn new(config: PrndConfig) -> Self {
        Self {
            config,
            position: Prnd::Neutral,
            pending_lever_move: None,
        }
    }

    pub fn position(&self) -> Prnd {
        self.position
    }

    pub fn game_pedals(&self, controls: &Controls, car: &Car) -> GamePedals {
        let speed_m_s = car.motion.speed_m_s;
        let throttle = match self.position {
            Prnd::Park => return GamePedals::default(),
            Prnd::Neutral => 0.0,
            Prnd::Reverse => controls
                .throttle
                .position()
                .max(self.creep_throttle(controls, car, -speed_m_s)),
            Prnd::Drive => controls
                .throttle
                .position()
                .max(self.creep_throttle(controls, car, speed_m_s)),
        };
        let in_reverse = self.position == Prnd::Reverse;
        GamePedals::from_pedals(throttle, controls.brake.position(), in_reverse, speed_m_s)
    }

    /// Like a torque converter's: all of it rolling against the gear.
    fn creep_throttle(&self, controls: &Controls, car: &Car, speed_along_gear_m_s: f32) -> f32 {
        if !car.engine.on
            || car.force_braking
            || controls.handbrake.pressed()
            || controls.brake.position() > self.config.creep_max_brake
        {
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

    fn update(&mut self, input: &ShifterInput, _: Instant) -> Prnd {
        let motion = &input.car.motion;
        let shifter = &input.controls.shifter;
        if shifter.changed() {
            self.pending_lever_move = Some(Prnd::from_lever(gear_in(shifter.pressed())));
        }
        if let Some(position) = self.pending_lever_move
            && position.allowed_at(motion)
        {
            self.position = position;
            self.pending_lever_move = None;
        }

        if let Some(step) = input.controls.shift_step(input.menu_open) {
            // Even a refused press overrides the waiting lever move.
            self.pending_lever_move = None;
            let position = self.position.step(step);
            if position.allowed_at(motion) {
                self.position = position;
            }
        }
        self.position
    }

    /// The lever is ignored until it moves.
    fn restart(&mut self, position: Prnd) {
        self.position = position;
        self.pending_lever_move = None;
    }
}
