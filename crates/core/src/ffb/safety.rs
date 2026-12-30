//! The safety gate (`docs/design/ffb/safety.md`): the force is zero unless the wheel is open,
//! the game window is focused, the player drives a car, the kill switch is off, the game isn't
//! in a menu, slowed down or in photo mode, and the game updated the car's inputs within
//! [`WATCHDOG`]. The input update stops in the pause menu and while loading, but not in photo
//! mode, the hub menus or slowed time, hence the separate checks; the time system's paused
//! flag isn't used because it reads true while driving.

use std::time::{Duration, Instant};

/// No player-vehicle input update, or no fresh game frame, for this long closes the gate.
pub const WATCHDOG: Duration = Duration::from_millis(100);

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
    /// Time is slowed, the UI says a menu is open, or photo mode is on.
    Paused = 6,
}

impl Gate {
    /// Each gate's short name, by number (`Gate::Paused as usize`), for recordings.
    pub const NAMES: [&'static str; 7] = [
        "open",
        "no_wheel",
        "unfocused",
        "not_driving",
        "watchdog",
        "killed",
        "paused",
    ];

    pub fn name(self) -> &'static str {
        match self {
            Gate::Open => "open",
            Gate::NoWheel => "no wheel",
            Gate::Unfocused => "unfocused",
            Gate::NotDriving => "not driving",
            Gate::Watchdog => "watchdog (car not updated)",
            Gate::Killed => "killed (kill switch key or FFB button)",
            Gate::Paused => "menu / slowed / photo mode",
        }
    }
}

/// The game frame's part of the gate.
#[derive(Clone, Copy, Debug)]
pub struct GateInputs {
    pub driving: bool,
    /// A hub menu, slowed time or photo mode (not the time system's paused state).
    pub paused: bool,
    /// The game's player-vehicle update counter; the watchdog watches it change.
    pub player_updates: u32,
}

/// The gate's state on the device thread: the kill switch and the watchdog.
pub(super) struct Safety {
    pub(super) killed: bool,
    last_player_updates: u32,
    last_update_seen: Option<Instant>,
}

impl Safety {
    pub(super) fn new() -> Self {
        Safety {
            killed: false,
            last_player_updates: 0,
            last_update_seen: None,
        }
    }

    /// The gate for a frame made at `at` with inputs `g`, checked at `now`, with the device's
    /// own view of the wheel and the focus.
    pub(super) fn check(
        &mut self,
        g: &GateInputs,
        wheel: bool,
        focused: bool,
        at: Instant,
        now: Instant,
    ) -> Gate {
        if g.player_updates != self.last_player_updates {
            self.last_player_updates = g.player_updates;
            self.last_update_seen = Some(now);
        }
        let updated = self
            .last_update_seen
            .is_some_and(|t| now.saturating_duration_since(t) <= WATCHDOG);
        let fresh = now.saturating_duration_since(at) <= WATCHDOG;
        if self.killed {
            Gate::Killed
        } else if !wheel {
            Gate::NoWheel
        } else if !focused {
            Gate::Unfocused
        } else if !g.driving {
            Gate::NotDriving
        } else if g.paused {
            Gate::Paused
        } else if !updated || !fresh {
            Gate::Watchdog
        } else {
            Gate::Open
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPEN: GateInputs = GateInputs {
        driving: true,
        paused: false,
        player_updates: 1,
    };

    #[test]
    fn kill_switch_beats_everything() {
        let mut safety = Safety::new();
        safety.killed = true;
        let now = Instant::now();
        assert_eq!(safety.check(&OPEN, true, true, now, now), Gate::Killed);
        let closed = GateInputs {
            driving: false,
            paused: true,
            ..OPEN
        };
        assert_eq!(safety.check(&closed, false, false, now, now), Gate::Killed);
    }

    #[test]
    fn closes_for_each_condition() {
        let now = Instant::now();
        let gate = |g: GateInputs, wheel: bool, focused: bool| {
            Safety::new().check(&g, wheel, focused, now, now)
        };
        assert_eq!(gate(OPEN, true, true), Gate::Open);
        assert_eq!(gate(OPEN, false, true), Gate::NoWheel);
        assert_eq!(gate(OPEN, true, false), Gate::Unfocused);
        let not_driving = GateInputs {
            driving: false,
            ..OPEN
        };
        assert_eq!(gate(not_driving, true, true), Gate::NotDriving);
        let paused = GateInputs {
            paused: true,
            ..OPEN
        };
        assert_eq!(gate(paused, true, true), Gate::Paused);
        // A fresh gate has never seen the counter, so 0 (unchanged) never opens it.
        let unchanged = GateInputs {
            player_updates: 0,
            ..OPEN
        };
        assert_eq!(gate(unchanged, true, true), Gate::Watchdog);
    }

    #[test]
    fn watchdog_closes_when_updates_stop() {
        let mut safety = Safety::new();
        let start = Instant::now();
        let mut check = |g: &GateInputs, now: Instant| safety.check(g, true, true, now, now);
        assert_eq!(check(&OPEN, start), Gate::Open);
        assert_eq!(check(&OPEN, start + WATCHDOG), Gate::Open);
        let late = start + WATCHDOG + Duration::from_millis(1);
        assert_eq!(check(&OPEN, late), Gate::Watchdog);
        let resumed = GateInputs {
            player_updates: 2,
            ..OPEN
        };
        assert_eq!(check(&resumed, late), Gate::Open);
    }
}
