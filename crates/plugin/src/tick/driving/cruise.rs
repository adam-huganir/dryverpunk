//! Cruise control on the car the player drives.

use std::time::Instant;

use dryverpunk_input::cruise::{Cruise, CruiseConfig};
use dryverpunk_logic::units::SpeedUnit;

use super::{Driving, Tick, log};
use crate::game::{dash_speed, player_vehicle};

impl Driving {
    /// From the driver's own controls. A new one for each car.
    pub(super) fn update_cruise(&mut self, t: &Tick, now: Instant) {
        let usable =
            t.settings.enabled && t.pedals.is_some() && !t.autodrive && player_vehicle::driving();
        let car = if usable { t.vehicle } else { 0 };
        if car != self.cruise_for {
            self.cruise_for = car;
            self.cruise = Cruise::new(CruiseConfig {
                unit: dash_speed::unit().unwrap_or_default(),
                ..CruiseConfig::default()
            });
        }
        if car == 0 {
            return;
        }
        let paused = t.menu || !t.focused;
        if paused && let Some(unit) = dash_speed::unit() {
            self.cruise.config.unit = unit; // may be changed in the menu
        }
        let in_gear = self.in_gear();
        let change = self
            .cruise
            .update(&self.driver, &self.car, in_gear, paused, now);
        if let Some(change) = change {
            let unit = self.cruise.config.unit;
            let set_speed = self
                .cruise
                .set_speed_m_s()
                .map(|speed_m_s| unit.from_m_s(speed_m_s));
            let unit_name = match unit {
                SpeedUnit::KmH => "km/h",
                SpeedUnit::Mph => "mph",
            };
            log::cruise(change, set_speed, unit_name);
        }
    }
}
