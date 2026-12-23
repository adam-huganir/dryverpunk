//! The H-shifter.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;
use dryverpunk_logic::time::Since;

use super::input::Car;
use super::shifter::{Selection, Shifter, ShifterInput};

#[derive(Clone, Copy, Debug)]
pub struct LeverConfig {
    /// How long a gear must hold before it counts. Neutral counts at once.
    pub min_time_in_position: Duration,
    /// How long a gear must stay in before a high gear can follow it.
    pub min_time_before_high_gear: Duration,
}

impl Default for LeverConfig {
    fn default() -> Self {
        Self {
            min_time_in_position: Duration::from_millis(40),
            min_time_before_high_gear: Duration::from_millis(400),
        }
    }
}

/// The lever's moves, ignoring where it rested at the start.
#[derive(Default)]
pub struct Lever {
    raw_position: Since<Gear>,
    position: Option<Gear>,
}

impl Lever {
    /// The new position, on the tick the lever settles in it.
    pub fn moved(
        &mut self,
        raw_position: Option<Gear>,
        min_time_in_position: Duration,
        now: Instant,
    ) -> Option<Gear> {
        todo!()
    }

    pub fn restart(&mut self) {
        todo!()
    }
}

/// Lever positions that stand for 7th and up.
#[derive(Default)]
pub struct HighGears {
    current_gear: Since<u8>,
    /// The last forward gear that stayed in.
    last_stable_gear: Option<u8>,
}

impl HighGears {
    /// The gear a lever move into `position` means.
    pub fn resolve(&self, position: Gear, car: &Car) -> Gear {
        todo!()
    }

    pub fn track_engaged_gear(
        &mut self,
        engaged_forward_gear: Option<u8>,
        min_time_before_high_gear: Duration,
        now: Instant,
    ) {
        todo!()
    }
}

pub struct HShifter {
    pub config: LeverConfig,
    lever: Lever,
    high_gears: HighGears,
    gear: Gear,
}

impl HShifter {
    pub fn new(config: LeverConfig) -> Self {
        Self {
            config,
            lever: Lever::default(),
            high_gears: HighGears::default(),
            gear: Gear::Neutral,
        }
    }
}

impl Shifter for HShifter {
    type Position = Selection;

    fn update(&mut self, input: &ShifterInput, now: Instant) -> Selection {
        todo!()
    }

    fn restart(&mut self, position: Selection) {
        todo!()
    }
}
