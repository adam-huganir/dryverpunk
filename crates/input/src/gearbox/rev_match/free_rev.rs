use super::MAX_TICK_S;
use crate::gearbox::car::Car;
use crate::gearbox::input::Controls;

// The time to cover about 63% of the way to the throttle's engine speed.

const RISE_TIME_S: f32 = 0.25;
const FALL_TIME_S: f32 = 0.6;

/// The engine's speed with the clutch disengaged, while rolling in gear.
#[derive(Default)]
pub struct FreeRev {
    rpm: Option<f32>,
}

impl FreeRev {
    /// The engine speed to write, which follows the throttle between idle and max. `active`: the
    /// engine is off the wheels. It starts from the engine's own speed.
    pub fn update(&mut self, active: bool, controls: &Controls, car: &Car, dt: f32) -> Option<f32> {
        let engine = &car.engine.spec;
        let known_rpm_range = engine.rpm_range() > 0.0;
        if !active || !known_rpm_range {
            self.rpm = None;
            return None;
        }

        let rpm = self.rpm.or(car.engine.rpm)?;
        let target_rpm = engine.idle_rpm + controls.throttle.position() * engine.rpm_range();
        let time_s = if target_rpm > rpm {
            RISE_TIME_S
        } else {
            FALL_TIME_S
        };
        // Exponential approach, the same at any frame rate.
        let share_covered = 1.0 - (-dt.clamp(0.0, MAX_TICK_S) / time_s).exp();
        let new_rpm = rpm + (target_rpm - rpm) * share_covered;
        self.rpm = Some(new_rpm.clamp(engine.idle_rpm, engine.max_rpm));
        self.rpm
    }
}
