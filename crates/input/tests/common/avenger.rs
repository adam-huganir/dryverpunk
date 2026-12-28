//! The Type-66 Avenger.

use dryverpunk_core::gearbox::GearBands;
use dryverpunk_input::gearbox::car::Car;

pub const MIN_SPEEDS: [f32; 7] = [0.0, 12.0, 21.0, 27.0, 32.0, 36.0, 39.0];
pub const MAX_SPEEDS: [f32; 7] = [14.0, 22.0, 28.0, 33.0, 37.0, 40.0, 44.5];
const MIN_RPMS: [f32; 7] = [4488.0, 4620.0, 4824.0, 5168.0, 5382.0, 5600.0, 5832.0];
const MAX_RPMS: [f32; 7] = [6600.0, 6600.0, 6700.0, 6800.0, 6900.0, 7000.0, 8100.0];
/// Idle and max.
pub const RANGE: (f32, f32) = (800.0, 8100.0);
pub const FORWARD: i32 = 7;

pub const BANDS: GearBands = GearBands {
    min_speeds: &MIN_SPEEDS,
    max_speeds: &MAX_SPEEDS,
    min_rpms: &MIN_RPMS,
    max_rpms: &MAX_RPMS,
};

/// Stopped, in neutral.
pub fn car() -> Car {
    super::car_with(&BANDS, RANGE)
}
