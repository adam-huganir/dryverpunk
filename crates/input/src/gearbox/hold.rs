//! Holding a stopped car still.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;

use super::input::{Car, Controls};

#[derive(Clone, Copy, Debug)]
pub struct HillStartConfig {
    pub enabled: bool,
    pub max_hold_time: Duration,
    pub min_slope_rad: f32,
    pub release_at_clutch_engagement: f32,
}

impl Default for HillStartConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_hold_time: Duration::from_secs(2),
            min_slope_rad: 0.03,
            release_at_clutch_engagement: 0.1,
        }
    }
}

pub struct StandstillHoldInput<'a> {
    pub gear: Gear,
    /// Neutral, the clutch, a refusal or a stall.
    pub gear_not_engaged: bool,
    /// With the clutch engaged.
    pub stalled_in_gear: bool,
    pub clutch_disengaged: bool,
    /// `None` without the mod's own clutch.
    pub clutch_engagement: Option<f32>,
    pub controls: &'a Controls,
    pub car: &'a Car<'a>,
}

#[derive(Default)]
pub struct StandstillHold {
    holding: bool,
    hill_hold_until: Option<Instant>,
}

impl StandstillHold {
    pub fn update(
        &mut self,
        input: &StandstillHoldInput,
        config: &HillStartConfig,
        now: Instant,
    ) -> bool {
        todo!()
    }

    fn hill_start(
        &mut self,
        input: &StandstillHoldInput,
        config: &HillStartConfig,
        now: Instant,
    ) -> bool {
        todo!()
    }
}
