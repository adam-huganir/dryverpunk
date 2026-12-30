//! A handbrake that stays on once let go, like a car's electric parking brake.

use std::time::{Duration, Instant};

use super::car::Car;
use super::input::Controls;

const LATCH_HOLD_TIME: Duration = Duration::from_millis(1000);
/// The car counts as stopped under this speed.
const LATCH_MAX_SPEED_M_S: f32 = 0.5;
const PULL_AWAY_MIN_THROTTLE: f32 = 0.15;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParkingBrakeChange {
    Latched,
    /// By the button.
    LetGo,
    PulledAway,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ParkingBrake {
    latched: bool,
    /// The press that may latch it. The car has stood still since.
    pressed_at: Option<Instant>,
}

impl ParkingBrake {
    pub fn latched(&self) -> bool {
        self.latched
    }

    /// Once per tick. `in_gear`: the engine can drive the car.
    pub fn update(
        &mut self,
        controls: &Controls,
        car: &Car,
        in_gear: bool,
        now: Instant,
    ) -> Option<ParkingBrakeChange> {
        if self.latched {
            let change = if Self::pulling_away(controls, car, in_gear) {
                ParkingBrakeChange::PulledAway
            } else if controls.handbrake_button.just_pressed() {
                ParkingBrakeChange::LetGo
            } else {
                return None;
            };
            *self = Self::default();
            return Some(change);
        }

        let stopped = car.motion.speed_m_s.abs() < LATCH_MAX_SPEED_M_S;
        if !controls.handbrake_button.pressed() || !stopped {
            self.pressed_at = None;
        } else if controls.handbrake_button.just_pressed() {
            self.pressed_at = Some(now);
        }
        let held_long_enough = self
            .pressed_at
            .is_some_and(|at| now - at >= LATCH_HOLD_TIME);
        if !held_long_enough {
            return None;
        }
        self.pressed_at = None;
        self.latched = !Self::pulling_away(controls, car, in_gear);
        self.latched.then_some(ParkingBrakeChange::Latched)
    }

    fn pulling_away(controls: &Controls, car: &Car, in_gear: bool) -> bool {
        car.engine.simulated.running()
            && in_gear
            && !controls.clutch.pressed()
            && controls.throttle.position() > PULL_AWAY_MIN_THROTTLE
    }
}
