use std::time::{Duration, Instant};

use dryverpunk_logic::time::Since;

/// The engine against the gear coming in, as shares of its range.
#[derive(Clone, Copy, Debug)]
pub struct RevMatchThrottle {
    /// Over the gear's speed is positive.
    pub rpm_error: f32,
    pub rev_rate_per_s: f32,
}

impl RevMatchThrottle {
    /// The throttle that brings the engine up.
    pub fn throttle(&self) -> f32 {
        todo!()
    }

    pub fn gear_should_wait(&self) -> bool {
        todo!()
    }
}

/// How long a gear coming in may wait for the engine.
#[derive(Default)]
pub struct GearEngageWait {
    engaging_gear: Since<u8>,
    below_matched_rpm: Since<bool>,
    started_above_matched_rpm: bool,
    max_wait_below_matched_rpm: Duration,
}

impl GearEngageWait {
    /// Whether it may still wait.
    pub fn update(
        &mut self,
        gear: u8,
        rpm_error: Option<f32>,
        throttle: f32,
        now: Instant,
    ) -> bool {
        todo!()
    }

    pub fn clear(&mut self) {
        todo!()
    }
}
