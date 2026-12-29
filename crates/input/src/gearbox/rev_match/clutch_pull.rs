use super::{MATCHED_RPM_MARGIN, MAX_TICK_S};
use crate::gearbox::car::Car;

const DEFAULT_CLUTCH_PULL_ENGINE_RANGES_PER_S: f32 = 5.0;

/// The clutch pulls a slow engine up to the gear that just went in. The game would only slow the
/// wheels down to the engine.
#[derive(Clone, Copy, Debug)]
pub struct ClutchPull {
    pub engine_ranges_per_s: f32,
}

impl Default for ClutchPull {
    fn default() -> Self {
        Self {
            engine_ranges_per_s: DEFAULT_CLUTCH_PULL_ENGINE_RANGES_PER_S,
        }
    }
}

impl ClutchPull {
    /// The engine speed to write. `None` once the engine is near the gear's speed, or over it.
    pub fn rpm(&self, car: &Car, dt: f32) -> Option<f32> {
        let gearbox = car.gearbox();
        let gear = gearbox.gear(gearbox.current_gear.forward()?)?;
        let speed_m_s = car.motion.speed_m_s;
        let rpm = car.engine.rpm?;
        if gear.rpm_error_for(speed_m_s, rpm)? >= -MATCHED_RPM_MARGIN {
            return None;
        }

        let rise_per_s = self.engine_ranges_per_s * car.engine.spec.rpm_range();
        let pulled_rpm = rpm + rise_per_s * dt.clamp(0.0, MAX_TICK_S);
        Some(pulled_rpm.min(gear.rpm_for(speed_m_s)?))
    }
}
