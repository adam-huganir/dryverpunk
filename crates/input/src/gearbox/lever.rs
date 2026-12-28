//! The H-shifter.

use std::time::{Duration, Instant};

use super::shifter::{Selection, Shifter, ShifterInput};
use dryverpunk_core::input::Gear;
use dryverpunk_logic::time::Since;

const DEFAULT_LEVER_MIN_TIME_IN_POSITION: Duration = Duration::from_millis(40);
const DEFAULT_LEVER_MIN_TIME_BEFORE_HIGH_GEAR: Duration = Duration::from_millis(400);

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
            min_time_in_position: DEFAULT_LEVER_MIN_TIME_IN_POSITION,
            min_time_before_high_gear: DEFAULT_LEVER_MIN_TIME_BEFORE_HIGH_GEAR,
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
        let raw_position = raw_position?;
        self.raw_position.update(raw_position, now);
        let Some(position) = self.position else {
            self.position = Some(raw_position);
            return None;
        };
        let settled = raw_position == Gear::Neutral
            || self
                .raw_position
                .elapsed(now)
                .is_some_and(|time| time >= min_time_in_position);
        if !settled || raw_position == position {
            return None;
        }
        self.position = Some(raw_position);
        self.position
    }

    pub fn restart(&mut self) {
        *self = Self::default();
    }
}

pub struct HShifter {
    pub config: LeverConfig,
    /// On the shifter itself: 6, or 7 on some.
    n_forward_gears: u8,
    lever: Lever,
    gear: Gear,
    last_forward_gear: Since<Option<u8>>,
    /// The last forward gear that stayed in.
    last_stable_gear: Option<u8>,
}

impl HShifter {
    pub fn new(config: LeverConfig, n_forward_gears: u8) -> Self {
        Self {
            config,
            n_forward_gears,
            lever: Lever::default(),
            gear: Gear::Neutral,
            last_forward_gear: Since::default(),
            last_stable_gear: None,
        }
    }

    /// The gear a lever move into `position` means: past the shifter's top gear, 1 can stand
    /// for the next one.
    fn gear_for(&self, position: Gear, input: &ShifterInput) -> Gear {
        let min_speed_factor = if input.config.strict_clutch {
            1.0
        } else {
            input.config.stall.max_share_of_min_speed
        };
        let n_car_gears = input.car.gearbox().top_gear();
        match position {
            Gear::Reverse | Gear::Neutral => position,
            Gear::Forward(p) => todo!(),
        }
    }

    fn track_stable_gear(&mut self, last_forward_gear: Option<u8>, now: Instant) {
        todo!()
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
