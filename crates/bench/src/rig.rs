//! The wheel on the bench.

use dryverpunk::directinput::{Condition, Wheel};
use dryverpunk::input::{AXIS_MAX, State};
use dryverpunk_mixer::Force;
use windows::Win32::Foundation::HWND;

use crate::board::Rim;

/// The force is cut when the rim gets this far from where the force began.
const MAX_TRAVEL_DEG: f32 = 120.0;

pub struct Rig {
    wheel: Wheel,
    /// Where the rim was when the force began, while there is one.
    began_deg: Option<f32>,
}

#[derive(Debug, thiserror::Error)]
pub enum RigError {
    #[error("{0}")]
    Wheel(#[from] windows::core::Error),
    #[error("stopped: the rim turned more than {MAX_TRAVEL_DEG}°, hold it firmer")]
    TurnedTooFar,
}

impl Rig {
    pub fn open(window: HWND) -> Result<Self, RigError> {
        Ok(Self {
            wheel: Wheel::open(window)?,
            began_deg: None,
        })
    }

    pub fn name(&self) -> &str {
        &self.wheel.info().name
    }

    /// `None` while nothing plays: the rim can then be turned freely.
    pub fn play(&mut self, force: Option<Force>, rim: Rim) -> Result<(), RigError> {
        let state = self.wheel.poll()?;
        let now_deg = self.rim_deg(&state);
        self.began_deg = force.map(|_| self.began_deg.unwrap_or(now_deg));
        let too_far = self
            .began_deg
            .is_some_and(|began_deg| (now_deg - began_deg).abs() > MAX_TRAVEL_DEG);
        let force = force.filter(|_| !too_far).unwrap_or(Force::ZERO);
        self.wheel.set_force(force.0)?;
        self.wheel.set_condition(Condition::Spring, rim.spring)?;
        self.wheel.set_condition(Condition::Damper, rim.damper)?;
        self.wheel
            .set_condition(Condition::Friction, rim.friction)?;
        if too_far {
            self.began_deg = None;
            return Err(RigError::TurnedTooFar);
        }
        Ok(())
    }

    fn rim_deg(&self, state: &State) -> f32 {
        let profile = self.wheel.profile();
        state.axes[profile.steer_axis] as f32 / AXIS_MAX as f32 * profile.rotation_deg / 2.0
    }
}
