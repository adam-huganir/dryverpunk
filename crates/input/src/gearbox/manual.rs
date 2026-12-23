//! The manual gearbox: every rule, in order.

use std::time::Instant;

use dryverpunk_core::input::Gear;

use super::clutch::{AutoClutch, ClutchConfig, ClutchPedal, SlipState};
use super::engine::{Engine, StartedBy};
use super::hold::{HillStartConfig, StandstillHold};
use super::input::{Car, Controls};
use super::refusal::{RefusalConfig, Refusals, Refused};
use super::shifter::{Selection, Shifter};
use super::stall::{StallCheck, StallConfig};
use super::starter::{PushStart, StarterConfig};

#[derive(Clone, Copy, Debug, Default)]
pub struct GearboxConfig {
    pub strict_clutch: bool,
    pub clutch: ClutchConfig,
    pub refusal: RefusalConfig,
    pub stall: StallConfig,
    pub starter: StarterConfig,
    pub hill_start: HillStartConfig,
}

pub struct ManualGearbox {
    pub config: GearboxConfig,
    shifter: Box<dyn Shifter<Position = Selection>>,
    clutch_pedal: ClutchPedal,
    auto_clutch: AutoClutch,
    refusals: Refusals,
    stall_check: StallCheck,
    push_start: PushStart,
    engine: Engine,
    standstill_hold: StandstillHold,
    /// Kept through neutral.
    last_non_neutral_gear: Gear,
}

/// What to do with the car this tick.
#[derive(Clone, Copy, Debug)]
pub struct Decision {
    pub selection: Selection,
    /// `None` in neutral, with the clutch disengaged or stalled.
    pub engaged_gear: Option<Gear>,
    pub last_non_neutral_gear: Gear,
    pub refused: Option<Refused>,
    pub clutch_disengaged: bool,
    pub holding: bool,
    pub started_by: Option<StartedBy>,
}

impl ManualGearbox {
    /// `slip_state`: from the mod's own clutch, `None` without it.
    pub fn update(
        &mut self,
        controls: &Controls,
        car: &Car,
        slip_state: Option<SlipState>,
        now: Instant,
    ) -> Decision {
        todo!("shifter, refusals, clutch, stall, engine, hold")
    }

    /// Another car, or just switched on.
    pub fn restart(&mut self, selection: Selection) {
        todo!()
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }
}
