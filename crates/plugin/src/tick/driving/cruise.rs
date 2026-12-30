//! Cruise control on the car the player drives, and what it tells them.

use std::time::Instant;

use dryverpunk_input::cruise::{Cruise, CruiseBlock, CruiseChange, CruiseConfig};
use dryverpunk_logic::units::SpeedUnit;
use red4ext_rs::PluginOps;

use super::{Driving, Tick};
use crate::Dryverpunk;
use crate::game::{dash_speed, player_vehicle};
use crate::log::{info, warn};
use crate::natives::hud;

const MESSAGE_S: f32 = 3.0;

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
            self.tell(change, t.settings.hud_wheel);
        }
    }

    /// `None` while off.
    pub fn cruise_set_speed_m_s(&self) -> Option<f32> {
        self.cruise.set_speed_m_s()
    }

    /// The set speed, in the driver's unit. `None` while off.
    pub fn cruise_speed_shown(&self) -> Option<f32> {
        let set_speed_m_s = self.cruise_set_speed_m_s()?;
        Some(self.cruise.config.unit.from_m_s(set_speed_m_s).round())
    }

    /// `hud_shown`: it shows the set speed, so what the driver just did needs no message.
    fn tell(&self, change: CruiseChange, hud_shown: bool) {
        let env = Dryverpunk::env();
        let text = self.text(change);
        info!(env, "{text}");
        let needs_message = match change {
            CruiseChange::SpeedSet | CruiseChange::SwitchedOff => !hud_shown,
            CruiseChange::Cancelled(_)
            | CruiseChange::Refused(_)
            | CruiseChange::NothingToResume => true,
        };
        if needs_message && let Err(error) = hud::show_message(&text, MESSAGE_S) {
            warn!(env, "cruise message not shown: {error}");
        }
    }

    fn text(&self, change: CruiseChange) -> String {
        match change {
            CruiseChange::SpeedSet => {
                let unit = match self.cruise.config.unit {
                    SpeedUnit::KmH => "km/h",
                    SpeedUnit::Mph => "mph",
                };
                let speed = self.cruise_speed_shown().unwrap_or(f32::NAN);
                format!("Cruise {speed} {unit}")
            }
            CruiseChange::SwitchedOff => "Cruise off".into(),
            CruiseChange::Cancelled(block) => format!("Cruise off: {}", name(block)),
            CruiseChange::Refused(block) => format!("Cruise not on: {}", name(block)),
            CruiseChange::NothingToResume => "Cruise not on: no speed set yet".into(),
        }
    }
}

fn name(block: CruiseBlock) -> &'static str {
    match block {
        CruiseBlock::Brake => "brake",
        CruiseBlock::Clutch => "clutch",
        CruiseBlock::Handbrake => "handbrake",
        CruiseBlock::NotInGear => "not in gear",
        CruiseBlock::EngineOff => "engine off",
        CruiseBlock::Impact => "impact",
        CruiseBlock::Lugging => "shift down",
        CruiseBlock::TooSlow => "too slow",
    }
}
