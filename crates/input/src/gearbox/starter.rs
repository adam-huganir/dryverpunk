//! Starting a stalled engine without the start input.

use dryverpunk_core::input::Gear;

use super::car::Car;
use super::clutch::ClutchMode;
use super::input::Controls;

const DEFAULT_THROTTLE_START_MIN_THROTTLE: f32 = 0.1;
const DEFAULT_PUSH_START_MIN_SPEED_M_S: f32 = 4.47; // 10 mph
const DEFAULT_THROTTLE_START_MAX_SHARE_OF_TOP_SPEED: f32 = 0.8;

#[derive(Clone, Copy, Debug)]
pub struct StarterConfig {
    pub min_throttle: f32,
    pub push_start_min_speed_m_s: f32,
    /// After a throttle start, the gear picked is under this share of its top speed.
    pub max_share_of_top_speed: f32,
}

impl Default for StarterConfig {
    fn default() -> Self {
        Self {
            min_throttle: DEFAULT_THROTTLE_START_MIN_THROTTLE,
            push_start_min_speed_m_s: DEFAULT_PUSH_START_MIN_SPEED_M_S,
            max_share_of_top_speed: DEFAULT_THROTTLE_START_MAX_SHARE_OF_TOP_SPEED,
        }
    }
}

/// The throttle is starting the engine.
pub fn throttle_starts(
    controls: &Controls,
    lever_gear: Option<Gear>,
    stall_speed_m_s: Option<f32>,
    clutch_mode: ClutchMode,
    car: &Car,
    config: &StarterConfig,
) -> bool {
    todo!()
}

pub fn gear_after_throttle_start(car: &Car, config: &StarterConfig) -> Gear {
    todo!()
}

#[derive(Default)]
pub struct PushStart {
    clutch_was_disengaged: bool,
}

impl PushStart {
    /// The clutch engaged in a gear that turns the engine over.
    pub fn update(
        &mut self,
        lever_gear: Option<Gear>,
        stall_speed_m_s: Option<f32>,
        car: &Car,
        config: &StarterConfig,
    ) -> bool {
        todo!()
    }
}
