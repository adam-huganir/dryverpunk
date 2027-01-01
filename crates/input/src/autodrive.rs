//! Taking over from the game's autodrive, and parking where it stops the car.

use crate::gearbox::input::Controls;
use crate::gearbox::parking_brake::ParkingBrake;

/// What to do with the car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AutodriveAction {
    /// The driver takes over: switch autodrive off.
    TakeOver,
    /// The driver goes on before the car has stopped: end the game's braking.
    CancelBraking,
    /// Autodrive has stopped the car.
    Park,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Autodrive {
    on: bool,
    /// The game brakes the car to a stop, which goes on after autodrive is off.
    stopping: bool,
}

impl Autodrive {
    /// Once per tick, before [`Self::update`]. `starts_stopping`: the game began to brake the car
    /// to a stop since the last tick.
    pub fn observe(&mut self, on: bool, starts_stopping: bool) {
        let switched_on = on && !self.on;
        self.stopping = starts_stopping || (self.stopping && !switched_on);
        self.on = on;
    }

    /// The car isn't the driver's yet: autodrive is on, or still stopping it.
    pub fn drives(&self) -> bool {
        self.on || self.stopping
    }

    /// `controls`: the driver's own. What was already pressed when autodrive started must be let
    /// go first. While `paused` nothing takes over.
    pub fn update(
        &mut self,
        controls: &Controls,
        speed_m_s: f32,
        paused: bool,
    ) -> Option<AutodriveAction> {
        if !self.drives() {
            return None;
        }
        let driver_acts = [&controls.throttle, &controls.brake, &controls.handbrake]
            .iter()
            .any(|axis| axis.just_pressed());
        if driver_acts && !paused {
            let action = if self.stopping {
                AutodriveAction::CancelBraking
            } else {
                AutodriveAction::TakeOver
            };
            self.stopping = false;
            Some(action)
        } else if self.stopping && ParkingBrake::can_hold(speed_m_s) {
            self.stopping = false;
            Some(AutodriveAction::Park)
        } else {
            None
        }
    }
}
