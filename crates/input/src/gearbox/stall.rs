//! What stalls the engine.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;

use super::car::Car;
use super::clutch::ClutchMode;
use super::gear_table::ForwardGear;
use super::input::Controls;
use super::refusal::Refused;

/// Braking in gear stalls under this speed, or the gear's stall speed if that is higher.
const LOWEST_BRAKING_STALL_SPEED_M_S: f32 = 1.0;
/// The driven wheels spin when the engine is this far over the gear's stall RPM, as a share of
/// its range.
const WHEELSPIN_MARGIN_OVER_STALL_RPM: f32 = 0.05;

const DEFAULT_STALL_MIN_THROTTLE: f32 = 0.05;
const DEFAULT_STALL_MARGIN_OVER_IDLE: f32 = 0.05;
const DEFAULT_PULL_AWAY_MARGIN_OVER_IDLE: f32 = 0.2;
const DEFAULT_STALL_HELD_STILL_TIME: Duration = Duration::from_millis(1000);

/// Why the engine doesn't run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StallCause {
    /// Too slow for 2nd or higher.
    Speed,
    /// Strict clutch: braked to a stop in gear, or held still in 1st or R.
    StoppedInGear,
    /// The mod's own clutch held the engine down until it died.
    Clutch,
    /// The car rolls against the gear.
    WrongWay,
    /// Strict clutch: the lever moved into a gear without the clutch.
    NoClutch,
    /// Not a stall: the driver switched it off, and only the start input starts it again.
    SwitchedOff,
}

impl StallCause {
    /// In the recordings, by [`Self::code`].
    pub const NAMES: [&'static str; 7] = [
        "none",
        "speed",
        "stopped_in_gear",
        "clutch",
        "wrong_way",
        "no_clutch",
        "switched_off",
    ];

    pub fn code(cause: Option<Self>) -> u8 {
        match cause {
            None => 0,
            Some(Self::Speed) => 1,
            Some(Self::StoppedInGear) => 2,
            Some(Self::Clutch) => 3,
            Some(Self::WrongWay) => 4,
            Some(Self::NoClutch) => 5,
            Some(Self::SwitchedOff) => 6,
        }
    }

    pub fn name(self) -> &'static str {
        Self::NAMES[usize::from(Self::code(Some(self)))]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StallConfig {
    /// The driver wants the push at idle: the gear stalls later over this.
    pub min_throttle: f32,
    /// Without it, the gear stalls this far over idle, as a share of the engine's range.
    pub margin_over_idle: f32,
    /// 2nd pulls away from a standstill with the throttle on and the engine this far over idle, as
    /// a share of its range. Less the closer the car is to the gear's stall speed.
    pub pull_away_margin_over_idle: f32,
    /// How long the car can be held still in gear with strict clutch.
    pub held_still_time: Duration,
}

impl Default for StallConfig {
    fn default() -> Self {
        Self {
            min_throttle: DEFAULT_STALL_MIN_THROTTLE,
            margin_over_idle: DEFAULT_STALL_MARGIN_OVER_IDLE,
            pull_away_margin_over_idle: DEFAULT_PULL_AWAY_MARGIN_OVER_IDLE,
            held_still_time: DEFAULT_STALL_HELD_STILL_TIME,
        }
    }
}

impl ForwardGear<'_> {
    /// The speed it stalls under: where it turns the engine at idle. `None` never stalls.
    pub fn stall_speed_for(&self, controls: &Controls, config: &StallConfig) -> Option<f32> {
        let engine = &self.car.engine.spec;
        let idle_rpm = Some(engine.idle_rpm).filter(|rpm| *rpm > 0.0)?;
        let idle_speed_m_s = self.speed_for(idle_rpm)?;
        let throttle_pressed = controls.throttle.position() > config.min_throttle;
        let pushes_at_idle = idle_speed_m_s > 0.0;
        match (throttle_pressed, pushes_at_idle) {
            (true, true) => Some(idle_speed_m_s),
            (true, false) => None,
            (false, true) => {
                let stall_rpm = idle_rpm + config.margin_over_idle * engine.rpm_range();
                self.speed_for(stall_rpm)
            }
            // The game's line isn't a gear ratio here, so one through 0.
            (false, false) => Some(idle_rpm / self.spec.max_rpm * self.spec.max_speed_m_s),
        }
    }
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

        let strict = input.clutch_mode == ClutchMode::Strict;
        let can_stall = input.clutch_mode != ClutchMode::DualClutch;
        let stall_cause = if strict && input.refused == Some(Refused::NoClutch) {
            Some(StallCause::NoClutch)
        } else if can_stall && Self::rolling_against_gear(input, slipping) {
            Some(StallCause::WrongWay)
        } else if strict && stopped_in_gear {
            Some(StallCause::StoppedInGear)
        } else if clutch.stalled_engine() {
            Some(StallCause::Clutch)
        } else if can_stall && Self::too_slow_for_gear(input, slipping, config) {
            Some(StallCause::Speed)
        } else {
            None
        };

        let driven =
            input.car.engine.simulated.running() && stall_cause.is_none() && !clutch.disengaged();
        self.last_driven_gear = input
            .car
            .gearbox()
            .current_gear
            .forward()
            .filter(|_| driven);
        stall_cause
    }

    /// The engine turns faster than the road speed says: the clutch slips or the wheels spin.
    fn slipping(&self, input: &StallInput, config: &StallConfig) -> bool {
        let clutch = input.car.clutch();
        let clutch_slipping = clutch.slipping() && !clutch.engine_near_stall();
        clutch_slipping || self.wheels_spinning(input, config).unwrap_or(false)
    }

    fn wheels_spinning(&self, input: &StallInput, config: &StallConfig) -> Option<bool> {
        let StallInput { controls, car, .. } = *input;
        let gear = car.gearbox().gear(self.last_driven_gear?)?;
        let stall_speed_m_s = gear.stall_speed_for(controls, config)?;
        let rpm_over_stall = gear.rpm_error_for(stall_speed_m_s, car.engine.rpm?)?;
        Some(rpm_over_stall > WHEELSPIN_MARGIN_OVER_STALL_RPM)
    }

    /// Whether the wheels can stall the engine.
    fn engine_on_the_wheels(input: &StallInput, slipping: bool) -> bool {
        let clutch = input.car.clutch();
        let open = clutch.fully_disengaged() && !clutch.engine_near_stall();
        !(open || clutch.disengaged_automatically || slipping)
    }

    fn rolling_against_gear(input: &StallInput, slipping: bool) -> bool {
        let car = input.car;
        car.motion.rolling_against(car.gearbox().current_gear)
            && Self::engine_on_the_wheels(input, slipping)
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
        let gear_stall_speed_m_s = match gearbox.current_gear {
            Gear::Forward(gear) => gearbox
                .gear(gear)
                .and_then(|gear| gear.stall_speed_for(controls, config))
                .unwrap_or(0.0),
            Gear::Reverse => 0.0,
            Gear::Neutral => return false,
        };
        let stall_speed_m_s = gear_stall_speed_m_s.max(LOWEST_BRAKING_STALL_SPEED_M_S);

        controls.braking()
            && controls.throttle.position() <= config.min_throttle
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
            && car.motion.standing_still();
        if !still_in_gear {
            self.held_still_in_gear_since = None;
            return false;
        }
        let since = *self.held_still_in_gear_since.get_or_insert(now);
        now - since >= config.held_still_time
    }

    /// The clutch comes up on an engine with enough revs to get the car moving. From the next tick
    /// on the spinning wheels keep it alive.
    fn revved_to_pull_away(input: &StallInput, stall_speed_m_s: f32, config: &StallConfig) -> bool {
        let engine = &input.car.engine.spec;
        let share_of_stall_speed = (input.car.motion.speed_m_s / stall_speed_m_s).clamp(0.0, 1.0);
        let margin = config.pull_away_margin_over_idle * (1.0 - share_of_stall_speed);
        let min_rpm = engine.idle_rpm + margin * engine.rpm_range();
        input.controls.throttle.position() > config.min_throttle
            && input.car.engine.rpm.is_some_and(|rpm| rpm >= min_rpm)
    }

    /// In 2nd or higher.
    fn too_slow_for_gear(input: &StallInput, slipping: bool, config: &StallConfig) -> bool {
        let StallInput { controls, car, .. } = *input;
        let gear = match car.gearbox().current_gear {
            Gear::Forward(gear) if gear >= 2 => gear,
            Gear::Forward(_) | Gear::Reverse | Gear::Neutral => return false,
        };
        // With the mod's own clutch the engine's torque decides, until it is near a stall.
        let clutch = car.clutch();
        let held_up_by_torque = car.engine.simulated.running()
            && clutch.slip_state.is_some()
            && !clutch.engine_near_stall();

        !held_up_by_torque
            && Self::engine_on_the_wheels(input, slipping)
            && car
                .gearbox()
                .gear(gear)
                .and_then(|gear| gear.stall_speed_for(controls, config))
                .is_some_and(|stall_speed_m_s| {
                    car.motion.speed_m_s < stall_speed_m_s
                        && !(gear == 2 && Self::revved_to_pull_away(input, stall_speed_m_s, config))
                })
    }
}
