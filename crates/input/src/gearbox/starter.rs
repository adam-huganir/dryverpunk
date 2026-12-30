//! Starting a stalled engine without the start input, and switching a running one off with it.

use std::time::{Duration, Instant};

use super::car::Car;
use super::clutch::ClutchMode;
use super::input::Controls;
use dryverpunk_core::input::Gear;

const DEFAULT_THROTTLE_START_MIN_THROTTLE: f32 = 0.1;
const DEFAULT_PUSH_START_MIN_SPEED_M_S: f32 = 4.47; // 10 mph
const DEFAULT_SWITCH_OFF_HOLD_TIME: Duration = Duration::from_millis(700);

#[derive(Clone, Copy, Debug)]
pub struct StarterConfig {
    /// Whether the throttle starts the engine.
    pub throttle_start: bool,
    pub min_throttle: f32,
    pub push_start_min_speed_m_s: f32,
    /// Long enough that a stray thumb doesn't switch the engine off.
    pub switch_off_hold_time: Duration,
}

impl Default for StarterConfig {
    fn default() -> Self {
        Self {
            throttle_start: true,
            min_throttle: DEFAULT_THROTTLE_START_MIN_THROTTLE,
            push_start_min_speed_m_s: DEFAULT_PUSH_START_MIN_SPEED_M_S,
            switch_off_hold_time: DEFAULT_SWITCH_OFF_HOLD_TIME,
        }
    }
}

/// The throttle is starting the engine. `lever_gear`: `None` with the paddles.
pub fn throttle_starts(
    controls: &Controls,
    lever_gear: Option<Gear>,
    stall_speed_m_s: Option<f32>,
    clutch_mode: ClutchMode,
    car: &Car,
    config: &StarterConfig,
) -> bool {
    let gear_pulls = match lever_gear {
        Some(Gear::Forward(gear)) if gear >= 2 => fast_enough(stall_speed_m_s, car),
        Some(Gear::Forward(_) | Gear::Reverse | Gear::Neutral) | None => true,
    };
    config.throttle_start
        && clutch_mode != ClutchMode::Strict
        && controls.throttle.position() > config.min_throttle
        && gear_pulls
}

/// The clutch pedal let up in a gear that turns the engine over. `lever_gear`: `None` with the
/// paddles.
pub fn push_starts(
    controls: &Controls,
    lever_gear: Option<Gear>,
    stall_speed_m_s: Option<f32>,
    car: &Car,
    config: &StarterConfig,
) -> bool {
    controls.clutch.just_released()
        && matches!(lever_gear, Some(Gear::Forward(_)))
        && car.motion.speed_m_s >= config.push_start_min_speed_m_s
        && fast_enough(stall_speed_m_s, car)
}

/// The start input held down to switch the running engine off.
#[derive(Default)]
pub struct SwitchOffHold {
    /// Only a press made while the engine ran: the one that started it doesn't count.
    pressed_at: Option<Instant>,
}

impl SwitchOffHold {
    /// Held long enough. Not while a menu is open.
    pub fn update(
        &mut self,
        controls: &Controls,
        car: &Car,
        menu_open: bool,
        config: &StarterConfig,
        now: Instant,
    ) -> bool {
        if !controls.start.pressed() || !car.engine.simulated.running() || menu_open {
            self.pressed_at = None;
        } else if controls.start.just_pressed() {
            self.pressed_at = Some(now);
        }
        self.pressed_at
            .is_some_and(|pressed_at| now - pressed_at >= config.switch_off_hold_time)
    }
}

/// Over the stall speed. `None` never stalls.
fn fast_enough(stall_speed_m_s: Option<f32>, car: &Car) -> bool {
    stall_speed_m_s.is_none_or(|stall_speed_m_s| car.motion.speed_m_s >= stall_speed_m_s)
}
