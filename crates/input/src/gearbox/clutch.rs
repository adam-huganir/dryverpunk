//! The clutch pedal and the automatic clutch.

use super::input::{Car, Controls};
use super::shifter::Source;
use crate::gearbox::clutch::ClutchMode::{Assisted, DualClutch, Strict};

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
        match (strict_clutch, source) {
            (true, Source::Paddles) => DualClutch,
            (true, Source::Lever) => Strict,
            (false, _) => Assisted,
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
            pedal_engage_point: 0.5,
            pedal_release_margin: 0.08,
            slip_range: 0.2,
            auto_clutch_disengage_speed_m_s: 4.0,
        }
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
                    .min(config.pedal_engage_point / 2.0)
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
    /// Whether it is open. `stall_speed_m_s`: the selected gear's.
    pub fn update(
        &mut self,
        controls: &Controls,
        car: &Car,
        stall_speed_m_s: Option<f32>,
        config: &ClutchConfig,
    ) -> bool {
        todo!()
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
