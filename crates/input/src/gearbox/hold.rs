//! Holding a stopped car still.

use std::time::{Duration, Instant};

use super::car::Car;
use super::input::Controls;

const DEFAULT_HILL_START_MAX_HOLD_TIME: Duration = Duration::from_secs(2);
const DEFAULT_HILL_START_MIN_SLOPE_RAD: f32 = 0.03;
const DEFAULT_HILL_START_RELEASE_AT_CLUTCH_ENGAGEMENT: f32 = 0.1;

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
            max_hold_time: DEFAULT_HILL_START_MAX_HOLD_TIME,
            min_slope_rad: DEFAULT_HILL_START_MIN_SLOPE_RAD,
            release_at_clutch_engagement: DEFAULT_HILL_START_RELEASE_AT_CLUTCH_ENGAGEMENT,
        }
    }
}

#[derive(Default)]
pub struct StandstillHold {
    holding: bool,
    hill_hold_until: Option<Instant>,
}

impl StandstillHold {
    pub fn update(
        &mut self,
        controls: &Controls,
        car: &Car,
        config: &HillStartConfig,
        now: Instant,
    ) -> bool {
        todo!()
    }

    fn hill_start(
        &mut self,
        controls: &Controls,
        car: &Car,
        config: &HillStartConfig,
        now: Instant,
    ) -> bool {
        todo!()
    }
}
