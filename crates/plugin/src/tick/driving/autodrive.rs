//! Between the game's autodrive and the driver. The game reads the driver's pedals from its own
//! inputs, which the wheel's never reach.

use dryverpunk_input::autodrive::{Autodrive, AutodriveAction};
use red4ext_rs::{PluginOps, call};

use super::{Driving, Tick};
use crate::Dryverpunk;
use crate::log::{info, warn};

impl Driving {
    /// From the driver's own controls.
    pub(super) fn update_autodrive(&mut self, t: &Tick) {
        if t.vehicle == 0 || !t.settings.enabled || t.pedals.is_none() {
            self.autodrive = Autodrive::default();
            self.parks_next = false;
            return;
        }
        let paused = t.menu || !t.focused;
        let Some(action) = self.autodrive.update(&self.driver, t.speed, paused) else {
            return;
        };
        self.parks_next = action == AutodriveAction::Park;
        let env = Dryverpunk::env();
        let done = match action {
            AutodriveAction::TakeOver => call!("DryverpunkVehicle_StopAutodrive;" () -> bool),
            AutodriveAction::CancelBraking => {
                call!("DryverpunkVehicle_EndForcedBraking;" () -> bool)
            }
            AutodriveAction::Park => Ok(true),
        };
        match done {
            Ok(true) => info!(env, "autodrive: {}", name(action)),
            Ok(false) => info!(env, "autodrive: {} not possible now", name(action)),
            Err(error) => warn!(env, "autodrive: {} failed: {error}", name(action)),
        }
    }
}

fn name(action: AutodriveAction) -> &'static str {
    match action {
        AutodriveAction::TakeOver => "the driver takes over",
        AutodriveAction::CancelBraking => "the driver ends the braking",
        AutodriveAction::Park => "parked",
    }
}
