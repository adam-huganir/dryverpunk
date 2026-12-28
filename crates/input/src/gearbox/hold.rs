//! Holding a stopped car still.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;

use super::car::Car;
use super::clutch::RELEASED_BRAKE;
use super::engine::EngineState;
use super::input::Controls;

/// The hold starts under this speed.
const HOLD_MAX_SPEED_M_S: f32 = 0.3;
/// A held car is let go from this speed.
const HOLD_RELEASE_SPEED_M_S: f32 = 1.0;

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
    /// Whether to hold the car. `game_gear`: the gear driving it.
    pub fn update(
        &mut self,
        game_gear: Option<Gear>,
        controls: &Controls,
        car: &Car,
        config: &HillStartConfig,
        now: Instant,
    ) -> bool {
        // Before `holding` changes: it needs last tick's.
        let hill_start = self.hill_start(controls, car, config, now);
        let braking = controls.brake > RELEASED_BRAKE || controls.handbrake;
        let max_speed_m_s = if self.holding {
            HOLD_RELEASE_SPEED_M_S
        } else {
            HOLD_MAX_SPEED_M_S
        };

        self.holding = game_gear.is_none()
            && (braking || hill_start || Self::dead_engine_in_gear(car))
            && car.motion.speed_m_s.abs() < max_speed_m_s;
        self.holding
    }

    /// The hold stays on for a while after the brake, uphill with the clutch pedal down.
    fn hill_start(
        &mut self,
        controls: &Controls,
        car: &Car,
        config: &HillStartConfig,
        now: Instant,
    ) -> bool {
        let clutch = car.clutch();
        let clutch_open = clutch.disengaged_by_pedal
            && clutch
                .engagement
                .is_none_or(|engagement| engagement < config.release_at_clutch_engagement);
        let can_hold = config.enabled
            && self.holding
            && Self::uphill(car, config)
            && clutch_open
            && !controls.handbrake;

        if !can_hold {
            self.hill_hold_until = None;
        } else if controls.brake > RELEASED_BRAKE {
            self.hill_hold_until = Some(now + config.max_hold_time);
        }
        self.hill_hold_until.is_some_and(|until| now < until)
    }

    /// Uphill for the gear.
    fn uphill(car: &Car, config: &HillStartConfig) -> bool {
        let Some(pitch_rad) = car.motion.pitch_rad else {
            return false;
        };
        match car.gearbox().current_gear {
            Gear::Forward(_) => pitch_rad > config.min_slope_rad,
            Gear::Reverse => pitch_rad < -config.min_slope_rad,
            Gear::Neutral => false,
        }
    }

    fn dead_engine_in_gear(car: &Car) -> bool {
        car.engine.simulated.state() != EngineState::Running
            && car.gearbox().current_gear != Gear::Neutral
            && !car.clutch().disengaged()
    }
}
