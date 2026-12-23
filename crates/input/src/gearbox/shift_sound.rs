//! When to play the car's gear-change sound.

use dryverpunk_core::input::Gear;

pub use dryverpunk_core::gearbox::ShiftCue;

#[derive(Default)]
pub struct ShiftCues {
    shown_gear: Option<Gear>,
    /// Kept through neutral.
    last_non_neutral_gear: Option<Gear>,
}

impl ShiftCues {
    /// `shown_gear`: the gear the driver sees, `None` with the gearbox off.
    pub fn update(&mut self, shown_gear: Option<Gear>) -> Option<ShiftCue> {
        todo!()
    }
}
