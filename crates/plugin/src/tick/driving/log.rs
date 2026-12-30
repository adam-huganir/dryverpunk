//! What the gearbox writes to the plugin's log, for reports.

use dryverpunk_input::cruise::{CruiseBlock, CruiseChange};
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::engine::{EngineState, StartedBy};
use dryverpunk_input::gearbox::parking_brake::ParkingBrakeChange;
use dryverpunk_input::gearbox::shift_sound::ShiftCue;
use dryverpunk_logic::car::GearSpec;
use red4ext_rs::PluginOps;

use super::Tick;
use crate::Dryverpunk;
use crate::game::clutch_hook;
use crate::game::gear_ratios::{RatioError, RealGearRatios};
use crate::log::info;

/// Logs changes.
#[derive(Default)]
pub struct GearboxLog {
    engine_state: EngineState,
    gears: Vec<GearSpec>,
    /// The car and the gear the slipping clutch last worked.
    clutch_gear: Option<(usize, i32)>,
}

impl GearboxLog {
    pub fn update(&mut self, car: &Car, t: &Tick) {
        self.engine(car);
        self.gears(car);
        self.clutch(t.vehicle);
    }

    fn engine(&mut self, car: &Car) {
        let state = car.engine.simulated.state();
        let was = std::mem::replace(&mut self.engine_state, state);
        let (was_name, name) = (was.name(), state.name());
        if was_name == name {
            return;
        }
        let env = Dryverpunk::env();
        match state {
            EngineState::Stalling { stall_cause, .. } => info!(
                env,
                "engine stalling ({}) in gear {} at {:.1} m/s: engine {:.0} rpm, clutch {}",
                stall_cause.name(),
                car.drivetrain.gearbox.current_gear,
                car.motion.speed_m_s,
                car.engine.rpm.unwrap_or(f32::NAN),
                clutch_hook::status()
            ),
            EngineState::Off { stall_cause, .. } => {
                info!(env, "engine {} -> off ({})", was_name, stall_cause.name());
            }
            EngineState::Cranking { started_by, .. } => info!(
                env,
                "engine cranking ({})",
                match started_by {
                    StartedBy::Button => "start input",
                    StartedBy::Throttle => "throttle",
                }
            ),
            EngineState::Running => info!(env, "engine {} -> running", was_name),
        }
    }

    fn gears(&mut self, car: &Car) {
        let gears = &car.drivetrain.gearbox.gears;
        if gears.is_empty() || *gears == self.gears {
            return;
        }
        self.gears.clone_from(gears);
        let engine = &car.engine.spec;
        info!(
            Dryverpunk::env(),
            "gears of the car, engine {:.0} to {:.0} rpm: {gears:?}",
            engine.idle_rpm,
            engine.max_rpm
        );
    }

    /// What the clutch model works from, once per gear.
    fn clutch(&mut self, vehicle: usize) {
        let gear = clutch_hook::gear();
        if gear < 1 || self.clutch_gear == Some((vehicle, gear)) {
            return;
        }
        // The first physics step in the gear fills it.
        let Some((drive, step_s)) = clutch_hook::last() else {
            return;
        };
        self.clutch_gear = Some((vehicle, gear));
        info!(
            Dryverpunk::env(),
            "clutch in gear {gear}: step {step_s:.4} s, engine torque parts {:?}, {drive:?}",
            clutch_hook::torque_parts()
        );
    }
}

/// `changed`: whether they are real now, when that changed.
pub fn gear_ratios(changed: Result<Option<bool>, RatioError>, ratios: &RealGearRatios) {
    match changed {
        Ok(None) => {}
        Ok(Some(true)) => info!(
            Dryverpunk::env(),
            "real gear ratios on, the game's lines: {}",
            ratios.game_lines()
        ),
        Ok(Some(false)) => info!(Dryverpunk::env(), "real gear ratios off"),
        Err(error) => info!(
            Dryverpunk::env(),
            "real gear ratios not possible: {error}; the game's lines: {}",
            ratios.game_lines()
        ),
    }
}

pub fn parking_brake(change: ParkingBrakeChange) {
    let state = match change {
        ParkingBrakeChange::Latched => "on",
        ParkingBrakeChange::LetGo => "off",
        ParkingBrakeChange::PulledAway => "off (pulling away)",
    };
    info!(Dryverpunk::env(), "parking brake {state}");
}

/// `set_speed`: in `unit`.
pub fn cruise(change: CruiseChange, set_speed: Option<f32>, unit: &str) {
    let env = Dryverpunk::env();
    match change {
        CruiseChange::SpeedSet => {
            info!(env, "cruise {:.0} {unit}", set_speed.unwrap_or(f32::NAN));
        }
        CruiseChange::SwitchedOff => info!(env, "cruise off"),
        CruiseChange::Cancelled(block) => info!(env, "cruise off: {}", cruise_block(block)),
        CruiseChange::Refused(block) => info!(env, "cruise refused: {}", cruise_block(block)),
        CruiseChange::NothingToResume => info!(env, "cruise refused: no speed set yet"),
    }
}

fn cruise_block(block: CruiseBlock) -> &'static str {
    match block {
        CruiseBlock::Brake => "brake",
        CruiseBlock::Clutch => "clutch",
        CruiseBlock::Handbrake => "handbrake",
        CruiseBlock::NotInGear => "not in gear",
        CruiseBlock::EngineOff => "engine off",
        CruiseBlock::Impact => "impact",
        CruiseBlock::Lugging => "engine too slow for the gear",
        CruiseBlock::TooSlow => "too slow",
    }
}

/// `result`: what came of playing it.
pub fn shift_sound(cue: ShiftCue, result: &str) {
    info!(
        Dryverpunk::env(),
        "gear-change sound {:?} into {}: {result}", cue.direction, cue.gear
    );
}
