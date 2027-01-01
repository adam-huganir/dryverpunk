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

    /// The car is slow enough for it.
    pub fn can_hold(speed_m_s: f32) -> bool {
        speed_m_s.abs() < LATCH_MAX_SPEED_M_S
    }

    /// Without the button.
    pub fn latch(&mut self) {
        *self = Self {
            latched: true,
            pressed_at: None,
        };
    }

    /// Once per tick. `other_throttle`: a pad's or the keyboard's. `in_gear`: the engine can drive
    /// the car.
    pub fn update(
        &mut self,
        controls: &Controls,
        other_throttle: f32,
        car: &Car,
        in_gear: bool,
        now: Instant,
    ) -> Option<ParkingBrakeChange> {
        let throttle = controls.throttle.position().max(other_throttle);
        let pulling_away = car.engine.simulated.running()
            && in_gear
            && !controls.clutch.pressed()
            && throttle > PULL_AWAY_MIN_THROTTLE;
        if self.latched {
            let change = if pulling_away {
                ParkingBrakeChange::PulledAway
            } else if controls.handbrake_button.just_pressed() {
                ParkingBrakeChange::LetGo
            } else {
                return None;
            };
            *self = Self::default();
            return Some(change);
        }

        let stopped = Self::can_hold(car.motion.speed_m_s);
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
        self.latched = !pulling_away;
        self.latched.then_some(ParkingBrakeChange::Latched)
    }
}
