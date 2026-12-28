use crate::gearbox::car::Car;

const DEFAULT_CLUTCH_PULL_ENGINE_RANGES_PER_S: f32 = 5.0;

/// A closing clutch pulls a slow engine up to the gear.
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
    /// The engine speed to write.
    pub fn rpm(
        &self,
        gear: u8,
        engagement: f32,
        rpm_error_margin: f32,
        car: &Car,
        dt: f32,
    ) -> Option<f32> {
        todo!()
    }
}
