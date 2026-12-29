//! The H-shifter.

use std::time::{Duration, Instant};

use super::gear_table::ForwardGear;
use super::shifter::{Selection, Shifter, ShifterInput, Source};
use dryverpunk_core::input::Gear;
use dryverpunk_logic::time::Since;

const DEFAULT_LEVER_MIN_TIME_BEFORE_HIGH_GEAR: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Debug)]
pub struct LeverConfig {
    /// How long a gear must stay in before a high gear can follow it.
    pub min_time_before_high_gear: Duration,
}

impl Default for LeverConfig {
    fn default() -> Self {
        Self {
            min_time_before_high_gear: DEFAULT_LEVER_MIN_TIME_BEFORE_HIGH_GEAR,
        }
    }
}

/// The gear in an H-shifter's gate, counted as in [`Controls::shifter`].
///
/// [`Controls::shifter`]: super::input::Controls::shifter
pub fn gear_in(gate: Option<usize>) -> Gear {
    match gate {
        None => Gear::Neutral,
        Some(0) => Gear::Reverse,
        Some(gate) => Gear::Forward(gate as u8),
    }
}

pub struct HShifter {
    pub config: LeverConfig,
    /// On the shifter itself: 6, or 7 on some.
    n_forward_gears: u8,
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
        let shifter = &input.controls.shifter;
        shifter
            .changed()
            .then(|| self.gear_for(gear_in(shifter.pressed()), input))
    }

    /// The gear a lever move into `position` means: past the shifter's top gear, 1 can stand
    /// for the next one.
    fn gear_for(&self, position: Gear, input: &ShifterInput) -> Gear {
        let min_speed_factor = if input.config.strict_clutch {
            input.config.stall.strict_share_of_min_speed
        } else {
            input.config.stall.max_share_of_min_speed
        };
        let gearbox = input.car.gearbox();
        match position {
            Gear::Reverse | Gear::Neutral => position,
            Gear::Forward(gear) => {
                let high_gear = gear + self.n_forward_gears;
                let next_to_last_gear = self
                    .last_stable_gear
                    .is_some_and(|last_gear| last_gear.abs_diff(high_gear) == 1);
                if next_to_last_gear
                    && gearbox
                        .gear(high_gear)
                        .is_some_and(|gear| gear.fits_speed(min_speed_factor))
                    && gearbox
                        .gear(gear)
                        .is_some_and(|gear| !gear.fits_speed(min_speed_factor))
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
        self.last_forward_gear.clear();
        self.last_stable_gear = None;
    }
}

impl ForwardGear<'_> {
    /// Whether the car's speed is between its minimum speed, times `min_speed_factor`, and its
    /// top speed. An unknown one is no limit.
    pub fn fits_speed(&self, min_speed_factor: f32) -> bool {
        let speed_m_s = self.car.motion.speed_m_s.abs();
        let min_speed_m_s = Some(self.spec.min_speed_m_s).filter(|speed| speed.is_finite());

        min_speed_m_s.is_none_or(|min| speed_m_s >= min * min_speed_factor)
            && self.top_speed().is_none_or(|top| speed_m_s <= top)
    }
}
