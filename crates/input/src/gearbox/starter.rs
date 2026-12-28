//! Starting a stalled engine without the start input.

use super::car::Car;
use super::clutch::ClutchMode;
use super::input::Controls;
use dryverpunk_core::input::Gear;

const DEFAULT_THROTTLE_START_MIN_THROTTLE: f32 = 0.1;
const DEFAULT_PUSH_START_MIN_SPEED_M_S: f32 = 4.47; // 10 mph

#[derive(Clone, Copy, Debug)]
pub struct StarterConfig {
    pub min_throttle: f32,
    pub push_start_min_speed_m_s: f32,
}

impl Default for StarterConfig {
    fn default() -> Self {
        Self {
            min_throttle: DEFAULT_THROTTLE_START_MIN_THROTTLE,
            push_start_min_speed_m_s: DEFAULT_PUSH_START_MIN_SPEED_M_S,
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
    clutch_mode != ClutchMode::Strict && controls.throttle > config.min_throttle && gear_pulls
}

#[derive(Default)]
pub struct PushStart {
    clutch_was_disengaged: bool,
}

impl PushStart {
    /// The clutch pedal let up in a gear that turns the engine over. `lever_gear`: `None` with
    /// the paddles.
    pub fn update(
        &mut self,
        lever_gear: Option<Gear>,
        stall_speed_m_s: Option<f32>,
        car: &Car,
        config: &StarterConfig,
    ) -> bool {
        let clutch_disengaged = car.clutch().disengaged_by_pedal;
        let clutch_let_up = self.clutch_was_disengaged && !clutch_disengaged;
        self.clutch_was_disengaged = clutch_disengaged;

        clutch_let_up
            && matches!(lever_gear, Some(Gear::Forward(_)))
            && car.motion.speed_m_s >= config.push_start_min_speed_m_s
            && fast_enough(stall_speed_m_s, car)
    }
}

/// Over the stall speed. `None` never stalls.
fn fast_enough(stall_speed_m_s: Option<f32>, car: &Car) -> bool {
    stall_speed_m_s.is_none_or(|stall_speed_m_s| car.motion.speed_m_s >= stall_speed_m_s)
}
