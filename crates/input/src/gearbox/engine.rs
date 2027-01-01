use std::time::{Duration, Instant};

use dryverpunk_logic::car::EngineSpec;

use super::clutch::ClutchMode;
use super::input::Controls;
use super::stall::StallCause;

const DEFAULT_STALL_RECOVERY_TIME: Duration = Duration::from_millis(1000);
const DEFAULT_STRICT_STALL_RECOVERY_TIME: Duration = Duration::from_millis(500);
const DEFAULT_STARTER_CRANK_TIME: Duration = Duration::from_millis(500);
const DEFAULT_THROTTLE_AUTO_RESTART_DELAY: Duration = Duration::from_millis(1500);

pub struct Engine {
    pub spec: EngineSpec,
    /// Read from the game.
    pub rpm: Option<f32>,
    /// Read from the game; off when the game shuts the engine down.
    pub on: bool,
    /// The mod's own: the game's engine never stalls.
    pub simulated: SimulatedEngine,
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            spec: EngineSpec::default(),
            rpm: None,
            on: true,
            simulated: SimulatedEngine::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StartedBy {
    Button,
    Throttle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum EngineState {
    Off {
        stall_cause: StallCause,
        stalled_at: Instant,
    },
    Stalling {
        stall_cause: StallCause,
        stalled_at: Instant,
    },
    Cranking {
        started_by: StartedBy,
        started_at: Instant,
        stall_cause: StallCause,
        stalled_at: Instant,
    },
    #[default]
    Running,
}

impl EngineState {
    /// In the recordings, by [`Self::code`].
    pub const NAMES: [&'static str; 4] = ["running", "stalling", "off", "cranking"];

    pub fn code(self) -> u8 {
        match self {
            Self::Running => 0,
            Self::Stalling { .. } => 1,
            Self::Off { .. } => 2,
            Self::Cranking { .. } => 3,
        }
    }

    pub fn name(self) -> &'static str {
        Self::NAMES[usize::from(self.code())]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EngineConfig {
    /// How long a stall can still be saved.
    pub stall_recovery_time: Duration,
    /// The same with strict clutch.
    pub strict_stall_recovery_time: Duration,
    pub crank_time: Duration,
    /// From the stall until the throttle can restart it.
    pub throttle_auto_restart_delay: Duration,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            stall_recovery_time: DEFAULT_STALL_RECOVERY_TIME,
            strict_stall_recovery_time: DEFAULT_STRICT_STALL_RECOVERY_TIME,
            crank_time: DEFAULT_STARTER_CRANK_TIME,
            throttle_auto_restart_delay: DEFAULT_THROTTLE_AUTO_RESTART_DELAY,
        }
    }
}

/// Stalling and starting.
#[derive(Default)]
pub struct SimulatedEngine {
    pub config: EngineConfig,
    state: EngineState,
}

impl SimulatedEngine {
    /// `gear_not_engaged`: clutch disengaged or neutral, not the stall itself. Returns what
    /// started it, on the tick it starts.
    pub fn update(
        &mut self,
        stall: Option<StallCause>,
        gear_not_engaged: bool,
        controls: &Controls,
        throttle_start: bool,
        clutch_mode: ClutchMode,
        now: Instant,
    ) -> Option<StartedBy> {
        match self.state {
            EngineState::Off {
                stalled_at,
                stall_cause,
            } => {
                let started_by = if throttle_start
                    && stall_cause != StallCause::SwitchedOff
                    && now - stalled_at >= self.config.throttle_auto_restart_delay
                {
                    Some(StartedBy::Throttle)
                } else if controls.start.just_pressed() && gear_not_engaged {
                    Some(StartedBy::Button)
                } else {
                    None
                };
                if let Some(started_by) = started_by {
                    self.state = EngineState::Cranking {
                        started_at: now,
                        started_by,
                        stalled_at,
                        stall_cause,
                    };
                }
            }
            EngineState::Cranking {
                started_by,
                started_at,
                stall_cause,
                stalled_at,
            } => {
                let keeps_cranking = match started_by {
                    StartedBy::Button => gear_not_engaged,
                    StartedBy::Throttle => throttle_start,
                };
                if !keeps_cranking {
                    self.state = EngineState::Off {
                        stall_cause,
                        stalled_at,
                    };
                } else if now - started_at >= self.config.crank_time {
                    self.state = EngineState::Running;
                    return Some(started_by);
                }
            }
            EngineState::Running => {
                if let Some(stall_cause) = stall {
                    self.state = EngineState::Stalling {
                        stall_cause,
                        stalled_at: now,
                    };
                }
            }
            EngineState::Stalling {
                stall_cause,
                stalled_at,
            } => {
                let recovery_time = match clutch_mode {
                    ClutchMode::Strict => self.config.strict_stall_recovery_time,
                    ClutchMode::Assisted | ClutchMode::DualClutch => {
                        self.config.stall_recovery_time
                    }
                };
                let downshifted = stall_cause == StallCause::Speed && stall.is_none();
                if gear_not_engaged || downshifted {
                    self.state = EngineState::Running;
                } else if now - stalled_at >= recovery_time {
                    self.state = EngineState::Off {
                        stall_cause,
                        stalled_at,
                    };
                }
            }
        }
        None
    }

    /// The driver switches it off, without a shudder. Then only the start input starts it.
    pub fn switch_off(&mut self, now: Instant) {
        match self.state {
            EngineState::Running | EngineState::Stalling { .. } => {
                self.state = EngineState::Off {
                    stall_cause: StallCause::SwitchedOff,
                    stalled_at: now,
                };
            }
            EngineState::Off { .. } | EngineState::Cranking { .. } => {}
        }
    }

    /// Starts an engine that is off, without cranking, unless the driver switched it off. Returns
    /// whether it did.
    pub fn push_start(&mut self) -> bool {
        let starts = match self.state {
            EngineState::Off { stall_cause, .. } | EngineState::Cranking { stall_cause, .. } => {
                stall_cause != StallCause::SwitchedOff
            }
            EngineState::Running | EngineState::Stalling { .. } => false,
        };
        if starts {
            self.state = EngineState::Running;
        }
        starts
    }

    /// Another car: running.
    pub fn restart(&mut self) {
        self.state = EngineState::Running;
    }

    pub fn state(&self) -> EngineState {
        self.state
    }

    /// Not while it stalls or cranks.
    pub fn running(&self) -> bool {
        self.state == EngineState::Running
    }

    /// What stalled it or that it was switched off, until it runs again.
    pub fn stall_cause(&self) -> Option<StallCause> {
        match self.state {
            EngineState::Off { stall_cause, .. }
            | EngineState::Stalling { stall_cause, .. }
            | EngineState::Cranking { stall_cause, .. } => Some(stall_cause),
            EngineState::Running => None,
        }
    }
}
