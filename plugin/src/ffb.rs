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
//! Base effects (docs/tasks/08-ffb/08.2-08.4), behind the same gate and fade:
//! - centering: the device spring, fading in with speed (sims cut spring force when parked
//!   because it oscillates);
//! - parking weight: the device friction, strongest at a standstill;
//! - damping: the device damper, a little stronger at a standstill;
//! - soft lock: a constant-force wall past the steering range, full force within
//!   [`SOFT_LOCK_RAMP`], added after the gain (OpenFFBoard's endstop pattern) and not slewed.
//!
//! The device effects run in the wheel's firmware; we only set their strength each tick.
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

/// Half the G923's rotation (900° lock to lock), for degrees to wheel position (±1).
const WHEEL_HALF_DEG: f32 = 450.0;
/// Degrees past the steering range to reach full wall force (OpenFFBoard: about 10°).
const SOFT_LOCK_RAMP: f32 = 10.0 / WHEEL_HALF_DEG;
/// Wall force at the end of the ramp.
const SOFT_LOCK_FORCE: f32 = 1.0;

/// Device effect strengths (0..1 of the device maximum) parked → moving, and the speeds
/// (m/s) over which they blend. First guesses, to tune by feel.
const SPRING: (f32, f32) = (0.0, 0.35);
const SPRING_SPEEDS: (f32, f32) = (1.0, 8.0);
const FRICTION: (f32, f32) = (0.35, 0.05);
const FRICTION_SPEEDS: (f32, f32) = (0.0, 5.0);
const DAMPER: (f32, f32) = (0.25, 0.12);
const DAMPER_SPEEDS: (f32, f32) = (0.0, 10.0);

/// `parked` below `speeds.0`, `moving` above `speeds.1`, linear between.
fn by_speed(speed: f32, (parked, moving): (f32, f32), (from, to): (f32, f32)) -> f32 {
    let t = ((speed.abs() - from) / (to - from)).clamp(0.0, 1.0);
    parked + (moving - parked) * t
}

/// Soft-lock force at wheel `position` (±1, right positive) with the wall at ±`lock`:
/// zero inside, pushing back toward center past it.
fn soft_lock(position: f32, lock: f32) -> f32 {
    let past = position.abs() - lock;
    if past <= 0.0 {
        return 0.0;
    }
    -position.signum() * SOFT_LOCK_FORCE * (past / SOFT_LOCK_RAMP).min(1.0)
}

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
    /// Wheel position, ±1 (right positive), if read this tick.
    pub position: Option<f32>,
    /// The car's forward speed, m/s.
    pub speed: f32,
    /// Soft-lock wall position (±, same scale as `position`), or `None` for no wall.
    pub lock: Option<f32>,
}

/// One tick's result, for the wheel, the overlay and the telemetry CSV.
#[derive(Clone, Copy, Debug)]
pub struct Output {
    pub requested: f32,
    pub force: f32,
    pub gate: Gate,
    pub fade: f32,
    pub clipped: bool,
    /// The soft-lock part of `force` (after the fade).
    pub soft_lock: f32,
    /// Device effect strengths, 0..1 (zero while the gate is closed).
    pub spring: f32,
    pub damper: f32,
    pub friction: f32,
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
            return Output { requested, force: 0.0, gate, fade: 0.0, clipped: false, soft_lock: 0.0, spring: 0.0, damper: 0.0, friction: 0.0 };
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

        let lock = match (c.position, c.lock) {
            (Some(position), Some(lock)) => soft_lock(position, lock) * fade,
            _ => 0.0,
        };
        // The wall goes on top of the gained effects, which leave it headroom; one clip at the end.
        let force = (self.shaped * GAIN * fade + lock).clamp(-1.0, 1.0);
        Output {
            requested,
            force,
            gate,
            fade,
            clipped,
            soft_lock: lock,
            spring: by_speed(c.speed, SPRING, SPRING_SPEEDS) * fade,
            damper: by_speed(c.speed, DAMPER, DAMPER_SPEEDS) * fade,
            friction: by_speed(c.speed, FRICTION, FRICTION_SPEEDS) * fade,
        }
    }
}
