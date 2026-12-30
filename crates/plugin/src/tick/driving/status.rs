//! The gearbox in one line, for the overlay and the recordings.

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::control::Decision;
use dryverpunk_input::gearbox::engine::EngineState;
use dryverpunk_input::gearbox::refusal::Refused;
use dryverpunk_input::gearbox::stall::StallCause;

use super::{ActiveTransmission, Driving, Tick};
use crate::game::{clutch_hook, gear_hook};
use crate::natives::hud::{self, EngineShown, RefusalShown};

impl Driving {
    /// Running when the gears weren't written this tick.
    pub fn engine_shown(&self) -> EngineShown {
        if self.decision.is_none() {
            return EngineShown::Running;
        }
        match self.car.engine.simulated.state() {
            EngineState::Running => EngineShown::Running,
            EngineState::Stalling { .. } => EngineShown::Stalling,
            EngineState::Cranking { .. } => EngineShown::Starting,
            EngineState::Off {
                stall_cause: StallCause::SwitchedOff,
                ..
            } => EngineShown::SwitchedOff,
            EngineState::Off { .. } => EngineShown::Stalled,
        }
    }

    pub fn refusal_shown(&self) -> RefusalShown {
        match self.decision.and_then(|decision| decision.refused) {
            None => RefusalShown::None,
            Some(Refused::NoClutch) => RefusalShown::NoClutch,
            Some(Refused::OverRev) => RefusalShown::OverRev,
            Some(Refused::RollingForward) => RefusalShown::RollingForward,
        }
    }

    pub fn status(&self, t: &Tick) -> String {
        if let Some(position) = self.prnd() {
            return format!("prnd {}", position.letter());
        }
        if t.settings.enabled && t.settings.gearbox_manual {
            if !gear_hook::installed() {
                return "off (gear hook not installed)".into();
            }
            if hud::autodrive() == Some(true) {
                return "off (autodrive)".into();
            }
        }
        match (&self.transmission, &self.decision, self.write_error) {
            (_, Some(decision), _) => self.decision_text(decision, t),
            (_, None, Some(error)) => format!("on, {error} (not written)"),
            (ActiveTransmission::Manual(_), None, None) if t.input.is_none() => {
                "on, no wheel".into()
            }
            (ActiveTransmission::Manual(_), None, None) => "on, not focused".into(),
            _ if t.manual => "on, not driving".into(),
            _ => "off".into(),
        }
    }

    fn decision_text(&self, decision: &Decision, t: &Tick) -> String {
        let strict_clutch = t.settings.strict_clutch;
        let clutch = &self.car.drivetrain.clutch;
        let mut text = format!(
            "on, gear {} (engaged {})",
            decision.selection.gear,
            decision.game_gear.unwrap_or(Gear::Neutral)
        );
        if clutch.disengaged_automatically {
            text += "  clutch auto";
        } else if clutch.disengaged_by_pedal {
            text += "  clutch in";
        }
        if let Some(engagement) = decision.clutch_engagement {
            text += &format!(
                "  clutch {:.0}% {}",
                engagement * 100.0,
                clutch_hook::status()
            );
        }
        if decision.holding {
            text += "  held";
        }
        if strict_clutch {
            text += "  strict";
        }
        if let Some(rpm) = decision.shift_rpm {
            text += &format!("  revs to {rpm:.0}");
        }
        if decision.engine_rpm.is_some() {
            text += "  clutch pull";
        }

        let engine = self.car.engine.simulated.state();
        text + match (engine, decision.refused) {
            (EngineState::Running, None) => "",
            (EngineState::Running, Some(Refused::NoClutch)) => "  needs the clutch",
            (EngineState::Running, Some(Refused::OverRev)) => "  too fast for this gear",
            (EngineState::Running, Some(Refused::RollingForward)) => {
                "  rolling forward, R waits for a stop"
            }
            (EngineState::Cranking { .. }, _) => "  STARTING",
            (EngineState::Stalling { stall_cause, .. }, _) => match stall_cause {
                StallCause::Speed => "  STALLING (too slow for the gear)",
                StallCause::StoppedInGear => "  STALLING (stopped without the clutch)",
                StallCause::Clutch => "  STALLING (the clutch held it down)",
                StallCause::WrongWay => "  STALLING (rolling against the gear)",
                StallCause::NoClutch => "  STALLING (shifted without the clutch)",
                StallCause::SwitchedOff => "  SWITCHED OFF",
            },
            (
                EngineState::Off {
                    stall_cause: StallCause::SwitchedOff,
                    ..
                },
                _,
            ) => "  SWITCHED OFF: press the start button",
            (EngineState::Off { .. }, _) if !t.throttle_may_start() => {
                "  STALLED: press the start button"
            }
            (EngineState::Off { .. }, _) if strict_clutch => {
                "  STALLED: clutch in or neutral, then start"
            }
            (EngineState::Off { .. }, _) => "  STALLED: throttle to start",
        }
    }
}
