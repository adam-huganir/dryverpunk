use std::time::{Duration, Instant};

use dryverpunk_logic::time::Since;

use super::MATCHED_RPM_MARGIN;
use crate::gearbox::input::Controls;

// Shares of the engine's range below the gear's speed.

/// Further below than this gets full throttle.
const FULL_THROTTLE_MIN_REVS_NEEDED: f32 = 0.20;
/// A gear can go in this far below: a light tug of engine braking, where above would push.
const GEAR_ENGAGE_MAX_REVS_NEEDED: f32 = 0.10;

/// The least throttle that gets the engine rising.
const MIN_REV_UP_THROTTLE: f32 = 0.3;
/// The engine counts as rising from this rate.
const RISING_MIN_REV_RATE_PER_S: f32 = 0.5;
/// A faster change is a jump in the reading.
const MAX_REV_RATE_PER_S: f32 = 5.0;

// The engine keeps going after the throttle changes, so it is judged by where it will be.

const REV_UP_LOOKAHEAD_S: f32 = 0.10;
const GEAR_ENGAGE_LOOKAHEAD_S: f32 = 0.05;
/// While it falls, for both.
const FALLING_LOOKAHEAD_S: f32 = 0.10;

/// The game takes the gear at the engine speed written while it was out, so it needs a moment.
const MAX_WAIT_FOR_RPM_WRITE: Duration = Duration::from_millis(80);
/// For an engine that was above the gear's speed from the start, with the throttle released.
const MAX_WAIT_FOR_FALLING_RPM: Duration = Duration::from_millis(500);
/// In all, when the engine crosses the gear's speed and the wait starts over.
const MAX_GEAR_ENGAGE_WAIT: Duration = Duration::from_millis(750);

/// For a rev-up of up to `SHORT_REV_UP_MAX_REVS_NEEDED`, growing to `LONG_REV_UP_WAIT`.
const SHORT_REV_UP_WAIT: Duration = Duration::from_millis(120);
const LONG_REV_UP_WAIT: Duration = Duration::from_millis(250);
const SHORT_REV_UP_MAX_REVS_NEEDED: f32 = 0.20;
const LONG_REV_UP_MIN_REVS_NEEDED: f32 = 0.60;

/// The engine against the gear coming in, as shares of its range.
#[derive(Clone, Copy, Debug)]
pub struct RevMatchThrottle {
    /// Over the gear's speed is positive.
    pub rpm_error: f32,
    pub rev_rate_per_s: f32,
}

impl RevMatchThrottle {
    /// The throttle that revs the engine up to the gear: a blip.
    pub fn throttle(&self) -> f32 {
        if self.revs_needed_after(REV_UP_LOOKAHEAD_S) > FULL_THROTTLE_MIN_REVS_NEEDED {
            return 1.0;
        }
        let revs_needed = self.revs_needed_after(0.0);
        let rising = self.rev_rate_per_s >= RISING_MIN_REV_RATE_PER_S;
        if rising || revs_needed <= GEAR_ENGAGE_MAX_REVS_NEEDED {
            return 0.0;
        }
        let share_of_full_throttle = (revs_needed - GEAR_ENGAGE_MAX_REVS_NEEDED)
            / (FULL_THROTTLE_MIN_REVS_NEEDED - GEAR_ENGAGE_MAX_REVS_NEEDED);
        (MIN_REV_UP_THROTTLE + share_of_full_throttle * (1.0 - MIN_REV_UP_THROTTLE)).min(1.0)
    }

    pub fn gear_should_wait(&self) -> bool {
        self.rpm_error > MATCHED_RPM_MARGIN
            || self.revs_needed_after(GEAR_ENGAGE_LOOKAHEAD_S) > GEAR_ENGAGE_MAX_REVS_NEEDED
    }

    /// How far below the gear's speed the engine will be. `lookahead_s`: for a rising engine.
    fn revs_needed_after(&self, lookahead_s: f32) -> f32 {
        let rev_rate_per_s = self
            .rev_rate_per_s
            .clamp(-MAX_REV_RATE_PER_S, MAX_REV_RATE_PER_S);
        let lookahead_s = if rev_rate_per_s < 0.0 {
            FALLING_LOOKAHEAD_S
        } else {
            lookahead_s
        };
        -(self.rpm_error + rev_rate_per_s * lookahead_s)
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
    /// Whether it may still wait. `rpm_error`: `None` with an unknown engine speed.
    pub fn update(
        &mut self,
        gear: u8,
        rpm_error: Option<f32>,
        controls: &Controls,
        now: Instant,
    ) -> bool {
        if self.engaging_gear.update(gear, now) {
            self.below_matched_rpm.clear();
            self.started_above_matched_rpm = rpm_error.is_some_and(|error| error > 0.0);
        }
        let revs_needed = rpm_error.map(|error| -error).filter(|below| *below > 0.0);
        // Starts over for a new gear, and when the engine crosses the gear's speed.
        let wait_restarted = self.below_matched_rpm.update(revs_needed.is_some(), now);
        if wait_restarted && let Some(revs_needed) = revs_needed {
            self.max_wait_below_matched_rpm = Self::rev_up_wait(revs_needed);
        }

        let waits_for_falling_rpm =
            rpm_error.is_some() && self.started_above_matched_rpm && !controls.throttle.pressed();
        let max_wait = if revs_needed.is_some() {
            self.max_wait_below_matched_rpm
        } else if waits_for_falling_rpm {
            MAX_WAIT_FOR_FALLING_RPM
        } else {
            MAX_WAIT_FOR_RPM_WRITE
        };
        let waited = |since: Option<Duration>| since.unwrap_or_default();
        waited(self.below_matched_rpm.elapsed(now)) < max_wait
            && waited(self.engaging_gear.elapsed(now)) < MAX_GEAR_ENGAGE_WAIT
    }

    /// No gear is coming in.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The further below, the longer it gets to rev up.
    fn rev_up_wait(revs_needed: f32) -> Duration {
        let share_of_long_rev_up = (revs_needed - SHORT_REV_UP_MAX_REVS_NEEDED)
            / (LONG_REV_UP_MIN_REVS_NEEDED - SHORT_REV_UP_MAX_REVS_NEEDED);
        SHORT_REV_UP_WAIT
            + (LONG_REV_UP_WAIT - SHORT_REV_UP_WAIT).mul_f32(share_of_long_rev_up.clamp(0.0, 1.0))
    }
}
