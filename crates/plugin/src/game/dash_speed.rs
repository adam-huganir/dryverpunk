//! The speed on the game's own dash: the car's, times the curve the game's HUD scripts use
//! (`vehicle_ui`/`speed_to_multiplier`, asked through `vehicle_actions.reds`).

use std::sync::atomic::{AtomicBool, Ordering};

use dryverpunk_logic::units::SpeedUnit;
use red4ext_rs::{PluginOps, call};

use crate::Dryverpunk;
use crate::log::{info, warn};

const MPH_PER_M_S: f32 = 2.236_94;
/// The true speeds the log lists the curve at.
const LOGGED_STEP_M_S: f32 = 2.5;
const LOGGED_STEPS: u8 = 48;

/// In mph, whatever unit the dash is set to. `None` without the scripts.
pub fn shown_mph(speed_m_s: f32) -> Option<f32> {
    let multiplier = multiplier(speed_m_s.abs()).ok()?;
    Some(speed_m_s.abs() * multiplier)
}

/// The game's speedometer setting. `None` without the scripts.
pub fn unit() -> Option<SpeedUnit> {
    let mph = call!("DryverpunkVehicle_SpeedometerInMph;" () -> bool).ok()?;
    Some(if mph { SpeedUnit::Mph } else { SpeedUnit::KmH })
}

/// The dash's mph per m/s.
fn multiplier(speed_m_s: f32) -> Result<f32, String> {
    call!("DryverpunkVehicle_DashMultiplier;Float" (speed_m_s) -> f32).map_err(|e| e.to_string())
}

/// The curve, once per game start. Call while driving.
pub fn log_once() {
    static LOGGED: AtomicBool = AtomicBool::new(false);
    if LOGGED.swap(true, Ordering::Relaxed) {
        return;
    }
    let points: Result<Vec<String>, String> = (0..=LOGGED_STEPS)
        .map(|step| {
            let speed_m_s = f32::from(step) * LOGGED_STEP_M_S;
            let multiplier = multiplier(speed_m_s)?;
            Ok(format!(
                "{:.1} -> {:.1} ({multiplier:.4})",
                speed_m_s * MPH_PER_M_S,
                speed_m_s * multiplier
            ))
        })
        .collect();
    let env = Dryverpunk::env();
    match points {
        Ok(points) => info!(
            env,
            "dash speed, true mph -> shown mph (shown mph per m/s): {}",
            points.join(", ")
        ),
        Err(error) => warn!(env, "dash speed not readable: {error}"),
    }
}
