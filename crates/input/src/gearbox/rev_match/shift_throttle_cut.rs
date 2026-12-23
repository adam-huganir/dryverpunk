use std::time::Instant;

use dryverpunk_core::input::Gear;

use crate::gearbox::input::Car;

/// Cuts the throttle while the shifter moves between gears.
#[derive(Default)]
pub struct ShiftThrottleCut {
    last_gear: Option<Gear>,
    /// And the throttle then.
    gear_left_at: Option<(Instant, f32)>,
}

impl ShiftThrottleCut {
    /// Whether the throttle is cut.
    pub fn update(
        &mut self,
        selected_gear: Gear,
        clutch_disengaged: bool,
        throttle: f32,
        car: &Car,
        now: Instant,
    ) -> bool {
        todo!()
    }
}
