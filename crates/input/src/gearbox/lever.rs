//! The H-shifter.

use std::time::{Duration, Instant};

use super::car::Car;
use super::shifter::{Selection, Shifter, ShifterInput, Source};
use dryverpunk_core::input::Gear;
use dryverpunk_logic::time::Since;

pub(super) const DEFAULT_LEVER_MIN_TIME_IN_POSITION: Duration = Duration::from_millis(40);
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
    selection: Selection,
    last_forward_gear: Since<Option<u8>>,
    /// The last forward gear that stayed in.
    last_stable_gear: Option<u8>,
}

impl HShifter {
    /// In neutral.
    pub fn new(config: LeverConfig, n_forward_gears: u8) -> Self {
        Self {
            config,
            n_forward_gears,
            lever: Lever::default(),
            selection: Selection {
                gear: Gear::Neutral,
                source: Source::Lever,
            },
            last_forward_gear: Since::default(),
            last_stable_gear: None,
        }
    }

    /// The gear the lever moved into, on the tick it does. Call it every tick.
    pub fn moved(&mut self, input: &ShifterInput, now: Instant) -> Option<Gear> {
        self.track_stable_gear(input.car.gearbox().last_forward_gear, now);
        let position = self.lever.moved(
            input.controls.raw_lever_position,
            self.config.min_time_in_position,
            now,
        )?;
        Some(self.gear_for(position, input))
    }

    /// The gear a lever move into `position` means: past the shifter's top gear, 1 can stand
    /// for the next one.
    fn gear_for(&self, position: Gear, input: &ShifterInput) -> Gear {
        let min_speed_factor = if input.config.strict_clutch {
            1.0
        } else {
            input.config.stall.max_share_of_min_speed
        };
        let car = input.car;
        match position {
            Gear::Reverse | Gear::Neutral => position,
            Gear::Forward(gear) => {
                let high_gear = gear + self.n_forward_gears;
                let next_to_last_gear = self
                    .last_stable_gear
                    .is_some_and(|last_gear| last_gear.abs_diff(high_gear) == 1);
                if high_gear <= car.gearbox().top_gear()
                    && next_to_last_gear
                    && fits_speed(high_gear, min_speed_factor, car)
                    && !fits_speed(gear, min_speed_factor, car)
                {
                    Gear::Forward(high_gear)
                } else {
                    position
                }
            }
        }
    }

    fn track_stable_gear(&mut self, last_forward_gear: Option<u8>, now: Instant) {
        self.last_forward_gear.update(last_forward_gear, now);
        let stayed_in = self
            .last_forward_gear
            .elapsed(now)
            .is_some_and(|time| time >= self.config.min_time_before_high_gear);
        if stayed_in {
            self.last_stable_gear = last_forward_gear;
        }
    }
}

impl Shifter for HShifter {
    type Position = Selection;

    fn update(&mut self, input: &ShifterInput, now: Instant) -> Selection {
        if let Some(gear) = self.moved(input, now) {
            self.selection = Selection {
                gear,
                source: Source::Lever,
            };
        }
        self.selection
    }

    /// The lever is ignored until it moves.
    fn restart(&mut self, position: Selection) {
        self.selection = position;
        self.lever.restart();
        self.last_forward_gear.clear();
        self.last_stable_gear = None;
    }
}

/// Between the gear's minimum speed, times `min_speed_factor`, and its top speed. An unknown
/// speed is no limit.
fn fits_speed(gear: u8, min_speed_factor: f32, car: &Car) -> bool {
    let gearbox = car.gearbox();
    let speed_m_s = car.motion.speed_m_s.abs();
    let min_speed_m_s = gearbox
        .spec_for(gear)
        .map(|spec| spec.min_speed_m_s)
        .filter(|speed| speed.is_finite());

    min_speed_m_s.is_none_or(|min| speed_m_s >= min * min_speed_factor)
        && gearbox
            .top_speed_for(gear)
            .is_none_or(|top| speed_m_s <= top)
}
