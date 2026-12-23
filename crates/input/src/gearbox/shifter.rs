//! What every shifter has in common.

use std::time::Instant;

use super::input::{Car, Controls};
use super::refusal::RefusalConfig;
use super::stall::StallConfig;
use dryverpunk_core::input::Gear;

pub struct ShifterInput<'a> {
    pub controls: &'a Controls,
    pub car: &'a Car<'a>,
    /// By the pedal.
    pub clutch_disengaged: bool,
    pub refusal: &'a RefusalConfig,
    pub stall: &'a StallConfig,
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Up,
    Down,
}

/// Turns held paddles into one step per press.
#[derive(Default)]
pub struct PaddlePresses {
    up_held: bool,
    down_held: bool,
}

impl PaddlePresses {
    /// A press while a menu is open isn't a step, then or after it closes.
    pub fn update(&mut self, controls: &Controls) -> Option<Step> {
        let up_pressed = !self.up_held && controls.paddle_up;
        let down_pressed = !self.down_held && controls.paddle_down;
        self.up_held = controls.paddle_up;
        self.down_held = controls.paddle_down;
        if controls.menu_open {
            None
        } else if up_pressed {
            Some(Step::Up)
        } else if down_pressed {
            Some(Step::Down)
        } else {
            None
        }
    }
}
