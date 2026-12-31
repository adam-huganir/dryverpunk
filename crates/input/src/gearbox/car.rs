//! The car, laid out like a real one.

use std::ops::Deref;

use dryverpunk_core::input::Gear;
use dryverpunk_logic::car::GearSpec;

use super::clutch::Clutch;
use super::engine::Engine;

/// Rolling against a gear faster than this is too fast for it.
const WRONG_WAY_SPEED_M_S: f32 = 1.0;
/// Under this speed the car counts as standing still.
const STANDSTILL_MAX_SPEED_M_S: f32 = 0.3;

#[derive(Default)]
pub struct Car {
    pub motion: Motion,
    pub engine: Engine,
    pub drivetrain: Drivetrain,
    /// Held by the game, e.g. at a checkpoint or drop-off.
    pub force_braking: bool,
}

impl Car {
    pub fn engine(&self) -> InCar<'_, Engine> {
        self.with(&self.engine)
    }

    pub fn drivetrain(&self) -> InCar<'_, Drivetrain> {
        self.with(&self.drivetrain)
    }

    pub fn clutch(&self) -> InCar<'_, Clutch> {
        self.with(&self.drivetrain.clutch)
    }

    pub fn gearbox(&self) -> InCar<'_, Gearbox> {
        self.with(&self.drivetrain.gearbox)
    }

    fn with<'a, Part>(&'a self, part: &'a Part) -> InCar<'a, Part> {
        InCar { car: self, part }
    }
}

/// A part of the car that can reach the rest of it.
pub struct InCar<'a, Part> {
    pub car: &'a Car,
    part: &'a Part,
}

impl<Part> Deref for InCar<'_, Part> {
    type Target = Part;

    fn deref(&self) -> &Part {
        self.part
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    /// The game's own reading. Forward is positive.
    pub speed_m_s: f32,
    /// Nose up is positive.
    pub pitch_rad: Option<f32>,
}

impl Motion {
    /// Rolling the wrong way for `gear`, too fast for it to go in. An unknown speed isn't.
    pub fn rolling_against(&self, gear: Gear) -> bool {
        match gear {
            Gear::Reverse => self.speed_m_s > WRONG_WAY_SPEED_M_S,
            Gear::Forward(_) => self.speed_m_s < -WRONG_WAY_SPEED_M_S,
            Gear::Neutral => false,
        }
    }

    pub fn standing_still(&self) -> bool {
        self.speed_m_s.abs() < STANDSTILL_MAX_SPEED_M_S
    }
}

#[derive(Default)]
pub struct Drivetrain {
    pub clutch: Clutch,
    pub gearbox: Gearbox,
}

pub struct Gearbox {
    /// Forward gears, first to top.
    pub gears: Vec<GearSpec>,
    /// Stays in with the clutch disengaged. Neutral after a refused gear.
    pub current_gear: Gear,
    /// Kept through neutral and reverse.
    pub last_forward_gear: Option<u8>,
}

impl Default for Gearbox {
    fn default() -> Self {
        Self {
            gears: Vec::new(),
            current_gear: Gear::Neutral,
            last_forward_gear: None,
        }
    }
}
