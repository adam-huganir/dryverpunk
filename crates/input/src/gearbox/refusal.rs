//! Gears that won't go in.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;

use super::car::Car;
use super::clutch::ClutchMode;
use super::gear_table::ForwardGear;
use super::input::Controls;
use super::rev_match::REV_MATCH_MIN_SPEED_M_S;
use super::shifter::Selection;

const UNGUARDED_MAX_SHARE_OF_LIMITER_SPEED: f32 = 1.05;
const UNGUARDED_MAX_SHARE_OF_TOP_SPEED: f32 = 1.5;

const DEFAULT_GUARD_MAX_SHARE_OF_TOP_SPEED: f32 = 1.25;
const DEFAULT_GUARD_MAX_SHARE_OF_TOP_SPEED_DOWNSHIFT: f32 = 0.97;
const DEFAULT_CLUTCH_PRESS_VALID_FOR: Duration = Duration::from_millis(400);
const DEFAULT_CLUTCH_WAIT_BEFORE_BUZZ: Duration = Duration::from_millis(200);
const DEFAULT_REFUSAL_BUZZ_TIME: Duration = Duration::from_millis(350);
const DEFAULT_CLUTCHLESS_REV_MATCH_TOLERANCE: f32 = 0.05;

/// Why the selected gear stays out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refused {
    /// The car is too fast for it.
    OverRev,
    /// Reverse, while the car rolls forward.
    RollingForward,
    /// The lever moved into it without the clutch.
    NoClutch,
}

impl Refused {
    /// In the recordings, by [`Self::code`].
    pub const NAMES: [&'static str; 4] = ["none", "over_rev", "no_clutch", "rolling_forward"];

    pub fn code(refused: Option<Self>) -> u8 {
        match refused {
            None => 0,
            Some(Self::OverRev) => 1,
            Some(Self::NoClutch) => 2,
            Some(Self::RollingForward) => 3,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RefusalConfig {
    pub over_rev_guard: bool,
    /// The guard's limits.
    pub max_share_of_top_speed: f32,
    pub max_share_of_top_speed_downshift: f32,
    /// Also without strict clutch.
    pub lever_needs_clutch: bool,
    /// A clutch press this long before the lever arrives counts.
    pub clutch_press_valid_for: Duration,
    /// The buzz waits this long for the clutch.
    pub clutch_wait_before_buzz: Duration,
    pub refusal_buzz_time: Duration,
    /// Revs this close to the gear's go in without the clutch.
    pub rev_match_tolerance: f32,
}

impl Default for RefusalConfig {
    fn default() -> Self {
        Self {
            over_rev_guard: false,
            max_share_of_top_speed: DEFAULT_GUARD_MAX_SHARE_OF_TOP_SPEED,
            max_share_of_top_speed_downshift: DEFAULT_GUARD_MAX_SHARE_OF_TOP_SPEED_DOWNSHIFT,
            lever_needs_clutch: false,
            clutch_press_valid_for: DEFAULT_CLUTCH_PRESS_VALID_FOR,
            clutch_wait_before_buzz: DEFAULT_CLUTCH_WAIT_BEFORE_BUZZ,
            refusal_buzz_time: DEFAULT_REFUSAL_BUZZ_TIME,
            rev_match_tolerance: DEFAULT_CLUTCHLESS_REV_MATCH_TOLERANCE,
        }
    }
}

pub struct RefusalInput<'a> {
    pub selection: Selection,
    pub clutch_mode: ClutchMode,
    pub controls: &'a Controls,
}

impl ForwardGear<'_> {
    /// Whether it would over-rev the engine at the car's speed. Never the top gear.
    pub fn over_revs(&self, downshift: bool, config: &RefusalConfig) -> bool {
        let car = self.car;
        if self.number >= car.gearbox().top_gear() {
            return false;
        }
        let Some(top_speed_m_s) = self.top_speed() else {
            return false;
        };
        let max_speed_m_s = if !config.over_rev_guard {
            let limiter_speed_m_s = self
                .speed_for(car.engine.spec.max_rpm)
                .filter(|speed| *speed >= top_speed_m_s)
                .unwrap_or(f32::INFINITY);
            (UNGUARDED_MAX_SHARE_OF_LIMITER_SPEED * limiter_speed_m_s)
                .min(UNGUARDED_MAX_SHARE_OF_TOP_SPEED * top_speed_m_s)
        } else if downshift {
            config.max_share_of_top_speed_downshift * top_speed_m_s
        } else {
            config.max_share_of_top_speed * top_speed_m_s
        };
        car.motion.speed_m_s.abs() > max_speed_m_s
    }

    /// Whether the engine turns at the speed it needs, so it goes in without the clutch.
    pub fn revs_fit(&self, config: &RefusalConfig) -> bool {
        let car = self.car;
        let speed_m_s = car.motion.speed_m_s;
        let (Some(rpm), Some(needed_rpm)) = (car.engine.rpm, self.rpm_for(speed_m_s)) else {
            return false;
        };
        let engine = &car.engine.spec;
        speed_m_s.abs() >= REV_MATCH_MIN_SPEED_M_S
            && needed_rpm > engine.idle_rpm
            && needed_rpm < engine.max_rpm
            && (rpm - needed_rpm).abs() <= config.rev_match_tolerance * needed_rpm
    }
}

#[derive(Default)]
pub struct Refusals {
    /// Refused for the car's speed, until the clutch is pressed again or the lever moves.
    gear_refused_for_speed: Option<Gear>,
    was_refused_for_speed: bool,
    no_clutch: NoClutch,
    refusal_buzz_until: Option<Instant>,
}

impl Refusals {
    pub fn update(
        &mut self,
        input: &RefusalInput,
        config: &RefusalConfig,
        car: &Car,
        now: Instant,
    ) -> Option<Refused> {
        let target_gear = input.selection.gear;
        let gearbox = car.gearbox();
        let too_fast = target_gear != gearbox.current_gear
            && match target_gear {
                Gear::Reverse => car.motion.rolling_against(Gear::Reverse),
                Gear::Forward(n) => {
                    let downshift = gearbox.last_forward_gear.is_some_and(|last| n < last);
                    gearbox
                        .gear(n)
                        .is_some_and(|gear| gear.over_revs(downshift, config))
                }
                Gear::Neutral => false,
            };
        let from_lever = input.selection.from_lever();
        let clutch = &input.controls.clutch;
        if too_fast && from_lever {
            self.gear_refused_for_speed = Some(target_gear);
        } else if !from_lever
            || clutch.pressed()
            || self.gear_refused_for_speed != Some(target_gear)
        {
            self.gear_refused_for_speed = None;
        }

        // run every tick, needs update regardless of conditions
        let no_clutch = self.no_clutch.update(input, config, car, now);
        let refused_for_speed = too_fast || self.gear_refused_for_speed.is_some();

        let just_refused = refused_for_speed && !self.was_refused_for_speed;
        self.was_refused_for_speed = refused_for_speed;

        let speed_buzz = refused_for_speed
            && from_lever
            && !clutch.pressed()
            && (just_refused || clutch.just_released());
        // Strict clutch stalls the engine instead.
        let no_clutch_buzz =
            self.no_clutch.buzz_due(now) && input.clutch_mode != ClutchMode::Strict;
        if speed_buzz || no_clutch_buzz {
            self.refusal_buzz_until = Some(now + config.refusal_buzz_time);
        } else if !refused_for_speed && !no_clutch {
            self.refusal_buzz_until = None;
        }

        if refused_for_speed {
            if target_gear == Gear::Reverse {
                Some(Refused::RollingForward)
            } else {
                Some(Refused::OverRev)
            }
        } else if no_clutch {
            Some(Refused::NoClutch)
        } else {
            None
        }
    }

    pub fn buzzing(&self, now: Instant) -> bool {
        self.refusal_buzz_until.is_some_and(|until| now < until)
    }
}

/// The lever moved into a gear without the clutch.
#[derive(Default)]
struct NoClutch {
    gear_blocked: bool,
    refusal_buzz_at: Option<Instant>,
}

impl NoClutch {
    pub(crate) fn buzz_due(&mut self, now: Instant) -> bool {
        self.refusal_buzz_at.take_if(|at| now >= *at).is_some()
    }
}

impl NoClutch {
    pub fn update(
        &mut self,
        input: &RefusalInput,
        config: &RefusalConfig,
        car: &Car,
        now: Instant,
    ) -> bool {
        let gear = input.selection.gear;
        let from_lever = input.selection.from_lever();
        let lever_moved = from_lever && input.controls.shifter.changed();

        let clutch = &input.controls.clutch;
        let needs_clutch =
            from_lever && (input.clutch_mode == ClutchMode::Strict || config.lever_needs_clutch);
        let clutch_pressed_recently = clutch.pressed_within(config.clutch_press_valid_for, now);

        let revs_fit = gear
            .forward()
            .and_then(|n| car.gearbox().gear(n))
            .is_some_and(|gear| gear.revs_fit(config));

        if !needs_clutch || clutch.pressed() || gear == Gear::Neutral {
            self.gear_blocked = false;
            self.refusal_buzz_at = None;
        } else if lever_moved && !clutch_pressed_recently && !revs_fit {
            self.gear_blocked = true;
            self.refusal_buzz_at = Some(now + config.clutch_wait_before_buzz);
        }
        self.gear_blocked
    }
}
