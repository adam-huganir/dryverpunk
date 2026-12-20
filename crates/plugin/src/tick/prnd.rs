//! The PRND automatic (setting `gearbox.prnd`, docs/tasks/09-manual-gearbox.md#prnd-automatic):
//! with the manual gearbox off, the paddles and the H-shifter select P, R, N or D
//! (`gearbox::PrndSelector`) and the pedals are routed by it (`gearbox::prnd_pedals`). The
//! game's automatic keeps choosing the forward gears; nothing is written to the transmission.
//! P holds the game's handbrake, which the tick adds to the pad's handbrake button.

use std::time::Instant;

use dryverpunk_core::gearbox::{self, Lever, LeverStart, Prnd, PrndPedals, PrndSelector};
use dryverpunk_core::input::Gear;

/// A car entered (or the mode switched on) above this speed (m/s) starts in D, else in N.
const ADOPT_DRIVE_SPEED: f32 = 1.0;

/// What the selector reads each tick.
pub struct PrndInput {
    /// The mode applies: `gearbox.prnd` on, the manual gearbox off, Dryverpunk on.
    pub on: bool,
    /// The player car's object address (0 when not driving).
    pub vehicle: usize,
    /// Forward speed, m/s.
    pub speed: f32,
    /// The paddles (or a sequential shifter) held; false when they don't step.
    pub up: bool,
    pub down: bool,
    /// The H-shifter's position, `None` when it doesn't select (paddles only, no shifter).
    pub lever: Option<Gear>,
    /// A menu is open: the paddles are the pad's bumpers there.
    pub menu: bool,
    /// The (throttle, brake) pedals, `None` without a wheel.
    pub pedals: Option<(f32, f32)>,
    /// The throttle D and R creep with at a standstill (setting `gearbox.prnd_creep`).
    pub creep: f32,
}

#[derive(Default)]
pub struct PrndBox {
    /// The car and on/off state the position belongs to; when either changes it starts again.
    started_for: (usize, bool),
    selector: PrndSelector,
    lever: Lever,
    lever_start: LeverStart,
    /// This tick's position; `None` when the mode is off or not driving.
    pub pos: Option<Prnd>,
    /// This tick's game inputs and hold; `None` when off or without pedals.
    pub pedals: Option<PrndPedals>,
}

impl PrndBox {
    pub fn update(&mut self, input: &PrndInput, now: Instant) {
        if self.started_for != (input.vehicle, input.on) {
            self.started_for = (input.vehicle, input.on);
            self.selector = PrndSelector::default();
            self.lever_start.reset();
            self.pedals = None;
            if input.speed.abs() > ADOPT_DRIVE_SPEED {
                self.selector.adopt(Prnd::D);
            }
        }
        if !input.on || input.vehicle == 0 {
            self.pos = None;
            self.pedals = None;
            return;
        }
        // Ignored until it moves in a new car, then each settled move sets the position.
        let h = input
            .lever
            .map(|g| self.lever.update(g, now))
            .and_then(|g| self.lever_start.update(g));
        let pos = if input.menu {
            self.selector.hold(input.up, input.down)
        } else {
            self.selector.update(input.up, input.down, h, input.speed)
        };
        self.pedals = input.pedals.map(|(throttle, brake)| {
            gearbox::prnd_pedals(pos, throttle, brake, input.speed, input.creep)
        });
        self.pos = Some(pos);
    }

    /// The game's handbrake is held for the selector this tick (P).
    pub fn hold(&self) -> bool {
        self.pedals.is_some_and(|p| p.hold)
    }

    /// The overlay's and the recording's status, `None` when off.
    pub fn status(&self) -> Option<String> {
        self.pos.map(|pos| format!("prnd {}", pos.name()))
    }
}
