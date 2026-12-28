//! The clutch pedal and the automatic clutch.

use super::car::Car;
use super::input::Controls;
use super::shifter::Source;
use crate::gearbox::clutch::ClutchMode::{Assisted, DualClutch, Strict};

const DEFAULT_CLUTCH_PEDAL_ENGAGE_POINT: f32 = 0.5;
const DEFAULT_CLUTCH_PEDAL_RELEASE_MARGIN: f32 = 0.08;
const DEFAULT_CLUTCH_SLIP_RANGE: f32 = 0.2;
const DEFAULT_AUTO_CLUTCH_DISENGAGE_SPEED_M_S: f32 = 4.0;

/// So a low engage point can still be released.
const MAX_RELEASE_MARGIN_AS_SHARE_OF_ENGAGE_POINT: f32 = 0.5;

/// Braking harder than this opens the automatic clutch at any speed.
const HARD_BRAKE: f32 = 0.6;
/// Up to this the brake counts as released.
pub(crate) const RELEASED_BRAKE: f32 = 0.1;
/// Up to this the throttle counts as released.
const RELEASED_THROTTLE: f32 = 0.1;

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
    /// The pedal travel where it counts as engaged: the gear is out.
    pub pedal_engage_point: f32,
    /// It counts as released this far below that.
    pub pedal_release_margin: f32,
    /// Travel either side of `pedal_engage_point` where the clutch slips.
    pub slip_range: f32,
    /// Braking opens the automatic clutch under this speed.
    pub auto_clutch_disengage_speed_m_s: f32,
}

impl Default for ClutchConfig {
    fn default() -> Self {
        ClutchConfig {
            pedal_engage_point: DEFAULT_CLUTCH_PEDAL_ENGAGE_POINT,
            pedal_release_margin: DEFAULT_CLUTCH_PEDAL_RELEASE_MARGIN,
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
}

#[derive(Default)]
pub struct ClutchPedal {
    engaged: bool,
}

impl ClutchPedal {
    pub fn update(&mut self, pedal: f32, config: &ClutchConfig) -> bool {
        let threshold = if self.engaged {
            config.pedal_engage_point
                - config
                    .pedal_release_margin
                    .min(config.pedal_engage_point * MAX_RELEASE_MARGIN_AS_SHARE_OF_ENGAGE_POINT)
        } else {
            config.pedal_engage_point
        };
        self.engaged = pedal >= threshold;
        self.engaged
    }
}

/// How far the clutch is engaged: 0 open, 1 closed.
pub fn engagement(pedal: f32, config: &ClutchConfig) -> f32 {
    if pedal <= config.pedal_engage_point - config.slip_range {
        1.0
    } else if pedal >= config.pedal_engage_point + config.slip_range {
        0.0
    } else {
        (config.pedal_engage_point + config.slip_range - pedal) / (2.0 * config.slip_range)
    }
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
        let throttle_released = controls.throttle <= RELEASED_THROTTLE;
        if controls.brake > HARD_BRAKE {
            if throttle_released {
                self.open_until_brake_released = true;
            }
        } else if controls.brake <= RELEASED_BRAKE {
            self.open_until_brake_released = false;
        }

        let trying_to_stop = controls.brake > RELEASED_BRAKE || controls.handbrake;
        let disengage_speed_m_s = stall_speed_m_s
            .unwrap_or(0.0)
            .max(config.auto_clutch_disengage_speed_m_s);
        let handbrake_turn = controls.handbrake && throttle_released;

        self.open_until_brake_released
            || handbrake_turn // not sure about this rule, revisit at some point
            || (trying_to_stop && car.motion.speed_m_s.abs() < disengage_speed_m_s)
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
