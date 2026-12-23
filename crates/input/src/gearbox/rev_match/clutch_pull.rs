use crate::gearbox::input::Car;

/// A closing clutch pulls a slow engine up to the gear.
#[derive(Clone, Copy, Debug)]
pub struct ClutchPull {
    pub engine_ranges_per_s: f32,
}

impl Default for ClutchPull {
    fn default() -> Self {
        Self {
            engine_ranges_per_s: 5.0,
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
