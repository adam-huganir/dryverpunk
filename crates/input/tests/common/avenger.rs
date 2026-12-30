//! The Type-66 Avenger.

use dryverpunk_input::gearbox::car::Car;
use dryverpunk_logic::car::GearSpec;

use super::gear_spec;

pub const GEARS: [GearSpec; 7] = [
    gear_spec((0.0, 14.0), (4488.0, 6600.0)),
    gear_spec((12.0, 22.0), (4620.0, 6600.0)),
    gear_spec((21.0, 28.0), (4824.0, 6700.0)),
    gear_spec((27.0, 33.0), (5168.0, 6800.0)),
    gear_spec((32.0, 37.0), (5382.0, 6900.0)),
    gear_spec((36.0, 40.0), (5600.0, 7000.0)),
    gear_spec((39.0, 44.5), (5832.0, 8100.0)),
];
/// Idle and max.
pub const RANGE: (f32, f32) = (800.0, 8100.0);

/// Stopped, in neutral.
pub fn car() -> Car {
    super::car_with(&GEARS, RANGE)
}
