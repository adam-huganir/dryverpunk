//! What stalls the engine.

use std::time::{Duration, Instant};

use dryverpunk_logic::car::EngineSpec;

pub use dryverpunk_core::gearbox::StallCause;

use super::car::Car;
use super::clutch::ClutchMode;
use super::input::Controls;
use super::refusal::Refused;

const DEFAULT_STALL_MAX_SHARE_OF_MIN_SPEED: f32 = 0.5;
const DEFAULT_STALL_MIN_THROTTLE: f32 = 0.05;
const DEFAULT_STALL_MARGIN_OVER_IDLE: f32 = 0.05;
const DEFAULT_STALL_HELD_STILL_TIME: Duration = Duration::from_millis(1000);

#[derive(Clone, Copy, Debug)]
pub struct StallConfig {
    /// The highest stall speed.
    pub max_share_of_min_speed: f32,
    /// The driver wants the push at idle: the gear stalls later over this.
    pub min_throttle: f32,
    /// Without it, the gear stalls this far over idle, as a share of the engine's range.
    pub margin_over_idle: f32,
    /// How long the car can be held still in gear with strict clutch.
    pub held_still_time: Duration,
}

impl Default for StallConfig {
    fn default() -> Self {
        Self {
            max_share_of_min_speed: DEFAULT_STALL_MAX_SHARE_OF_MIN_SPEED,
            min_throttle: DEFAULT_STALL_MIN_THROTTLE,
            margin_over_idle: DEFAULT_STALL_MARGIN_OVER_IDLE,
            held_still_time: DEFAULT_STALL_HELD_STILL_TIME,
        }
    }
}

/// The speed a forward gear stalls under. `None` never stalls.
pub fn stall_speed_for(
    gear: u8,
    throttle: f32,
    clutch_mode: ClutchMode,
    car: &Car,
    config: &StallConfig,
) -> Option<f32> {
    let gearbox = car.gearbox();
    let spec = gearbox.spec_for(gear)?;
    let min_speed_m_s = Some(spec.min_speed_m_s).filter(|speed| speed.is_finite())?;
    if clutch_mode == ClutchMode::Strict {
        return Some(min_speed_m_s);
    }
    let max_stall_speed_m_s = min_speed_m_s * config.max_share_of_min_speed;

    let EngineSpec {
        idle_rpm, max_rpm, ..
    } = car.engine.spec;
    let Some(idle_speed_m_s) = gearbox.speed_for(gear, idle_rpm).filter(|_| idle_rpm > 0.0) else {
        return Some(max_stall_speed_m_s);
    };
    let pushes_at_idle = idle_speed_m_s > 0.0;
    let stall_speed_m_s = match (throttle > config.min_throttle, pushes_at_idle) {
        (true, true) => idle_speed_m_s,
        (true, false) => return None,
        (false, true) => {
            let stall_rpm = idle_rpm + config.margin_over_idle * (max_rpm - idle_rpm);
            gearbox.speed_for(gear, stall_rpm)?
        }
        // The game's line isn't a gear ratio here, so one through 0.
        (false, false) => idle_rpm / spec.max_rpm * spec.max_speed_m_s,
    };
    Some(stall_speed_m_s.min(max_stall_speed_m_s))
}

pub struct StallInput<'a> {
    pub refused: Option<Refused>,
    pub clutch_mode: ClutchMode,
    pub controls: &'a Controls,
    pub car: &'a Car,
}

#[derive(Default)]
pub struct StallCheck {
    /// In gear with the clutch engaged, not moving.
    held_still_in_gear_since: Option<Instant>,
}

impl StallCheck {
    /// The first cause that applies.
    pub fn update(
        &mut self,
        input: &StallInput,
        config: &StallConfig,
        now: Instant,
    ) -> Option<StallCause> {
        todo!()
    }

    fn rolling_against_gear(input: &StallInput) -> bool {
        todo!()
    }

    fn stopped_in_gear(&mut self, input: &StallInput, config: &StallConfig, now: Instant) -> bool {
        todo!()
    }

    fn too_slow_for_gear(input: &StallInput, config: &StallConfig) -> bool {
        todo!()
    }
}
