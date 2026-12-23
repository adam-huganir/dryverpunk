//! What stalls the engine.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;
use dryverpunk_logic::car::EngineSpec;

pub use dryverpunk_core::gearbox::StallCause;

use super::clutch::{ClutchMode, SlipState};
use super::input::{Car, Controls};
use super::refusal::Refused;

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
            max_share_of_min_speed: 0.5,
            min_throttle: 0.05,
            margin_over_idle: 0.05,
            held_still_time: Duration::from_millis(1000),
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
    let spec = car.gears.get(gear)?;
    let min_speed_m_s = Some(spec.min_speed_m_s).filter(|speed| speed.is_finite())?;
    if clutch_mode == ClutchMode::Strict {
        return Some(min_speed_m_s);
    }
    let max_stall_speed_m_s = min_speed_m_s * config.max_share_of_min_speed;

    let EngineSpec {
        idle_rpm, max_rpm, ..
    } = *car.gears.engine;
    let Some(idle_speed_m_s) = car
        .gears
        .speed_for(gear, idle_rpm)
        .filter(|_| idle_rpm > 0.0)
    else {
        return Some(max_stall_speed_m_s);
    };
    let pushes_at_idle = idle_speed_m_s > 0.0;
    let stall_speed_m_s = match (throttle > config.min_throttle, pushes_at_idle) {
        (true, true) => idle_speed_m_s,
        (true, false) => return None,
        (false, true) => {
            let stall_rpm = idle_rpm + config.margin_over_idle * (max_rpm - idle_rpm);
            car.gears.speed_for(gear, stall_rpm)?
        }
        // The game's line isn't a gear ratio here, so one through 0.
        (false, false) => idle_rpm / spec.max_rpm * spec.max_speed_m_s,
    };
    Some(stall_speed_m_s.min(max_stall_speed_m_s))
}

pub struct StallInput<'a> {
    pub gear: Gear,
    pub refused: Option<Refused>,
    /// By the pedal or the automatic clutch.
    pub clutch_disengaged: bool,
    /// `None` without the mod's own clutch.
    pub slip_state: Option<SlipState>,
    pub clutch_mode: ClutchMode,
    pub controls: &'a Controls,
    pub car: &'a Car<'a>,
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
