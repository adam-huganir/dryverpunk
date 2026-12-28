//! The clutch pedal and the automatic clutch.

use super::car::Car;
use super::input::{Axis, Controls};
use super::shifter::Source;
use crate::gearbox::clutch::ClutchMode::{Assisted, DualClutch, Strict};

const DEFAULT_CLUTCH_SLIP_RANGE: f32 = 0.2;
const DEFAULT_AUTO_CLUTCH_DISENGAGE_SPEED_M_S: f32 = 4.0;

/// Of the travel from the press point to the nearest end, so the pedal always opens and closes the
/// clutch all the way.
const MAX_SLIP_RANGE_AS_SHARE_OF_TRAVEL: f32 = 0.9;
const MIN_SLIP_RANGE: f32 = 0.01;

/// Braking harder than this opens the automatic clutch at any speed.
const HARD_BRAKE: f32 = 0.6;

/// How much the clutch does by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClutchMode {
    /// It opens when braking hard or stopping.
    Assisted,
    /// The driver does everything.
    Strict,
    /// The paddles: it opens when needed, and never stalls the engine.
    DualClutch,
}

impl ClutchMode {
    pub fn new(strict_clutch: bool, source: Source) -> Self {
        match (source, strict_clutch) {
            (Source::Paddles, _) => DualClutch,
            (Source::Lever, true) => Strict,
            (Source::Lever, false) => Assisted,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ClutchConfig {
    /// Travel either side of the pedal's press point where the clutch slips. Less near an end.
    pub slip_range: f32,
    /// Braking opens the automatic clutch under this speed.
    pub auto_clutch_disengage_speed_m_s: f32,
}

impl Default for ClutchConfig {
    fn default() -> Self {
        ClutchConfig {
            slip_range: DEFAULT_CLUTCH_SLIP_RANGE,
            auto_clutch_disengage_speed_m_s: DEFAULT_AUTO_CLUTCH_DISENGAGE_SPEED_M_S,
        }
    }
}

/// The clutch itself, whoever opens it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clutch {
    pub disengaged_by_pedal: bool,
    pub disengaged_automatically: bool,
    /// 0 open, 1 closed. `None` without the mod's own clutch.
    pub engagement: Option<f32>,
    /// `None` without the mod's own clutch.
    pub slip_state: Option<SlipState>,
}

impl Clutch {
    pub fn disengaged(&self) -> bool {
        self.disengaged_by_pedal || self.disengaged_automatically
    }

    // Never without the mod's own clutch.

    pub fn slipping(&self) -> bool {
        self.slip_state.is_some_and(|slip| slip.slipping)
    }

    pub fn engine_near_stall(&self) -> bool {
        self.slip_state.is_some_and(|slip| slip.engine_near_stall)
    }

    pub fn stalled_engine(&self) -> bool {
        self.slip_state.is_some_and(|slip| slip.stalled_engine)
    }
}

/// How far the clutch is engaged: 0 open, 1 closed.
pub fn engagement(pedal: &Axis, config: &ClutchConfig) -> f32 {
    let press_point = pedal.config.press_point;
    let travel_to_nearest_end = press_point.min(1.0 - press_point);
    let slip_range = config
        .slip_range
        .min(travel_to_nearest_end * MAX_SLIP_RANGE_AS_SHARE_OF_TRAVEL)
        .max(MIN_SLIP_RANGE);
    ((press_point + slip_range - pedal.position()) / (2.0 * slip_range)).clamp(0.0, 1.0)
}

#[derive(Default)]
pub struct AutoClutch {
    /// After a hard brake.
    open_until_brake_released: bool,
}

impl AutoClutch {
    /// Whether the clutch should be open. `stall_speed_m_s`: the selected gear's.
    pub fn update(
        &mut self,
        controls: &Controls,
        car: &Car,
        stall_speed_m_s: Option<f32>,
        config: &ClutchConfig,
    ) -> bool {
        // At speed the gear stays in with the throttle pressed.
        let throttle_released = !controls.throttle.pressed();
        if controls.brake.position() > HARD_BRAKE {
            if throttle_released {
                self.open_until_brake_released = true;
            }
        } else if !controls.brake.pressed() {
            self.open_until_brake_released = false;
        }

        let disengage_speed_m_s = stall_speed_m_s
            .unwrap_or(0.0)
            .max(config.auto_clutch_disengage_speed_m_s);
        let handbrake_turn = controls.handbrake.pressed() && throttle_released;

        self.open_until_brake_released
            || handbrake_turn // not sure about this rule, revisit at some point
            || (controls.braking() && car.motion.speed_m_s.abs() < disengage_speed_m_s)
    }
}

/// How the mod's own slipping clutch left the engine last tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct SlipState {
    pub slipping: bool,
    /// It dragged the engine down to where it can stall.
    pub engine_near_stall: bool,
    /// It held the engine down until it died.
    pub stalled_engine: bool,
}
