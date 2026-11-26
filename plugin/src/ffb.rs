//! Force feedback output: the safety gate and output shaping (docs/tasks/08-ffb/08.10 and
//! 08.9). Every force request goes through [`Ffb::update`] before it reaches the wheel.
//!
//! Gate (docs/ffb/safety.md): the force is zero unless the wheel is open, the game window
//! is focused, the player drives a car, the kill switch is off, the game isn't paused, in a
//! menu, slowed down (radial menu, scanner) or in photo mode, and the game updated that car's driving inputs within
//! [`WATCHDOG`]. The watchdog uses the `UpdateVehicleCameraInput` detour (vehicle_input.rs),
//! which stops in the pause menu and while loading but not in photo mode or the hub menus
//! (map, inventory...) or slowed time, hence the separate paused / menu / photo mode check. After any closed state the force fades back
//! in over [`FADE_IN`].
//!
//! Shaping (docs/ffb/model-v1.md#output-shaping): clamp to ±1 (counted as clipping), lift
//! forces above [`EPSILON`] past the G923's weak zone near zero ([`MIN_FORCE`]), limit the
//! slew rate, then apply the master gain and the fade.
//!
//! Exploratory: constants, not config yet (Phase 1 TOML).

use std::time::{Duration, Instant};

/// No player-vehicle input update for this long closes the gate.
const WATCHDOG: Duration = Duration::from_millis(100);
/// Time to fade from zero to full force after the gate opens.
const FADE_IN: Duration = Duration::from_millis(500);
/// Master gain on the shaped force (`gain` in the FFB model).
const GAIN: f32 = 0.8;
/// Output offset for any force above [`EPSILON`], so small forces get past the G923's
/// weak zone near zero (`m` in the FFB model).
const MIN_FORCE: f32 = 0.04;
/// Requests smaller than this are zero, so nothing buzzes at center (`eps`).
const EPSILON: f32 = 0.01;
/// Largest output change per second (the model's 0.15 per tick at about 60 Hz).
const SLEW_PER_SECOND: f32 = 9.0;

/// Why the gate is closed, or [`Gate::Open`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gate {
    Open = 0,
    NoWheel = 1,
    Unfocused = 2,
    NotDriving = 3,
    /// The game stopped updating the car's inputs (pause, menu, photo mode, loading...).
    Watchdog = 4,
    Killed = 5,
    /// The time system says paused or slowed, the UI says a menu is open, or photo mode is on.
    Paused = 6,
}

impl Gate {
    pub fn name(self) -> &'static str {
        match self {
            Gate::Open => "open",
            Gate::NoWheel => "no wheel",
            Gate::Unfocused => "unfocused",
            Gate::NotDriving => "not driving",
            Gate::Watchdog => "watchdog (car not updated)",
            Gate::Killed => "killed (F8)",
            Gate::Paused => "paused / menu / slowed / photo mode",
        }
    }
}

/// What the gate needs to know this tick.
pub struct Conditions {
    pub wheel: bool,
    pub focused: bool,
    pub driving: bool,
    /// The game's paused state, a hub menu (via CET), slowed time or photo mode.
    pub paused: bool,
    /// `vehicle_input`'s player-vehicle update counter; the watchdog watches it change.
    pub player_updates: u32,
}

/// One tick's result, for the wheel, the overlay and the telemetry CSV.
#[derive(Clone, Copy, Debug)]
pub struct Output {
    pub requested: f32,
    pub force: f32,
    pub gate: Gate,
    pub fade: f32,
    pub clipped: bool,
}

pub struct Ffb {
    killed: bool,
    last_tick: Instant,
    last_player_updates: u32,
    last_update_seen: Option<Instant>,
    opened_at: Option<Instant>,
    shaped: f32,
    pub clipped_ticks: u64,
    pub ticks: u64,
}

impl Ffb {
    pub fn new() -> Self {
        Ffb {
            killed: false,
            last_tick: Instant::now(),
            last_player_updates: 0,
            last_update_seen: None,
            opened_at: None,
            shaped: 0.0,
            clipped_ticks: 0,
            ticks: 0,
        }
    }

    /// Kill switch: toggles; while killed the force stays zero.
    pub fn toggle_kill(&mut self) {
        self.killed = !self.killed;
    }

    fn gate(&mut self, c: &Conditions, now: Instant) -> Gate {
        if c.player_updates != self.last_player_updates {
            self.last_player_updates = c.player_updates;
            self.last_update_seen = Some(now);
        }
        let updated = self.last_update_seen.is_some_and(|t| now.duration_since(t) <= WATCHDOG);
        if self.killed {
            Gate::Killed
        } else if !c.wheel {
            Gate::NoWheel
        } else if !c.focused {
            Gate::Unfocused
        } else if !c.driving {
            Gate::NotDriving
        } else if c.paused {
            Gate::Paused
        } else if !updated {
            Gate::Watchdog
        } else {
            Gate::Open
        }
    }

    /// Gate and shape `requested` (full scale ±1, right positive) into the force to send.
    pub fn update(&mut self, requested: f32, c: &Conditions) -> Output {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;
        self.ticks += 1;

        let gate = self.gate(c, now);
        if gate != Gate::Open {
            // Closed: zero at once (no slew down), and restart the fade-in.
            self.opened_at = None;
            self.shaped = 0.0;
            return Output { requested, force: 0.0, gate, fade: 0.0, clipped: false };
        }
        let opened = *self.opened_at.get_or_insert(now);
        let fade = (now.duration_since(opened).as_secs_f32() / FADE_IN.as_secs_f32()).min(1.0);

        let clipped = requested.abs() > 1.0;
        if clipped {
            self.clipped_ticks += 1;
        }
        let t = if requested.is_finite() { requested.clamp(-1.0, 1.0) } else { 0.0 };
        let target = if t.abs() > EPSILON { t.signum() * (MIN_FORCE + (1.0 - MIN_FORCE) * t.abs()) } else { 0.0 };
        let step = SLEW_PER_SECOND * dt.max(0.001);
        self.shaped += (target - self.shaped).clamp(-step, step);

        let force = self.shaped * GAIN * fade;
        Output { requested, force, gate, fade, clipped }
    }
}
