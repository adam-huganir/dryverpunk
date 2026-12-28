//! What every shifter has in common.

use std::time::Instant;

use super::car::Car;
use super::control::DrivetrainConfig;
use super::input::Controls;
use dryverpunk_core::input::Gear;

pub struct ShifterInput<'a> {
    pub controls: &'a Controls,
    pub car: &'a Car,
    pub config: &'a DrivetrainConfig,
    /// The paddles are menu buttons.
    pub menu_open: bool,
}

/// The H-shifter, the paddles and the PRND selector.
pub trait Shifter {
    type Position;

    fn update(&mut self, input: &ShifterInput, now: Instant) -> Self::Position;

    /// Starts again from `position`: another car, or just switched on.
    fn restart(&mut self, position: Self::Position);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Lever,
    Paddles,
}

/// The gear a manual shifter picks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Selection {
    pub gear: Gear,
    pub source: Source,
}

impl Selection {
    pub fn from_lever(&self) -> bool {
        self.source == Source::Lever
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Up,
    Down,
}
