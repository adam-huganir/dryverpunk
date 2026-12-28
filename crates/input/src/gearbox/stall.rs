//! What stalls the engine.

use std::time::{Duration, Instant};

use dryverpunk_logic::car::EngineSpec;

pub use dryverpunk_core::gearbox::StallCause;
use dryverpunk_core::input::Gear;

use super::car::Car;
use super::clutch::{ClutchMode, RELEASED_BRAKE};
use super::engine::EngineState;
use super::input::Controls;
use super::refusal::{Refused, WRONG_WAY_SPEED_M_S};

/// Braking in gear stalls under this speed, or the gear's minimum if that is higher.
const LOWEST_BRAKING_STALL_SPEED_M_S: f32 = 1.0;
/// Under this speed the car counts as held still.
const HELD_STILL_MAX_SPEED_M_S: f32 = 0.3;
/// The driven wheels spin when the engine is this far over the gear's stall RPM, as a share of
/// its range.
const WHEELSPIN_MARGIN_OVER_STALL_RPM: f32 = 0.05;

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
    /// The forward gear that turned the wheels last tick.
    last_driven_gear: Option<u8>,
}

impl StallCheck {
    /// The first cause that applies.
    pub fn update(
        &mut self,
        input: &StallInput,
        config: &StallConfig,
        now: Instant,
    ) -> Option<StallCause> {
        let slipping = self.slipping(input, config);
        // Every tick, so its timer is never out of date.
        let stopped_in_gear = self.stopped_in_gear(input, slipping, config, now);
        let clutch = input.car.clutch();
        let stalled_by_clutch = clutch.slip_state.is_some_and(|slip| slip.stalled_engine);

        let strict = input.clutch_mode == ClutchMode::Strict;
        let can_stall = input.clutch_mode != ClutchMode::DualClutch;
        let stall_cause = if strict && input.refused == Some(Refused::NoClutch) {
            Some(StallCause::NoClutch)
        } else if can_stall && Self::rolling_against_gear(input, slipping) {
            Some(StallCause::WrongWay)
        } else if strict && stopped_in_gear {
            Some(StallCause::StoppedInGear)
        } else if stalled_by_clutch {
            Some(StallCause::Clutch)
        } else if can_stall && Self::too_slow_for_gear(input, slipping, config) {
            Some(StallCause::Speed)
        } else {
            None
        };

        let engine_running = input.car.engine.simulated.state() == EngineState::Running;
        self.last_driven_gear = match input.car.gearbox().current_gear {
            Gear::Forward(gear)
                if engine_running && stall_cause.is_none() && !clutch.disengaged() =>
            {
                Some(gear)
            }
            Gear::Forward(_) | Gear::Reverse | Gear::Neutral => None,
        };
        stall_cause
    }

    /// The engine turns faster than the road speed says: the clutch slips or the wheels spin.
    fn slipping(&self, input: &StallInput, config: &StallConfig) -> bool {
        let clutch_slipping = input
            .car
            .clutch()
            .slip_state
            .is_some_and(|slip| slip.slipping && !slip.engine_near_stall);
        clutch_slipping || self.wheels_spinning(input, config).unwrap_or(false)
    }

    fn wheels_spinning(&self, input: &StallInput, config: &StallConfig) -> Option<bool> {
        let StallInput {
            clutch_mode,
            controls,
            car,
            ..
        } = *input;
        let gear = self.last_driven_gear?;
        let stall_speed_m_s = stall_speed_for(gear, controls.throttle, clutch_mode, car, config)?;
        let rpm_over_stall = car
            .gearbox()
            .rpm_error_for(gear, stall_speed_m_s, car.engine.rpm?)?;
        Some(rpm_over_stall > WHEELSPIN_MARGIN_OVER_STALL_RPM)
    }

    /// Whether the wheels can stall the engine.
    fn engine_on_the_wheels(input: &StallInput, slipping: bool) -> bool {
        let clutch = input.car.clutch();
        let near_stall = clutch.slip_state.is_some_and(|slip| slip.engine_near_stall);
        let open_by_pedal = clutch.disengaged_by_pedal && !near_stall;
        !(open_by_pedal || clutch.disengaged_automatically || slipping)
    }

    fn rolling_against_gear(input: &StallInput, slipping: bool) -> bool {
        let speed_m_s = input.car.motion.speed_m_s;
        let wrong_way = match input.car.gearbox().current_gear {
            Gear::Reverse => speed_m_s > WRONG_WAY_SPEED_M_S,
            Gear::Forward(_) => speed_m_s < -WRONG_WAY_SPEED_M_S,
            Gear::Neutral => false,
        };
        wrong_way && Self::engine_on_the_wheels(input, slipping)
    }

    /// Braked to a stop, or held still as against a wall.
    fn stopped_in_gear(
        &mut self,
        input: &StallInput,
        slipping: bool,
        config: &StallConfig,
        now: Instant,
    ) -> bool {
        let braking_to_a_stop = Self::braking_to_a_stop(input, config);
        let held_still = self.held_still(input, slipping, config, now);
        braking_to_a_stop || held_still
    }

    fn braking_to_a_stop(input: &StallInput, config: &StallConfig) -> bool {
        let StallInput { controls, car, .. } = *input;
        let gearbox = car.gearbox();
        let gear_min_speed_m_s = match gearbox.current_gear {
            Gear::Forward(gear) => gearbox
                .spec_for(gear)
                .map_or(0.0, |spec| spec.min_speed_m_s),
            Gear::Reverse => 0.0,
            Gear::Neutral => return false,
        };
        let stall_speed_m_s = gear_min_speed_m_s.max(LOWEST_BRAKING_STALL_SPEED_M_S);
        let braking = controls.brake > RELEASED_BRAKE || controls.handbrake;

        braking
            && controls.throttle <= config.min_throttle
            && !car.clutch().disengaged()
            && car.motion.speed_m_s.abs() < stall_speed_m_s
    }

    /// In 1st or R: the higher gears stall by their speed.
    fn held_still(
        &mut self,
        input: &StallInput,
        slipping: bool,
        config: &StallConfig,
        now: Instant,
    ) -> bool {
        let car = input.car;
        let still_in_gear = input.clutch_mode != ClutchMode::DualClutch
            && matches!(car.gearbox().current_gear, Gear::Reverse | Gear::Forward(1))
            && !car.clutch().disengaged()
            && !slipping
            && car.motion.speed_m_s.abs() < HELD_STILL_MAX_SPEED_M_S;
        if !still_in_gear {
            self.held_still_in_gear_since = None;
            return false;
        }
        let since = *self.held_still_in_gear_since.get_or_insert(now);
        now - since >= config.held_still_time
    }

    /// In 2nd or higher.
    fn too_slow_for_gear(input: &StallInput, slipping: bool, config: &StallConfig) -> bool {
        let StallInput {
            clutch_mode,
            controls,
            car,
            ..
        } = *input;
        let gear = match car.gearbox().current_gear {
            Gear::Forward(gear) if gear >= 2 => gear,
            Gear::Forward(_) | Gear::Reverse | Gear::Neutral => return false,
        };
        // With the mod's own clutch the engine's torque decides, until it is near a stall.
        let engine_running = car.engine.simulated.state() == EngineState::Running;
        let held_up_by_torque = engine_running
            && car
                .clutch()
                .slip_state
                .is_some_and(|slip| !slip.engine_near_stall);

        !held_up_by_torque
            && Self::engine_on_the_wheels(input, slipping)
            && stall_speed_for(gear, controls.throttle, clutch_mode, car, config)
                .is_some_and(|stall_speed_m_s| car.motion.speed_m_s < stall_speed_m_s)
    }
}
