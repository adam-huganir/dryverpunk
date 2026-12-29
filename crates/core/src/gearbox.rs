//! Manual gearbox logic (docs/tasks/09-manual-gearbox.md): the H-shifter or the paddles select
//! the gear, which the plugin writes into the transmission state
//! (docs/internals/memory-layout.md#transmission):
//!
//! - `[vehicle+0xbc8]+0x1c4` target gear: the last real gear, also in neutral (the game
//!   indexes a gear table with it, so never write −1 while moving), except −1 during the
//!   standstill hold below (only from under 0.3 m/s, at most 1 m/s);
//! - `[vehicle+0xbc8]+0x1c8` engaged gear: the gear while driving, −1 for neutral or with the
//!   clutch in (the game does this during every shift).
//!
//! The game's automatic must be blocked for the player's car (the plugin detours
//! `Transmission::ChangeGear` in `crates/plugin/src/game/gear_hook.rs` while this is active):
//! otherwise its shift attempts fight the writes and surge the car.
//!
//! Clutch: the clutch pedal past its bite setting (half by default), or an automatic clutch
//! while braking hard off the throttle, or braking near a stop or under the gear's stall speed
//! (each gear holds a minimum speed, so a stop needs the clutch in). Opened by a hard brake it
//! stays open until the brake is released, so a pedal hovering at the threshold doesn't flip
//! the gear in and out. With the throttle held too (left-foot braking) the gear stays in. This
//! works around the game's drivetrain and isn't a model of a real car, which keeps the gear
//! for engine braking: with a gear in, the game's engine falls to idle under hard braking and
//! locks the driven wheels, and the game's own automatic goes to neutral there too. Strict
//! clutch turns the automatic clutch off (below).
//!
//! Stall ([`Engine`]): the game holds each gear's minimum speed (TweakDB `minSpeed`) whatever
//! the throttle, so a high gear would launch the car from a stop. Instead the engine stalls
//! ([`StallCause`]) in 2nd or higher with the clutch out below that gear's stall speed
//! ([`stall_speeds`]: where the gear turns the engine near idle, never above the stall share of
//! its minimum speed; the full minimum with strict clutch), when a slipping clutch has held
//! the engine down until it dies ([`Inputs::dead`]), and in any gear with the clutch out while
//! the car rolls the other way over
//! `WRONG_WAY_SPEED` (1st rolling backward, R rolling forward). First it stalls for
//! `STALL_SHUDDER`: the FFB plays a shudder, no gear is engaged (no push) and the throttle
//! gives nothing, and the clutch in or neutral saves it, as does a downshift to a gear that
//! doesn't lug at this speed. Then it is off until started: it
//! starts again with the clutch in or no gear selected and the start input, after the starter
//! turns for `CRANK` (the crank plays meanwhile). Without strict
//! clutch the throttle alone starts it too ([`auto_start`]), and the gear then becomes the
//! one that fits the speed ([`gear_for_speed`]). These stalls are the H-shifter's: the paddles
//! work like a dual-clutch gearbox and never stall ([`Inputs::paddles`]). Their gear steps
//! down instead of lugging ([`Sequential::fit`]), and the automatic clutch opens near a stop
//! with strict clutch too.
//!
//! Pedals ([`route_pedals`]): the game's inputs mean different things by direction:
//! while it counts the car as reversing, decelerate drives backward and accelerate brakes. So
//! the throttle goes to decelerate in R and to accelerate otherwise; the brake goes to
//! decelerate rolling forward and to accelerate rolling backward. The game's own `isReversing`
//! can't choose: the brake pressed at a standstill sets it (it means "reverse" there).
//!
//! Hold: stopped, the game only holds a car still with target gear −1 (with a real target
//! gear it creeps). So once under `HOLD_SPEED` with the gear disengaged and the brake or
//! handbrake on, the target gear is written −1 (the engaged gear is −1 already, and is written
//! first); the brake keeps braking until the car is under `STOPPED_SPEED`, then sends
//! nothing (decelerate at a standstill only revs). The hold stays until the brake and
//! handbrake are both released, the gear engages or the car passes `HOLD_RELEASE_SPEED`; the
//! gap between the two speeds keeps a car sitting near `HOLD_SPEED` from flipping the target
//! gear. Released, the target gear is the selected one again and neutral rolls freely. If the
//! gearbox stops writing during a hold (alt-tab, out of the car, no wheel), the held
//! transmission gets its real target gear back at once.
//!
//! Handbrake: without strict clutch, near a stop it also disengages the gear (like the
//! brake's automatic clutch), so in 1st the handbrake holds the car instead of the gear
//! pulling it. With strict clutch it stalls instead (below).
//!
//! Strict clutch (`Inputs::strict_clutch`, setting): no clutch assists, so the clutch pedal
//! is needed to stop, and rev matching's clutch assists are off (the lift between gears, the
//! blip and the wait as a gear comes in from neutral and the clutch-down throttle cut:
//! `crates/plugin/src/game/transmission.rs`; a paddle downshift keeps its blip). Braking or the handbrake in gear with the clutch out and no throttle
//! stalls under that gear's stall speed (its full minimum speed, at least
//! `STOP_STALL_FLOOR`), in any gear (1st and R too); a gear also stalls below its full
//! minimum speed (else [`stall_speeds`]). The throttle keeps the engine running against the
//! brakes, so a hill start on the handbrake works. Moving the H-shifter into a gear without
//! the clutch ([`ClutchToShift`], which runs with strict clutch whatever
//! `gearbox.clutch_to_shift` says) stalls too, where clutch to shift alone only keeps the gear
//! out; a gear whose revs fit ([`revs_fit`]) goes in, and the paddles never need the clutch.
//! Like every stall it stays off until restarted.
//!

use std::time::{Duration, Instant};

use crate::input::Gear;
use dryverpunk_logic::time::Since;

/// Automatic clutch: brake pedal for a hard stop (it then stays open down to
/// `CLUTCH_STOP_BRAKE`); brake pedal, and the speed (m/s) under which it acts in any gear (in
/// a higher gear: under that gear's stall speed, if that is more).
const CLUTCH_HARD_BRAKE: f32 = 0.6;
const CLUTCH_STOP_BRAKE: f32 = 0.1;
const CLUTCH_STOP_SPEED: f32 = 4.0;

/// Strict clutch: the lowest stop-stall speed (m/s), for 1st's small minimum and R's none.
const STOP_STALL_FLOOR: f32 = 1.0;
/// Strict clutch: throttle over this keeps the engine running while braking (hill start).
const STOP_STALL_THROTTLE: f32 = 0.05;
/// A gear against the direction the car rolls, faster than this (m/s): R rolling forward
/// ([`reverse_allowed`]) or 1st rolling backward. The H-shifter's R and the paddles' R and P
/// don't go in, the paddles don't step from N into 1st, and a gear already in with the clutch
/// out stalls (`wrong_way`).
pub const WRONG_WAY_SPEED: f32 = 1.0;

/// Reverse may go in at `speed` (m/s, forward positive): the car doesn't roll forward faster
/// than [`WRONG_WAY_SPEED`]. One rule for the H-shifter ([`refuses_reverse`]), the paddles and
/// the PRND selector. NaN (unknown) doesn't block.
pub fn reverse_allowed(speed: f32) -> bool {
    speed.is_nan() || speed <= WRONG_WAY_SPEED
}

/// What the gearbox needs each tick.
pub struct Inputs<'a> {
    /// H-shifter position, `None` without a wheel reading.
    pub shifter: Option<Gear>,
    /// The clutch pedal counts as pressed ([`ClutchPedal`]).
    pub clutch_in: bool,
    /// The clutch is slipping (setting `gearbox.clutch_slip`), or it is closed and the driven
    /// wheels spin ([`spins_past_stall`]): the engine turns faster than the gear at this road
    /// speed, and the gear doesn't stall on it.
    pub slipping: bool,
    /// A half-engaged clutch has dragged the engine down to where it dies: the gear can stall
    /// though the pedal counts as pressed.
    pub choked: bool,
    /// The clutch has held the engine down there for too long: it dies in any forward gear, at
    /// any speed (1st only on the move: it may lug the car off from a stop).
    pub dead: bool,
    /// The plugin's own clutch works this gear (setting `gearbox.clutch_slip`, a gear from the
    /// H-shifter). With the throttle pressed the engine decides on a stall, not the road speed,
    /// and without strict clutch the handbrake opens the automatic clutch at any speed, as a
    /// rally car's does: locked wheels would stop the engine.
    pub own_clutch: bool,
    /// The engine was stalled last tick.
    pub was_stalled: bool,
    /// The engine turns clearly faster than the gear does at its stall speed
    /// ([`spins_past_stall`]).
    pub revving: bool,
    /// Brake pedal 0..1 (NaN if not seen yet, which never counts as pressed).
    pub brake: f32,
    /// Throttle pedal 0..1 (NaN if not seen yet): with strict clutch it keeps the engine
    /// running while braking.
    pub throttle: f32,
    /// The handbrake button is held (the wheel's button the plugin turns into the game's key).
    pub handbrake: bool,
    /// Forward speed, m/s.
    pub speed: f32,
    /// Forward gears of the current car (from the CET mod's gear table), `None` until known.
    pub forward_gears: Option<i32>,
    /// Each forward gear's minimum speed, m/s, 1st first (TweakDB `minSpeed`; NaN if unknown,
    /// which never stalls).
    pub min_speeds: &'a [f32],
    /// Strict clutch (setting `gearbox.strict_clutch`): no clutch assists, see the module doc.
    pub strict_clutch: bool,
    /// The speed each forward gear stalls under, 1st first ([`stall_speeds`]; NaN or missing
    /// never stalls).
    pub stall_speeds: &'a [f32],
    /// The selected gear isn't engaged yet and stays out, like a gear that won't go in.
    pub refused: Option<Refused>,
    /// Hill start assist keeps the standstill hold on ([`HillHold`]).
    pub hill_hold: bool,
    /// The gear is the paddles' (or a sequential shifter's), not the H-shifter's. They work like
    /// a dual-clutch gearbox: the gear never stalls the engine (it shifts down instead,
    /// [`Sequential::fit`]), and the automatic clutch opens near a stop with strict clutch too.
    pub paddles: bool,
    /// Strict clutch: 1st or R in from the H-shifter with the clutch up and the car held still,
    /// as against a wall ([`Blocked`]): the engine stalls ([`StallCause::StoppedInGear`]).
    pub blocked: bool,
    /// The throttle may start a stalled engine ([`auto_start`]): the setting
    /// `gearbox.throttle_start`, or no start input is bound.
    pub throttle_start: bool,
}

/// Why a selected gear stays out ([`Inputs::refused`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It would over-rev the engine at this speed ([`refuses_over_rev`]: the limits of
    /// setting `gearbox.over_rev_guard`, or the ceiling without it).
    OverRev,
    /// Reverse while the car rolls forward ([`refuses_reverse`]).
    RollingForward,
    /// The H-shifter moved into it without the clutch pedal ([`ClutchToShift`], setting
    /// `gearbox.clutch_to_shift`). With strict clutch it stalls the engine as well
    /// ([`StallCause::NoClutch`]).
    NoClutch,
}

impl Refused {
    /// Names for recordings, by [`Refused::code`]: 0 is none.
    pub const NAMES: [&'static str; 4] = ["none", "over_rev", "no_clutch", "rolling_forward"];

    /// The recording's number for `refused` (0 none).
    pub fn code(refused: Option<Refused>) -> u8 {
        match refused {
            None => 0,
            Some(Refused::OverRev) => 1,
            Some(Refused::NoClutch) => 2,
            Some(Refused::RollingForward) => 3,
        }
    }
}

/// What stalled the engine ([`Engine`]), for recordings and the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StallCause {
    /// 2nd or higher under the gear's stall speed ([`stall_speeds`]): the engine lugs.
    Speed,
    /// Strict clutch: braked to a stop in gear without the clutch, or held still in 1st or R
    /// with it up ([`Blocked`]).
    StoppedInGear,
    /// The slipping clutch held the engine down until it died (`clutch::Clutch::dead`).
    Clutch,
    /// The gear against the direction the car rolls (`WRONG_WAY_SPEED`).
    WrongWay,
    /// Strict clutch: the H-shifter moved into a gear without the clutch ([`Refused::NoClutch`]).
    NoClutch,
    /// Not a stall: the driver switched it off ([`Engine::switch_off`]). Only the start input
    /// starts it again, never the throttle.
    SwitchedOff,
}

impl StallCause {
    /// Names for recordings and the log, by [`StallCause::code`]: 0 is not stalled.
    pub const NAMES: [&'static str; 7] = [
        "none",
        "speed",
        "stopped_in_gear",
        "clutch",
        "wrong_way",
        "no_clutch",
        "switched_off",
    ];

    pub fn code(cause: Option<StallCause>) -> u8 {
        match cause {
            None => 0,
            Some(StallCause::Speed) => 1,
            Some(StallCause::StoppedInGear) => 2,
            Some(StallCause::Clutch) => 3,
            Some(StallCause::WrongWay) => 4,
            Some(StallCause::NoClutch) => 5,
            Some(StallCause::SwitchedOff) => 6,
        }
    }

    /// The name, as in [`StallCause::NAMES`].
    pub fn name(self) -> &'static str {
        Self::NAMES[usize::from(Self::code(Some(self)))]
    }
}

/// 1st → N with the paddles only below this speed (m/s), near a stop, where the automatic
/// clutch opens in any gear; with the clutch pedal pressed at any speed.
const PADDLE_NEUTRAL_SPEED: f32 = CLUTCH_STOP_SPEED;

/// Paddle shifting (docs/tasks/09-manual-gearbox.md): a sequential gear, R ↔ N ↔ 1 ↔ … ↔ the
/// car's top gear, moved one step per paddle press. With the H-shifter in use too, every
/// change of the H-shifter's position (neutral included) sets this gear, and the paddles go
/// on from there.
pub struct Sequential {
    gear: Gear,
    up_held: bool,
    down_held: bool,
    /// The H-shifter position last tick, to follow its changes.
    last_h: Option<Gear>,
    /// The gear was set by the H-shifter, not by a paddle or [`Sequential::adopt`].
    from_lever: bool,
    /// The clutch pedal is pressed ([`Sequential::clutch`]).
    clutch_in: bool,
}

impl Default for Sequential {
    fn default() -> Self {
        Sequential {
            gear: Gear::Neutral,
            up_held: false,
            down_held: false,
            last_h: None,
            from_lever: false,
            clutch_in: false,
        }
    }
}

impl Sequential {
    /// Start from the gear the game is in (switching the manual gearbox on while driving),
    /// instead of neutral: it isn't a shift. The H-shifter is ignored until it moves
    /// ([`LeverStart`]), and then sets the gear as usual.
    pub fn adopt(&mut self, gear: Gear) {
        self.gear = gear;
        self.from_lever = false;
    }

    /// Whether the clutch pedal is pressed, before [`Sequential::update`]: the down paddle then
    /// takes 1st to neutral at any speed.
    pub fn clutch(&mut self, clutch_in: bool) {
        self.clutch_in = clutch_in;
    }

    /// Start again in neutral (another car, or the paddles switched on), keeping which
    /// paddles are held: a paddle pressed before (to close the scanner, say) isn't a shift.
    pub fn restart(&mut self) {
        *self = Sequential {
            up_held: self.up_held,
            down_held: self.down_held,
            ..Sequential::default()
        };
    }

    /// This tick's gear. `up`/`down`: the paddles held; `h`: the H-shifter's position, or
    /// `None` when it's ignored; `forward`: the car's forward gears; `speed` in m/s.
    pub fn update(
        &mut self,
        up: bool,
        down: bool,
        h: Option<Gear>,
        forward: i32,
        speed: f32,
    ) -> Gear {
        if let Some(h) = h
            && self.last_h != Some(h)
        {
            self.gear = h;
            self.from_lever = true;
        }
        self.last_h = h;
        if up && !self.up_held {
            self.gear = next_up(self.gear, forward, speed);
            self.from_lever = false;
        }
        if down && !self.down_held {
            self.gear = next_down(self.gear, speed, self.clutch_in);
            self.from_lever = false;
        }
        (self.up_held, self.down_held) = (up, down);
        self.gear
    }

    /// Like a dual-clutch gearbox, a paddle gear never lugs: under its stall speed
    /// (`stall_speeds`, [`Inputs::stall_speeds`]) it steps down to the highest gear that pulls
    /// at `speed` (1st always does). So an upshift too high for the speed doesn't go in, and
    /// slowing down in a high gear shifts down. A gear the H-shifter set is left alone. Returns
    /// the gear now.
    pub fn fit(&mut self, stall_speeds: &[f32], speed: f32) -> Gear {
        if !self.from_lever {
            while let Gear::Forward(n) = self.gear
                && n >= 2
                && stalls(Some(i32::from(n)), false, speed, stall_speeds)
            {
                self.gear = Gear::Forward(n - 1);
            }
        }
        self.gear
    }

    /// The gear now, without reading the paddles.
    pub fn gear(&self) -> Gear {
        self.gear
    }

    /// The gear now was set by the H-shifter's last move, not by a paddle since.
    pub fn from_lever(&self) -> bool {
        self.from_lever
    }

    /// The down paddle has been held since a press that counted: it isn't a new press.
    pub fn down_held(&self) -> bool {
        self.down_held
    }

    /// Note which paddles are held without shifting (a menu is open and they are the pad's
    /// bumpers there), so a paddle still held when the menu closes doesn't shift.
    pub fn hold(&mut self, up: bool, down: bool) -> Gear {
        (self.up_held, self.down_held) = (up, down);
        self.gear
    }
}

/// A position of the PRND selector (docs/tasks/09-manual-gearbox.md#prnd-automatic): with
/// the manual gearbox off, the game's automatic picks the forward gears and the selector
/// decides what the pedals mean, so the brake never drives the car backward.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Prnd {
    /// Park: the pedals send nothing and the game's handbrake holds the car.
    P,
    /// Reverse: the throttle drives backward.
    R,
    /// Neutral: the throttle sends nothing.
    #[default]
    N,
    /// Drive: the throttle drives forward.
    D,
}

impl Prnd {
    /// Names for the HUD, recordings and the status, by [`Prnd::code`].
    pub const NAMES: [&'static str; 4] = ["P", "R", "N", "D"];

    /// The position's number: 0 P, 1 R, 2 N, 3 D.
    pub fn code(self) -> u8 {
        match self {
            Prnd::P => 0,
            Prnd::R => 1,
            Prnd::N => 2,
            Prnd::D => 3,
        }
    }

    pub fn name(self) -> &'static str {
        Prnd::NAMES[usize::from(self.code())]
    }

    /// The H-shifter's gate as a position: the R gate is R, neutral is N, any forward gate D.
    pub fn from_lever(gear: Gear) -> Prnd {
        match gear {
            Gear::Reverse => Prnd::R,
            Gear::Neutral => Prnd::N,
            Gear::Forward(_) => Prnd::D,
        }
    }

    /// One step toward D (`up`) or toward P, at `speed` (m/s), if [`Prnd::allows`] it.
    fn step(self, up: bool, speed: f32) -> Prnd {
        let to = match (self, up) {
            (Prnd::P, true) => Prnd::R,
            (Prnd::R, true) => Prnd::N,
            (Prnd::N, true) | (Prnd::D, true) => Prnd::D,
            (Prnd::D, false) => Prnd::N,
            (Prnd::N, false) => Prnd::R,
            (Prnd::R, false) | (Prnd::P, false) => Prnd::P,
        };
        if self.allows(to, speed) { to } else { self }
    }

    /// The selector may go from `self` to `to` at `speed`: into R as [`reverse_allowed`], into P
    /// only under [`WRONG_WAY_SPEED`] either way; out of them, and between N and D, at any speed.
    fn allows(self, to: Prnd, speed: f32) -> bool {
        match to {
            _ if self == to => true,
            Prnd::N | Prnd::D => true,
            Prnd::R => reverse_allowed(speed),
            Prnd::P => speed.abs() < WRONG_WAY_SPEED,
        }
    }
}

/// The PRND selector: the paddles (and a sequential shifter) step P ↔ R ↔ N ↔ D, up toward D,
/// one step per press; each move of the H-shifter sets the position of its gate
/// ([`Prnd::from_lever`]), and the paddles go on from there. Into R as [`reverse_allowed`] (not
/// rolling forward; rolling backward at any speed), into P only near a stop: a lever moved into
/// the R gate while rolling forward waits there until the car is slow enough.
#[derive(Default)]
pub struct PrndSelector {
    pos: Prnd,
    up_held: bool,
    down_held: bool,
    /// The H-shifter position last tick, to follow its changes.
    last_h: Option<Gear>,
    /// The lever's position, moved to but not yet taken (too fast for it).
    pending: Option<Prnd>,
}

impl PrndSelector {
    /// Start from `pos` instead of N (a car entered while rolling starts in D).
    pub fn adopt(&mut self, pos: Prnd) {
        self.pos = pos;
    }

    /// This tick's position. `up`/`down`: the paddles held; `h`: the H-shifter's position, or
    /// `None` when it's ignored; `speed` in m/s.
    pub fn update(&mut self, up: bool, down: bool, h: Option<Gear>, speed: f32) -> Prnd {
        if let Some(h) = h
            && self.last_h != Some(h)
        {
            self.pending = Some(Prnd::from_lever(h));
        }
        self.last_h = h;
        if let Some(to) = self.pending
            && self.pos.allows(to, speed)
        {
            self.pos = to;
            self.pending = None;
        }
        let up_press = up && !self.up_held;
        let down_press = down && !self.down_held;
        if up_press || down_press {
            // A paddle overrides a lever move still waiting.
            self.pending = None;
        }
        if up_press {
            self.pos = self.pos.step(true, speed);
        }
        if down_press {
            self.pos = self.pos.step(false, speed);
        }
        (self.up_held, self.down_held) = (up, down);
        self.pos
    }

    /// Note which paddles are held without stepping (a menu is open), so a paddle still held
    /// when the menu closes doesn't step.
    pub fn hold(&mut self, up: bool, down: bool) -> Prnd {
        (self.up_held, self.down_held) = (up, down);
        self.pos
    }
}

/// What the pedals send in a PRND position ([`prnd_pedals`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrndPedals {
    /// The game's accelerate and decelerate inputs.
    pub accel: f32,
    pub decel: f32,
    /// Hold the game's handbrake: in P.
    pub hold: bool,
}

/// Creep (D and R with neither pedal pressed) fades out at this speed (m/s) in the direction
/// of travel.
const CREEP_SPEED: f32 = 1.5;
/// The brake over this stops the creep.
const CREEP_BRAKE: f32 = 0.05;

/// The pedals in PRND position `pos`. D and R route like the manual gearbox
/// ([`route_pedals`]): the throttle drives (decelerate in R), the brake brakes against the
/// direction of travel and sends nothing once stopped, so it never drives the car backward.
/// With the brake released, D and R creep like a torque converter: `creep` of the throttle at
/// a standstill, fading to none at [`CREEP_SPEED`] in the gear's direction (all of it rolling
/// the other way); the throttle takes over when it's more. N gives the throttle nothing; P
/// gives neither pedal anything and holds the game's handbrake.
pub fn prnd_pedals(pos: Prnd, throttle: f32, brake: f32, speed: f32, creep: f32) -> PrndPedals {
    let creep_at = |along: f32| {
        // NaN (brake not seen yet) counts as released.
        if brake > CREEP_BRAKE {
            0.0
        } else {
            creep * (1.0 - along / CREEP_SPEED).clamp(0.0, 1.0)
        }
    };
    let (accel, decel) = match pos {
        Prnd::P => (0.0, 0.0),
        Prnd::R => route_pedals(throttle.max(creep_at(-speed)), brake, true, speed),
        Prnd::N => route_pedals(0.0, brake, false, speed),
        Prnd::D => route_pedals(throttle.max(creep_at(speed)), brake, false, speed),
    };
    PrndPedals {
        accel,
        decel,
        hold: pos == Prnd::P,
    }
}

/// A forward gear's speed and engine-speed band from the car's TweakDB gear table, 1st first
/// in each slice: `minSpeed`/`maxSpeed` (m/s) and `minEngineRPM`/`maxEngineRPM`.
#[derive(Clone, Copy, Default)]
pub struct GearBands<'a> {
    pub min_speeds: &'a [f32],
    pub max_speeds: &'a [f32],
    pub min_rpms: &'a [f32],
    pub max_rpms: &'a [f32],
}

/// The engine speed (RPM) forward gear `gear` turns at `speed` (m/s), from the car's own gear
/// table: a straight line from the gear's low end (`minSpeed`, `minEngineRPM`) to its top
/// (`maxSpeed`, `maxEngineRPM`, else the engine's maximum), carried on past both ends. Each
/// gear so has its own slope and offset: on the Type-66 Avenger 2nd coasts at 37% of the
/// engine's range at its minimum speed, and 3rd would read 0% well above a standstill (G29,
/// 2026-12-11). A gear whose band starts at a standstill (1st), or whose low end isn't known,
/// runs from 0 RPM at a standstill to its top instead: the Avenger's 1st follows that line
/// within a point, where its `minEngineRPM` at 0 m/s read 25 to 42 points high below
/// 30 km/h and the blip pushed the car. That through-zero line read 14 points low for its
/// 2nd at 45 km/h. Within `idle..max`. `None` for reverse, neutral, or a gear whose top
/// speed isn't known.
pub fn matched_rpm(
    gear: i32,
    speed: f32,
    bands: &GearBands,
    (idle, max): (f32, f32),
) -> Option<f32> {
    let (low, low_rpm, top, top_rpm) = band_line(gear, bands, (idle, max))?;
    let rpm = low_rpm + (speed.abs() - low) / (top - low) * (top_rpm - low_rpm);
    Some(rpm.clamp(idle, max))
}

/// The line [`matched_rpm`] describes, as `(low speed, its RPM, top speed, its RPM)`; `None`
/// when the gear's top speed isn't known.
fn band_line(
    gear: i32,
    bands: &GearBands,
    (idle, max): (f32, f32),
) -> Option<(f32, f32, f32, f32)> {
    let top = top_speed(gear, bands.max_speeds)?;
    let i = usize::try_from(gear - 1).ok()?;
    let known = |values: &[f32]| values.get(i).copied().filter(|v| v.is_finite());
    let top_rpm = known(bands.max_rpms).filter(|r| *r > idle).unwrap_or(max);
    let (low, low_rpm) = known(bands.min_speeds)
        .zip(known(bands.min_rpms))
        .filter(|(low, low_rpm)| *low > 0.0 && *low < top && (0.0..top_rpm).contains(low_rpm))
        .unwrap_or((0.0, 0.0));
    Some((low, low_rpm, top, top_rpm))
}

/// Forward gear `gear`'s top speed (TweakDB `maxSpeed`, m/s) from `max_speeds` (1st first);
/// `None` for reverse, neutral, or a gear whose top speed isn't known.
pub fn top_speed(gear: i32, max_speeds: &[f32]) -> Option<f32> {
    max_speeds
        .get(usize::try_from(gear - 1).ok()?)
        .copied()
        .filter(|v| v.is_finite() && *v > 1.0)
}

/// A gear isn't taken above this many times its top speed ([`over_revs`]); a downshift not
/// above `OVER_REV_DOWN` times it, so it doesn't land on the limiter.
const OVER_REV: f32 = 1.25;
const OVER_REV_DOWN: f32 = 0.97;
/// Without the over-rev guard (`gearbox.over_rev_guard` off) a gear still isn't taken where it
/// would turn the engine past its maximum: over this many times [`limiter_speed`] (the gear
/// table's line is a few points off the game's engine speed). A gear with no known limiter
/// speed is refused above `OVER_REV_CEILING` times its top speed instead, and none is taken
/// above that: 1st at about twice its top speed threw the car into the air (G29 test,
/// 2026-12-10). That ceiling alone let the Avenger's 1st (limiter at about 61 km/h) in at
/// 75 km/h (2026-12-16).
const LIMITER_MARGIN: f32 = 1.05;
const OVER_REV_CEILING: f32 = 1.5;

/// What [`over_revs`] judges a gear by: the car's forward gears' speeds, 1st first (m/s).
#[derive(Clone, Copy)]
pub struct OverRev<'a> {
    /// TweakDB `maxSpeed`.
    pub max_speeds: &'a [f32],
    /// Where each gear turns the engine at its maximum ([`limiter_speed`]; NaN or missing:
    /// unknown).
    pub limiter_speeds: &'a [f32],
    /// The car's forward gears.
    pub forward: i32,
    /// Setting `gearbox.over_rev_guard`.
    pub guard: bool,
}

/// The speed (m/s) at which forward gear `gear` turns the engine at `max` RPM, on the same line
/// as [`matched_rpm`] carried on past the gear's band. A gear's `maxSpeed` is where the game's
/// automatic shifts up, not its limit: the Avenger's 1st has 14 m/s at 6600 RPM and reaches
/// its 8100 RPM at 17 m/s. `None` when the gear's top speed or engine speed isn't known.
pub fn limiter_speed(gear: i32, bands: &GearBands, (idle, max): (f32, f32)) -> Option<f32> {
    let i = usize::try_from(gear - 1).ok()?;
    bands.max_rpms.get(i).filter(|r| **r > idle)?;
    let (low, low_rpm, top, top_rpm) = band_line(gear, bands, (idle, max))?;
    let speed = low + (max - low_rpm) / (top_rpm - low_rpm) * (top - low);
    (speed.is_finite() && speed >= top).then_some(speed)
}

/// Forward gear `gear` would turn the engine past its top speed at `speed` (m/s). With the
/// guard (setting `gearbox.over_rev_guard`): more than [`OVER_REV`] times the gear's top
/// speed (TweakDB `maxSpeed`), as 1st at motorway speed would, or [`OVER_REV_DOWN`] times for
/// a `downshift` (from a higher gear). Without it: past the engine's maximum, either way
/// ([`LIMITER_MARGIN`], [`OVER_REV_CEILING`]). Never for the top gear (the car may outrun it
/// downhill), reverse, neutral, or a gear whose top speed isn't known.
pub fn over_revs(gear: i32, speed: f32, car: &OverRev, downshift: bool) -> bool {
    if gear < 1 || gear >= car.forward {
        return false;
    }
    let Some(top) = top_speed(gear, car.max_speeds) else {
        return false;
    };
    let limit = match (car.guard, downshift) {
        (true, true) => OVER_REV_DOWN * top,
        (true, false) => OVER_REV * top,
        (false, _) => top_speed(gear, car.limiter_speeds)
            .map_or(f32::INFINITY, |limiter| limiter * LIMITER_MARGIN)
            .min(OVER_REV_CEILING * top),
    };
    speed.abs() > limit
}

/// A paddle downshift from `current` waits: the gear below would over-rev at this speed
/// ([`over_revs`]).
pub fn downshift_waits(current: Gear, speed: f32, car: &OverRev) -> bool {
    matches!(current, Gear::Forward(n) if over_revs(i32::from(n) - 1, speed, car, true))
}

/// The forward gear `shifter` selects isn't in yet (`written`: the engaged gear last tick) and
/// would over-rev, so it stays out; one already in is kept. A gear below `last_forward` (the
/// last forward gear engaged) is a downshift.
pub fn refuses_over_rev(
    shifter: Option<Gear>,
    written: Option<i32>,
    last_forward: i32,
    speed: f32,
    car: &OverRev,
) -> bool {
    match shifter {
        Some(Gear::Forward(n)) => {
            let gear = i32::from(n).min(car.forward);
            written != Some(gear) && over_revs(gear, speed, car, gear < last_forward)
        }
        _ => false,
    }
}

/// The H-shifter's reverse isn't in yet (`written`: the engaged gear last tick) and the car rolls
/// forward ([`reverse_allowed`]), so it stays out ([`Refused::RollingForward`]): it would turn
/// the engine backward. It went in at 21 km/h and drove the car backward (G29, 2026-12-18). One
/// already in is kept.
pub fn refuses_reverse(shifter: Option<Gear>, written: Option<i32>, speed: f32) -> bool {
    shifter == Some(Gear::Reverse) && written != Some(0) && !reverse_allowed(speed)
}

/// An H-shifter gear refused for over-revving ([`refuses_over_rev`]) or reverse refused while
/// rolling forward ([`refuses_reverse`]) stays out once the car has slowed enough for it, until the clutch pedal is pressed again (or is still down), or
/// the lever moves: it doesn't drop in by itself seconds later. The rim grinds ([`GRIND`])
/// when the clutch comes up on a gear that isn't going in.
#[derive(Default)]
pub struct OverRevHold {
    /// The refused gear.
    gear: Option<Gear>,
    refused: bool,
    clutch_in: bool,
    grind_until: Option<Instant>,
}

impl OverRevHold {
    /// `over`: the gear would over-rev now; `gear`: the selected gear; `lever`: the H-shifter
    /// selected it (a paddle gear has no clutch to wait for). Returns whether it stays out.
    pub fn update(
        &mut self,
        over: bool,
        gear: Option<Gear>,
        lever: bool,
        clutch_in: bool,
        now: Instant,
    ) -> bool {
        let let_out = self.clutch_in && !clutch_in;
        self.clutch_in = clutch_in;
        if over && lever {
            self.gear = gear;
        } else if over || clutch_in || !lever || self.gear != gear {
            self.gear = None;
        }
        let was = self.refused;
        self.refused = over || self.gear.is_some();
        if self.refused && lever && !clutch_in && (let_out || !was) {
            self.grind_until = Some(now + GRIND);
        }
        self.refused
    }

    /// The refused-gear buzz plays.
    pub fn grinding(&self, now: Instant) -> bool {
        self.refused && self.grind_until.is_some_and(|t| now < t)
    }
}

/// The engine speed (RPM) after `dt` seconds of the clutch pulling an engine that turns slower
/// than the gear needs (`matched`) up to it, engaged `share` (0..1), setting
/// `gearbox.clutch_pull`. The game drags the driven wheels down to a slow engine instead and
/// gives the engine almost none of that: the Avenger lost 33 km/h in 1.5 s in 3rd with the
/// engine sitting at idle (G29, 2026-12-16). `None` when the engine is within `margin` (a share
/// of its range) of the gear's speed, over it (wheelspin and a launch are the game's), or
/// unknown.
///
/// `margin`: [`REV_MATCH_MARGIN`] with the clutch closed, the rest is the light tug. 0 while it
/// slips: the game brakes the wheels by what is missing but gives the engine only the engaged
/// share of that, so a gap left open stays open, and half a clutch braked the Avenger about
/// 0.15 g harder than a closed one (G29, 2026-12-16).
pub fn clutch_pull(
    rpm: f32,
    matched: f32,
    margin: f32,
    share: f32,
    (idle, max): (f32, f32),
    dt: f32,
) -> Option<f32> {
    let error = rev_error(rpm, matched, (idle, max));
    if error.is_nan() || error >= -margin || share.is_nan() || share <= 0.0 {
        return None;
    }
    let rise = CLUTCH_PULL * share.min(1.0) * (max - idle) * dt.clamp(0.0, 0.1);
    Some((rpm + rise).min(matched))
}

/// How fast a closed clutch pulls the engine up, in engine ranges per second. At full throttle
/// from idle the engine itself gains 2 to 3 a second ([`coasted`]), and a clutch holds about
/// twice the engine's torque.
const CLUTCH_PULL: f32 = 5.0;

/// Share of the engine's range within which the engine counts as at a gear's matched speed
/// ([`rev_error`]).
pub const REV_MATCH_MARGIN: f32 = 0.05;

/// How far the engine (`rpm`) is from the speed a gear needs ([`matched_rpm`]), as a share of
/// the engine's range: positive when it turns faster. More than [`REV_MATCH_MARGIN`] over,
/// engaging would spin the driven wheels up to the engine instead of pulling the engine down,
/// so the throttle is cut meanwhile (`game/transmission.rs`). NaN when the engine speed is
/// unknown, which compares as neither over nor under.
pub fn rev_error(rpm: f32, matched: f32, (idle, max): (f32, f32)) -> f32 {
    (rpm - matched) / (max - idle)
}

/// Rev matching only above this speed (m/s): a launch from a stop is the driver's.
pub const REV_MATCH_SPEED: f32 = 3.0;

/// A gear's revs fit ([`revs_fit`]) with the engine within this share of the speed it needs.
const REVS_FIT_SHARE: f32 = 0.05;

/// The engine (`rpm`, NaN if unknown) turns within [`REVS_FIT_SHARE`] of the speed forward
/// gear `lever` needs at `speed` ([`matched_rpm`]), so it can go in without the clutch
/// ([`ClutchToShift`]). Never for neutral, reverse, a gear whose speeds aren't known, under
/// [`REV_MATCH_SPEED`], or where the gear would pull the engine under idle or push it past the
/// limiter (the matched speed is clamped to the engine's range, so it reads as idle or max
/// there).
pub fn revs_fit(lever: Gear, rpm: f32, speed: f32, bands: &GearBands, range: (f32, f32)) -> bool {
    let Gear::Forward(n) = lever else {
        return false;
    };
    if speed.abs() < REV_MATCH_SPEED || !rpm.is_finite() {
        return false;
    }
    matched_rpm(i32::from(n), speed, bands, range)
        .is_some_and(|m| m > range.0 && m < range.1 && (rpm - m).abs() <= REVS_FIT_SHARE * m)
}

/// The throttle lift between H-shifter gears (setting `gearbox.rev_match`): from the moment
/// the lever leaves a forward gear without the clutch pedal until the next gear is selected,
/// the throttle is cut, so the engine doesn't rev up in neutral and spin the driven wheels as
/// the next gear goes in. At most [`SHIFT_LIFT`]: past that the driver is sitting in neutral
/// and gets the throttle back. Only above [`REV_MATCH_SPEED`].
/// The throttle lift between gears (setting `gearbox.rev_match`): from the moment the shifter
/// leaves a forward gear with the throttle held and without the clutch pedal, until the next
/// gear is selected, the throttle is cut, so the engine doesn't rev up in neutral and spin the
/// driven wheels as the next gear goes in. At most [`SHIFT_LIFT`]: past that the driver is
/// sitting in neutral and gets the throttle back. Releasing the throttle ends it too, and so
/// does pressing it further than it was when the shifter left the gear: a flat upshift holds
/// the pedal steady, a blip before a downshift is a fresh press or a push. Only above
/// [`REV_MATCH_SPEED`].
#[derive(Default)]
pub struct ShiftLift {
    /// The gear selected last tick (`None` in neutral, or before the first tick).
    last: Option<i32>,
    /// When the shifter left the gear, and the throttle then.
    left_at: Option<(Instant, f32)>,
}

/// The longest throttle lift between gears.
pub const SHIFT_LIFT: Duration = Duration::from_millis(500);
/// Throttle pedal over this counts as held for the lift, and a rise by `LIFT_BLIP` over the
/// pedal's position when the shifter left the gear is a blip.
const LIFT_THROTTLE: f32 = 0.1;
const LIFT_BLIP: f32 = 0.15;

impl ShiftLift {
    /// `selected`: the gear the shifter selects this tick (0 reverse, 1.., `None` neutral);
    /// `throttle`: the pedal 0..1 (NaN, not seen yet, is released). Returns whether the
    /// throttle is cut.
    pub fn update(
        &mut self,
        selected: Option<i32>,
        clutch_in: bool,
        throttle: f32,
        speed: f32,
        now: Instant,
    ) -> bool {
        let left_forward = selected.is_none() && self.last.is_some_and(|g| g >= 1);
        self.last = selected;
        // NaN compares false: released.
        let held = throttle > LIFT_THROTTLE;
        let blip = self
            .left_at
            .is_some_and(|(_, at_leaving)| throttle > at_leaving + LIFT_BLIP);
        if selected.is_some() || clutch_in || !held || blip || speed.abs() < REV_MATCH_SPEED {
            self.left_at = None;
        } else if left_forward {
            self.left_at = Some((now, throttle));
        }
        self.left_at
            .is_some_and(|(t, _)| now.saturating_duration_since(t) < SHIFT_LIFT)
    }
}

/// The clutch pedal as pressed or not: in at the bite point (setting `gearbox.clutch_bite`),
/// out [`CLUTCH_SLACK`] below it, so a foot resting at the bite point doesn't flip the gear in
/// and out.
#[derive(Default)]
pub struct ClutchPedal {
    down: bool,
}

/// How far under the bite point the clutch pedal counts as released; half the bite point if
/// that is less, so a very low bite point can still be released.
const CLUTCH_SLACK: f32 = 0.08;

impl ClutchPedal {
    /// `pedal`: the clutch pedal 0..1 (NaN if not seen yet, which is released).
    pub fn update(&mut self, pedal: f32, bite: f32) -> bool {
        if pedal >= bite {
            self.down = true;
        } else if pedal.is_nan() || pedal < bite - CLUTCH_SLACK.min(bite / 2.0) {
            self.down = false;
        }
        self.down
    }
}

/// A gear going in, for the car's own gear-change sound (setting `gearbox.shift_sound`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShiftCue {
    /// The sound of a change up, else down: the game has one of each per car.
    pub up: bool,
    /// The gear that went in (0 reverse, 1..).
    pub gear: i32,
    /// Out of another gear, not the first one from neutral: the game's exhaust effect goes with
    /// these only.
    pub from_gear: bool,
}

/// Finds the gears going in, from the gear shown to the driver: once per gear, as the lever or
/// the paddle puts it in, whatever the clutch does. Neutral has no sound of its own, so a
/// change through the H-shifter's neutral sounds once.
#[derive(Default)]
pub struct ShiftCues {
    /// The gear shown last tick (−1 neutral), `None` before the first.
    shown: Option<i32>,
    /// The last real gear, kept through neutral.
    last: Option<i32>,
}

impl ShiftCues {
    /// `shown`: the gear in (−1 neutral, 0 reverse, 1..), `None` while the gearbox is off or in
    /// another car, which starts over: the gear already in then makes no sound.
    pub fn update(&mut self, shown: Option<i32>) -> Option<ShiftCue> {
        let Some(gear) = shown else {
            *self = Self::default();
            return None;
        };
        let before = self.shown.replace(gear);
        if gear < 0 || before == Some(gear) {
            return None;
        }
        let from = self.last.replace(gear);
        before?;
        // Into reverse is the game's sound down; the same gear again, or out of reverse, up.
        let up = gear > 0 && from.is_none_or(|from| gear >= from);
        Some(ShiftCue {
            up,
            gear,
            from_gear: from.is_some(),
        })
    }
}

/// The H-shifter's position once it has held: a gear counts after [`LEVER_SETTLE`] (a gate
/// brushed on the way isn't a gear), neutral at once, so a quick shift always passes through
/// neutral.
#[derive(Default)]
pub struct Lever {
    raw: Option<(Gear, Instant)>,
    held: Option<Gear>,
}

const LEVER_SETTLE: Duration = Duration::from_millis(40);

impl Lever {
    pub fn update(&mut self, raw: Gear, now: Instant) -> Gear {
        if self.raw.is_none_or(|(g, _)| g != raw) {
            self.raw = Some((raw, now));
        }
        let settled = self
            .raw
            .is_some_and(|(_, since)| now.saturating_duration_since(since) >= LEVER_SETTLE);
        if settled || raw == Gear::Neutral || self.held.is_none() {
            self.held = Some(raw);
        }
        self.held.unwrap_or(raw)
    }
}

/// The H-shifter after the player's car changes or the manual gearbox comes on: where the
/// lever rests then is ignored until it moves, so the gear starts in neutral (or in the
/// game's gear, switched on while driving) whichever gate the lever was left in. Nothing
/// carries over from the last car.
#[derive(Default)]
pub struct LeverStart {
    /// Where the lever rested at the start (`None` before the first reading).
    rest: Option<Gear>,
    moved: bool,
}

impl LeverStart {
    /// Start again: the next reading is the resting position.
    pub fn reset(&mut self) {
        *self = LeverStart::default();
    }

    /// `lever`: the H-shifter's settled position. `None` until it moves from where it rested.
    pub fn update(&mut self, lever: Gear) -> Option<Gear> {
        if !self.moved {
            let rest = *self.rest.get_or_insert(lever);
            self.moved = lever != rest;
        }
        self.moved.then_some(lever)
    }
}

/// Clutch to shift (setting `gearbox.clutch_to_shift`): a gear the H-shifter moves into
/// without the clutch pedal stays out until the clutch is pressed. A press up to
/// [`CLUTCH_BEFORE`] before the lever arrives counts (a quick dip); a press after it lets the
/// gear in, and within [`CLUTCH_AFTER`] without the refused-gear buzz (foot and hand
/// together). Neutral or a paddle ends it too. A gear whose revs fit as the lever arrives
/// ([`revs_fit`]) goes in without the clutch, as a careful clutchless shift does.
#[derive(Default)]
pub struct ClutchToShift {
    lever: Option<Gear>,
    blocked: bool,
    /// When the clutch pedal was last pressed.
    clutch_at: Option<Instant>,
    /// When the refused-gear buzz starts if the gear is still blocked, and until when it plays.
    grind_at: Option<Instant>,
    grind_until: Option<Instant>,
}

const CLUTCH_BEFORE: Duration = Duration::from_millis(400);
const CLUTCH_AFTER: Duration = Duration::from_millis(200);
const GRIND: Duration = Duration::from_millis(350);

impl ClutchToShift {
    /// Another car: the lever's position there isn't a move here.
    pub fn reset(&mut self) {
        self.lever = None;
        self.blocked = false;
        self.grind_at = None;
    }

    /// `lever`: the H-shifter's position; `revs_fit`: the engine turns at the speed the
    /// lever's gear needs ([`revs_fit`]); `on`: the setting applies (and the H-shifter
    /// shifts); `paddle`: a shifting paddle is held; `manual`: the manual gearbox is on.
    /// Returns whether the lever's gear is blocked.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        lever: Gear,
        clutch_in: bool,
        revs_fit: bool,
        on: bool,
        paddle: bool,
        manual: bool,
        now: Instant,
    ) -> bool {
        if clutch_in {
            self.clutch_at = Some(now);
        }
        let moved = self.lever.is_some_and(|l| l != lever);
        self.lever = Some(lever);
        if !on || clutch_in || lever == Gear::Neutral || paddle {
            self.blocked = false;
            self.grind_at = None;
        } else if moved
            && manual
            && !revs_fit
            && self
                .clutch_at
                .is_none_or(|t| now.saturating_duration_since(t) > CLUTCH_BEFORE)
        {
            self.blocked = true;
            self.grind_at = Some(now + CLUTCH_AFTER);
        }
        if self.blocked && self.grind_at.is_some_and(|at| now >= at) {
            self.grind_at = None;
            self.grind_until = Some(now + GRIND);
        }
        self.blocked
    }

    /// The refused-gear buzz plays.
    pub fn grinding(&self, now: Instant) -> bool {
        self.grind_until.is_some_and(|t| now < t)
    }
}

/// The last forward gear that stayed engaged for [`HIGH_GEAR_SETTLE`] (0 until one has): the
/// "last gear" for [`HighGears`], so a gear brushed or refused on the way through the gate
/// doesn't count.
#[derive(Default)]
pub struct SettledGear {
    gear: Since<i32>,
    settled: i32,
}

impl SettledGear {
    /// `engaged`: the last forward gear engaged (0 none yet).
    pub fn update(&mut self, engaged: i32, now: Instant) -> i32 {
        if !self.gear.update(engaged, now)
            && self
                .gear
                .elapsed(now)
                .is_some_and(|t| t >= HIGH_GEAR_SETTLE)
        {
            self.settled = engaged;
        }
        self.settled
    }
}

/// H-shifter positions on a car with more than six forward gears
/// (docs/tasks/09-manual-gearbox.md#more-than-six-gears). The shifter only has 1–6, so when the
/// lever moves into position `p` it selects gear `p + 6` instead if the car has that gear, the
/// last gear was next to it (one below or one above: 6 → 7 → 8, never 5 → 7), it fits the
/// speed and gear `p` doesn't: 6 → "1" at motorway speed is 7th. Decided once per move, so
/// the gear holds while the lever stays, whatever the speed does.
#[derive(Default)]
pub struct HighGears {
    last_h: Option<Gear>,
    gear: Option<Gear>,
}

/// How long a gear must stay engaged to count as the last gear for [`HighGears`]: a gear
/// brushed on the way through the gate doesn't.
pub const HIGH_GEAR_SETTLE: Duration = Duration::from_millis(400);

/// The speed band a gear fits, per forward gear, 1st first (TweakDB `minSpeed` and
/// `maxSpeed`, m/s; NaN or missing is no limit). A gear fits from `stall_share` of its minimum
/// (setting `gearbox.stall_share`, all of it with strict clutch) up to its maximum.
pub struct GearSpeeds<'a> {
    pub min: &'a [f32],
    pub max: &'a [f32],
    pub stall_share: f32,
}

impl GearSpeeds<'_> {
    fn fits(&self, gear: i32, speed: f32) -> bool {
        let at = |v: &[f32]| {
            usize::try_from(gear - 1)
                .ok()
                .and_then(|i| v.get(i).copied())
                .filter(|x| x.is_finite())
        };
        let v = speed.abs();
        at(self.min).is_none_or(|m| v >= m * self.stall_share)
            && at(self.max).is_none_or(|m| v <= m)
    }
}

impl HighGears {
    /// The gear for H-shifter position `h` this tick; `forward`: the car's forward gears;
    /// `last`: the last forward gear that stayed engaged ([`SettledGear`]).
    pub fn update(
        &mut self,
        h: Gear,
        forward: i32,
        last: i32,
        speed: f32,
        speeds: &GearSpeeds,
    ) -> Gear {
        if self.last_h != Some(h) || self.gear.is_none() {
            self.last_h = Some(h);
            self.gear = Some(match h {
                Gear::Forward(p) => {
                    let high = i32::from(p) + 6;
                    if high <= forward
                        && (last - high).abs() == 1
                        && speeds.fits(high, speed)
                        && !speeds.fits(i32::from(p), speed)
                    {
                        Gear::Forward(p + 6)
                    } else {
                        h
                    }
                }
                other => other,
            });
        }
        self.gear.unwrap_or(h)
    }
}

/// The engine's speed with a gear selected and the clutch pedal in, while rolling: the game
/// keeps it tied to the wheels through the target gear, so the plugin writes this instead
/// (setting `gearbox.free_rev`). Not in neutral, where the game revs the engine itself. It follows the throttle between idle
/// and the limiter, rising faster than it falls.
#[derive(Default)]
pub struct FreeRev {
    rpm: Option<f32>,
}

const FREE_REV_UP_TAU: f32 = 0.25;
const FREE_REV_DOWN_TAU: f32 = 0.6;

impl FreeRev {
    /// `active`: the drive is disconnected this tick; `current`: the engine speed now (the
    /// start value; NaN = unknown, then nothing). Returns the engine speed to write.
    pub fn update(
        &mut self,
        active: bool,
        current: f32,
        throttle: f32,
        (idle, max): (f32, f32),
        dt: f32,
    ) -> Option<f32> {
        let span = max - idle;
        if !active || span.is_nan() || span <= 0.0 {
            self.rpm = None;
            return None;
        }
        let from = match self.rpm {
            Some(r) => r,
            None if current.is_finite() => current,
            None => return None,
        };
        let throttle = if throttle.is_finite() {
            throttle.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let goal = idle + throttle * (max - idle);
        let tau = if goal > from {
            FREE_REV_UP_TAU
        } else {
            FREE_REV_DOWN_TAU
        };
        let k = 1.0 - (-dt.clamp(0.0, 0.1) / tau).exp();
        let rpm = (from + (goal - from) * k).clamp(idle, max);
        self.rpm = Some(rpm);
        self.rpm
    }
}

/// Clutch slip (setting `gearbox.clutch_slip`, experimental): how far the clutch is engaged,
/// 0 (open) to 1 (closed), from the pedal's travel (0 up, 1 down). The slip range is
/// `CLUTCH_SLIP_RANGE` of the travel either side of the bite point `bite`. NaN reads as up.
pub fn clutch_share(pedal: f32, bite: f32) -> f32 {
    if pedal.is_nan() || bite.is_nan() {
        return 1.0;
    }
    // Near an end of the travel the range is smaller, so the pedal still opens and closes the
    // clutch all the way.
    let range = CLUTCH_SLIP_RANGE.min(0.9 * bite.min(1.0 - bite)).max(0.01);
    ((bite + range - pedal) / (2.0 * range)).clamp(0.0, 1.0)
}

const CLUTCH_SLIP_RANGE: f32 = 0.2;

fn next_up(gear: Gear, forward: i32, speed: f32) -> Gear {
    match gear {
        // Out of reverse at any speed: neutral is always safe, and R creeps faster than
        // `WRONG_WAY_SPEED` on its own, so a speed limit here left the car stuck in R.
        Gear::Reverse => Gear::Neutral,
        // Not into 1st while rolling backward (two taps out of R at speed): the over-rev
        // checks take the speed without its sign. NaN (unknown) doesn't block.
        Gear::Neutral if speed < -WRONG_WAY_SPEED => Gear::Neutral,
        Gear::Neutral => Gear::Forward(1),
        Gear::Forward(n) if i32::from(n) < forward => Gear::Forward(n + 1),
        g => g,
    }
}

fn next_down(gear: Gear, speed: f32, clutch_in: bool) -> Gear {
    match gear {
        Gear::Forward(n) if n > 1 => Gear::Forward(n - 1),
        // Out of 1st only near a stop or with the clutch pedal pressed: one tap too many on the
        // way down left the car coasting in neutral at 64 km/h (G29, 2026-12-16). NaN (unknown)
        // doesn't block.
        Gear::Forward(_) if !clutch_in && speed.abs() >= PADDLE_NEUTRAL_SPEED => gear,
        Gear::Forward(_) => Gear::Neutral,
        Gear::Neutral if reverse_allowed(speed) => Gear::Reverse,
        g => g,
    }
}

/// Whether the engine stalls: forward gear 2 or higher, the clutch closed (not `clutch_open`:
/// pressed or slipping), speed under that gear's stall speed in `speeds`
/// ([`Inputs::stall_speeds`]).
fn stalls(selected: Option<i32>, clutch_open: bool, speed: f32, speeds: &[f32]) -> bool {
    match selected {
        Some(g) if g >= 2 && !clutch_open => {
            gear_value(g, speeds).is_some_and(|stall| speed < stall)
        }
        _ => false,
    }
}

/// Whether the engine, at `rpm` with the clutch closed, turns clearly faster than `gear` does at
/// its stall speed: the driven wheels spin, so the road speed says nothing about a stall. On the
/// Avenger 3rd locked at 4,425 RPM with its wheels spinning at 17 km/h and died at once (G29,
/// 2026-12-17).
pub fn spins_past_stall(
    gear: i32,
    rpm: f32,
    stall_speeds: &[f32],
    bands: &GearBands,
    range: (f32, f32),
) -> bool {
    gear_value(gear, stall_speeds)
        .and_then(|stall| matched_rpm(gear, stall, bands, range))
        .is_some_and(|stall| rpm > stall + REV_MATCH_MARGIN * (range.1 - range.0))
}

/// Forward gear `gear`'s entry in `values` (1st first).
pub fn gear_value(gear: i32, values: &[f32]) -> Option<f32> {
    values.get(usize::try_from(gear - 1).ok()?).copied()
}

/// The speed (m/s) each of the `forward` gears stalls under, for [`Inputs::stall_speeds`]. NaN
/// never stalls.
///
/// With strict clutch, the gear's full minimum speed. Otherwise from the engine speed the gear
/// gives, on the game's own line ([`matched_rpm`]):
///
/// - Where that line meets idle the game holds the engine at idle and drives the car along: the
///   Avenger sat at 20 to 24 km/h in 3rd, uphill too (2026-12-13). Coasting, the gear stalls a
///   little before that, [`REV_MATCH_MARGIN`] over idle; with the `throttle` pressed the driver
///   wants the push, so it stalls at idle itself.
/// - A line that is over idle even at a standstill (the Avenger's 2nd reads 2244 RPM there) has
///   no such push. It isn't a gear ratio either, so coasting the gear stalls where its ratio, a
///   line through zero to the gear's top, gives idle. With the throttle it pulls away.
///
/// Never above `share` (setting `gearbox.stall_share`) of the gear's minimum speed: the game's
/// line for a high gear meets idle at motorway speed (7th at 97 km/h). That share alone when the
/// gear's engine speeds aren't known.
pub fn stall_speeds(
    forward: i32,
    bands: &GearBands,
    (idle, max): (f32, f32),
    share: f32,
    strict: bool,
    throttle: f32,
) -> Vec<f32> {
    let one = |gear: i32| -> Option<f32> {
        let min = gear_value(gear, bands.min_speeds)?;
        if strict {
            return Some(min);
        }
        let most = min * share;
        let known = gear_value(gear, bands.max_rpms).is_some_and(|r| r > idle) && idle > 0.0;
        let Some((low, low_rpm, top, top_rpm)) =
            band_line(gear, bands, (idle, max)).filter(|_| known)
        else {
            return Some(most);
        };
        let at = |rpm: f32| low + (rpm - low_rpm) / (top_rpm - low_rpm) * (top - low);
        let pushes = at(idle) > 0.0;
        // NaN (pedal not seen yet) counts as released.
        let stall = match (throttle > STOP_STALL_THROTTLE, pushes) {
            (true, true) => at(idle),
            (true, false) => return None,
            (false, true) => at(idle + REV_MATCH_MARGIN * (max - idle)),
            (false, false) => idle / top_rpm * top,
        };
        Some(if most.is_nan() { most } else { stall.min(most) })
    };
    (1..=forward).map(|g| one(g).unwrap_or(f32::NAN)).collect()
}

/// The hold starts below `HOLD_SPEED` and ends above `HOLD_RELEASE_SPEED` (m/s).
const HOLD_SPEED: f32 = 0.3;
const HOLD_RELEASE_SPEED: f32 = 1.0;

/// Whether the car is held this tick (module doc): the gear disengaged, the brake or
/// handbrake on, and either already held or under `HOLD_SPEED`; never over
/// `HOLD_RELEASE_SPEED`.
fn holds(was_holding: bool, engaged: i32, braking: bool, speed: f32) -> bool {
    engaged == -1
        && braking
        && speed.abs() < HOLD_RELEASE_SPEED
        && (was_holding || speed.abs() < HOLD_SPEED)
}

/// How long hill start assist holds the car after the brake is let go, as road cars do.
const HILL_TIME: Duration = Duration::from_secs(2);
/// The least slope it holds on (rad, about 3%).
const HILL_SLOPE: f32 = 0.03;
/// The share of its hold the clutch passes when the assist lets go (setting
/// `gearbox.clutch_slip`): enough for a steep road, so the car doesn't drop back first.
const HILL_BITE: f32 = 0.1;

/// The handbrake held this long while the car stands latches the parking brake ([`ParkBrake`]).
pub const PARK_HOLD: Duration = Duration::from_millis(1000);
/// The car stands, for the parking brake's latch: under this speed (m/s) either way.
pub const PARK_SPEED: f32 = 0.5;
/// The throttle past this, in gear with the clutch up, pulls away and lets the parking brake go.
const PULL_AWAY_THROTTLE: f32 = 0.15;

/// The driver pulls away: the engine runs, a gear (or D, R) is in, the clutch pedal is up and
/// the throttle is pressed. NaN (pedal not seen yet) doesn't.
pub fn pulls_away(throttle: f32, clutch_in: bool, in_gear: bool, engine_running: bool) -> bool {
    engine_running && in_gear && !clutch_in && throttle > PULL_AWAY_THROTTLE
}

/// A parking brake that latches, like a car's electric one (setting `handbrake.park`; owner of
/// the G29, 2026-12-19): the handbrake held for [`PARK_HOLD`] while the car stands
/// ([`PARK_SPEED`]) stays on after it is let go. The next press of the handbrake lets it go,
/// and so does pulling away ([`pulls_away`]). It can't latch while the car moves, where the
/// handbrake is on only while held.
#[derive(Debug, Default)]
pub struct ParkBrake {
    on: bool,
    held: bool,
    /// When the press that may latch it began, while the car has stood since.
    since: Option<Instant>,
}

impl ParkBrake {
    /// One tick. `held`: the handbrake input; `speed` (m/s); `pulls_away`: [`pulls_away`].
    /// Returns whether it is latched.
    pub fn update(&mut self, held: bool, speed: f32, pulls_away: bool, now: Instant) -> bool {
        let pressed = held && !self.held;
        self.held = held;
        if pressed {
            // A press lets a latched brake go, and that press doesn't latch it again.
            self.since = (!self.on).then_some(now);
            self.on = false;
        }
        // NaN (unknown) isn't standing.
        if !held || speed.is_nan() || speed.abs() >= PARK_SPEED {
            self.since = None;
        } else if self
            .since
            .is_some_and(|t| now.saturating_duration_since(t) >= PARK_HOLD)
        {
            self.on = true;
            self.since = None;
        }
        if pulls_away {
            self.on = false;
        }
        self.on
    }

    /// Latched.
    pub fn on(&self) -> bool {
        self.on
    }

    /// Let go: another car, or the driver got out.
    pub fn release(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod park_tests {
    use std::time::{Duration, Instant};

    use super::{PARK_HOLD, ParkBrake, pulls_away};

    #[test]
    fn held_at_a_stop_it_latches_and_a_press_or_pulling_away_lets_go() {
        let t0 = Instant::now();
        let ms = |n| t0 + Duration::from_millis(n);
        let mut p = ParkBrake::default();
        // A short press at a stop: just the handbrake.
        assert!(!p.update(true, 0.0, false, ms(0)));
        assert!(!p.update(false, 0.0, false, ms(300)));
        // Held for the hold time: latched, and it stays on once let go.
        assert!(!p.update(true, 0.0, false, ms(1000)));
        assert!(p.update(true, 0.0, false, ms(1000) + PARK_HOLD));
        assert!(p.update(false, 0.0, false, ms(2500)));
        // The next press lets it go, and holding that press doesn't latch it again.
        assert!(!p.update(true, 0.0, false, ms(3000)));
        assert!(!p.update(true, 0.0, false, ms(3000) + PARK_HOLD * 2));
        assert!(!p.update(false, 0.0, false, ms(6000)));
        // Moving, however long it's held: never.
        assert!(!p.update(true, 8.0, false, ms(7000)));
        assert!(!p.update(true, 8.0, false, ms(7000) + PARK_HOLD * 2));
        // Held from speed down to a stop doesn't latch either: only a press at a stop does.
        assert!(!p.update(true, 0.0, false, ms(7000) + PARK_HOLD * 4));
        p.update(false, 0.0, false, ms(12_000));
        // An unknown speed isn't a stop.
        assert!(!p.update(true, f32::NAN, false, ms(13_000)));
        assert!(!p.update(true, f32::NAN, false, ms(13_000) + PARK_HOLD));
        p.update(false, 0.0, false, ms(15_000));
        // Latched, pulling away lets it go.
        p.update(true, 0.0, false, ms(16_000));
        assert!(p.update(true, 0.0, false, ms(16_000) + PARK_HOLD));
        assert!(p.update(false, 0.0, false, ms(18_000)));
        assert!(!p.update(false, 0.0, true, ms(18_100)));
        assert!(!p.update(false, 0.0, false, ms(18_200)));
    }

    #[test]
    fn pulling_away_needs_the_engine_a_gear_the_clutch_up_and_throttle() {
        assert!(pulls_away(0.3, false, true, true));
        assert!(!pulls_away(0.1, false, true, true));
        assert!(!pulls_away(0.3, true, true, true));
        assert!(!pulls_away(0.3, false, false, true));
        assert!(!pulls_away(0.3, false, true, false));
        assert!(!pulls_away(f32::NAN, false, true, true));
    }
}

/// Under this speed (m/s) a car in 1st or R with the clutch up counts as held still ([`Blocked`]).
const BLOCKED_SPEED: f32 = 0.3;
/// Held still this long (1st or R, clutch up) the engine stalls ([`Blocked`]). The game pushes a
/// car let off in 1st past [`BLOCKED_SPEED`] sooner, so only a car that can't move (against a
/// wall) stays under it.
pub const BLOCKED_TIME: Duration = Duration::from_millis(1000);

/// 1st or R in with the clutch up while the car doesn't move, for [`Inputs::blocked`]: the
/// engine can't turn the wheels, so with strict clutch it stalls, whatever the throttle (owner,
/// 2026-12-19: against a wall, only the brake stalled it). 2nd and up stall by their stall
/// speed already.
#[derive(Clone, Copy, Debug, Default)]
pub struct Blocked {
    since: Option<Instant>,
}

impl Blocked {
    /// One tick: `gear` the H-shifter's (0 R, 1.. forward), `clutch_open` the clutch pressed or
    /// slipping. True once held still for [`BLOCKED_TIME`].
    pub fn update(
        &mut self,
        gear: Option<i32>,
        clutch_open: bool,
        speed: f32,
        now: Instant,
    ) -> bool {
        let still = matches!(gear, Some(0 | 1)) && !clutch_open && speed.abs() < BLOCKED_SPEED;
        if !still {
            self.since = None;
            return false;
        }
        let since = *self.since.get_or_insert(now);
        now.saturating_duration_since(since) >= BLOCKED_TIME
    }
}

/// Hill start assist (setting `gearbox.hill_start`): the standstill hold stays on for
/// [`HILL_TIME`] after the brake is let go, or until the clutch bites. Only uphill for the
/// selected gear, with the clutch pedal in. Not from the handbrake, which the driver lets go when
/// ready.
#[derive(Debug, Default)]
pub struct HillHold {
    until: Option<Instant>,
}

/// What [`HillHold`] goes by.
pub struct Hill {
    /// The car was held last tick.
    pub held: bool,
    pub gear: Option<Gear>,
    pub clutch_in: bool,
    /// The slipping clutch's share ([`clutch_share`]), `None` without it.
    pub share: Option<f32>,
    pub brake: f32,
    pub handbrake: bool,
    /// Nose up, rad.
    pub pitch: f32,
}

impl HillHold {
    /// Whether the hold stays on without the brake.
    pub fn update(&mut self, hill: &Hill, now: Instant) -> bool {
        let uphill = match hill.gear {
            Some(Gear::Forward(_)) => hill.pitch > HILL_SLOPE,
            Some(Gear::Reverse) => hill.pitch < -HILL_SLOPE,
            _ => false,
        };
        let open = hill.clutch_in && hill.share.is_none_or(|c| c < HILL_BITE);
        if !(hill.held && uphill && open) || hill.handbrake {
            self.until = None;
        } else if hill.brake > CLUTCH_STOP_BRAKE {
            self.until = Some(now + HILL_TIME);
        }
        self.until.is_some_and(|t| now < t)
    }
}

/// The automatic clutch (module doc), without strict clutch. Braking hard (over
/// `CLUTCH_HARD_BRAKE`) with the `throttle` released (under `LIFT_THROTTLE`) opens it at any
/// speed and sets `latched`: it then stays open until the brake is back under
/// `CLUTCH_STOP_BRAKE`. With the throttle held the gear stays in, as it does in a car: the
/// brake is not a clutch. Braking or the handbrake also opens it under
/// `CLUTCH_STOP_SPEED`, or under the selected gear's stall speed `stall` if that is more (so
/// braking to a stop in a high gear doesn't stall first).
fn clutch_assist(
    latched: &mut bool,
    brake: f32,
    throttle: f32,
    handbrake: bool,
    speed: f32,
    stall: Option<f32>,
) -> bool {
    // NaN (pedal not seen yet) counts as released.
    let lifted = throttle.is_nan() || throttle <= LIFT_THROTTLE;
    // Coasting under the gear's stall speed: letting the gear back in would only stall it. 7th
    // came back at 6 m/s (stalls under 20) when the brake was let go, and stalled (G29,
    // 2026-12-20). The throttle takes it back.
    let too_slow = lifted && stall.is_some_and(|s| s.is_finite() && speed.abs() < s);
    if brake > CLUTCH_HARD_BRAKE {
        *latched |= lifted;
    } else if (brake.is_nan() || brake <= CLUTCH_STOP_BRAKE) && !too_slow {
        *latched = false;
    }
    let under = stall
        .filter(|s| s.is_finite())
        .map_or(CLUTCH_STOP_SPEED, |s| s.max(CLUTCH_STOP_SPEED));
    let open = *latched || ((brake > CLUTCH_STOP_BRAKE || handbrake) && speed.abs() < under);
    if open && too_slow {
        *latched = true;
    }
    open
}

/// Where the engine will be `lead` seconds on if the throttle closes now: `error`
/// ([`rev_error`], negative under the gear's speed) plus what it is still gaining at `rate`
/// (share of its range per second). The engine keeps rising after the throttle closes: from
/// idle it was gaining 2 to 3 ranges a second and ran on 20 to 30 points (G29, 2026-12-11).
/// A falling engine is taken where it will be `FALL_LEAD` on, whatever the `lead`: after a
/// hard stop the Avenger's engine falls 6 to 8 points per 0.1 s, and a gear let in 6 to 9
/// under on it met an engine 10 to 13 under (slip −0.24 to −0.47).
fn coasted(error: f32, rate: f32, lead: f32) -> f32 {
    if !rate.is_finite() {
        error
    } else if rate < 0.0 {
        error + rate.max(-RATE_MAX) * FALL_LEAD
    } else {
        error + rate.min(RATE_MAX) * lead
    }
}

/// Seconds ahead a falling engine is judged ([`coasted`]).
const FALL_LEAD: f32 = 0.10;

/// The throttle (0..1) that brings the engine up toward a gear's speed as the gear comes
/// in. Full while the engine, with its run-on over `BLIP_LEAD`, would still end more than
/// `BLIP_UNDER` under the gear's speed; and, nearer than that but still more than
/// [`ENGAGE_UNDER`] under, a nudge until the engine is rising (`RISING`), sized from
/// `NUDGE_MIN` at `ENGAGE_UNDER` to full at `BLIP_UNDER`: at full throttle an engine 12 to
/// 15 under ran on 13 points and ended 6 to 9 over with the gear in, a small forward bump
/// after every brake release. A gear let in on an engine
/// sitting flat drags the driven wheels even a few points short (11 under: slip −0.35; 30 to
/// 48 under at idle: −0.55 to −1.64), where one let in 20 to 30 under on a rising engine is
/// smooth (−0.06 to +0.07; G29, 2026-12-11). None over the gear's speed or when the engine
/// speed is unknown. A blip that ran until the engine read the gear's speed put the gear in
/// 10 to 25 points over a moment later, which pushed the car forward with the pedals at 0; a
/// part-throttle blip rose too slowly to get there in time. The game follows the throttle
/// with the gear out but not an engine speed written while it is out (2026-12-10).
pub fn blip_throttle(error: f32, rate: f32) -> f32 {
    let far = coasted(error, rate, BLIP_LEAD) < -BLIP_UNDER;
    // Where a falling engine is heading; the reading itself when it is flat or rising.
    let near = coasted(error, rate.min(0.0), 0.0);
    let flat = near < -ENGAGE_UNDER && (rate.is_nan() || rate < RISING);
    if far {
        1.0
    } else if flat {
        let share = (-near - ENGAGE_UNDER) / (BLIP_UNDER - ENGAGE_UNDER);
        (NUDGE_MIN + share * (1.0 - NUDGE_MIN)).clamp(NUDGE_MIN, 1.0)
    } else {
        0.0
    }
}

/// The least throttle that gets a flat engine rising.
const NUDGE_MIN: f32 = 0.3;

/// The blip ends where the engine's run-on will leave it this share of its range under the
/// gear's speed.
const BLIP_UNDER: f32 = 0.20;
/// The engine counts as rising from this many ranges per second.
const RISING: f32 = 0.5;

/// Seconds of the engine's run-on counted when ending the blip, and when letting the gear in
/// (about half of it happens after the gear is in).
const BLIP_LEAD: f32 = 0.10;
const ENGAGE_LEAD: f32 = 0.05;
/// The fastest rise of the engine counted (ranges per second); a jump in the reading isn't.
const RATE_MAX: f32 = 5.0;
/// A gear coming in is aimed to meet the engine this share of its range under the gear's
/// speed: a little under gives a light tug of engine braking, as a clutch let out without a
/// blip does; over gives a push. The blip itself ends further under (`BLIP_UNDER`): ended at
/// 0.10, gears that needed 32% and 42% from idle finished 10 points over (the run-on is about
/// the same number of points whatever the gear needs). Nearer than this the gear goes
/// straight in.
pub const ENGAGE_UNDER: f32 = 0.10;

/// How long (ms) a gear coming in waits for the blip at most, by how far under the gear's
/// speed the engine was when it started (`shortfall`, a share of the engine's range):
/// `BLIP_WAIT_MS.0` up to `BLIP_NEAR` under, growing to `.1` at `BLIP_FAR`. After 120 ms a
/// gear 30 to 36 points short went in with a 3 to 4 m/s² tug, and a
/// gear 60 points short went in with a 6 m/s² tug and rear slip −0.35, close to locking; a
/// wait of 170 to 300 ms at the clutch was felt. The gear goes in sooner once the engine is
/// near enough ([`engine_off_the_gears_speed`]). There is always a blip when the engine is
/// more than [`ENGAGE_UNDER`] under: a gear let in 30 to 48 points short with the engine at
/// idle and no throttle locked the driven wheels (slip −0.55 to −1.64; G29, 2026-12-11),
/// where the same shortfall with the engine rising under a blip gave −0.06.
pub fn blip_wait_ms(shortfall: f32) -> u64 {
    if shortfall.is_nan() {
        return 0;
    }
    let far = ((shortfall - BLIP_NEAR) / (BLIP_FAR - BLIP_NEAR)).clamp(0.0, 1.0);
    let (near_ms, far_ms) = BLIP_WAIT_MS;
    // In near_ms..=far_ms, so the cast is exact.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ms = (near_ms + far * (far_ms - near_ms)).round() as u64;
    ms
}

const BLIP_NEAR: f32 = 0.20;
const BLIP_FAR: f32 = 0.60;
const BLIP_WAIT_MS: (f32, f32) = (120.0, 250.0);

/// A gear coming in waits for the engine (`game/transmission.rs`, `REV_PRESEAT`): `error`
/// ([`rev_error`]) is more than [`REV_MATCH_MARGIN`] over the gear's speed, or the engine with
/// its run-on over `ENGAGE_LEAD` at `rate` would still be more than [`ENGAGE_UNDER`] under
/// it, or it is unknown.
pub fn engine_off_the_gears_speed(error: f32, rate: f32) -> bool {
    error.is_nan() || error > REV_MATCH_MARGIN || coasted(error, rate, ENGAGE_LEAD) < -ENGAGE_UNDER
}

/// A gear coming in waits at most this long while its engine speed is written first
/// (`game/transmission.rs`): the game takes the gear at the last speed written while the gear
/// was out (idle after a free rev off the throttle), and follows writes only while it is out.
pub const REV_PRESEAT: Duration = Duration::from_millis(80);
/// With the throttle closed (not over `REV_FALL_THROTTLE`) a gear waits this long for an
/// engine that was over its speed as it started coming in to fall to it. After 80 ms a
/// Semimaru released from a 16 m/s² stop took 3rd with the engine 17 to 22 points over and was
/// pushed 0.6 to 1.3 m/s faster; the engine falls about 40 points a second (G29, 2026-12-11).
const REV_FALL: Duration = Duration::from_millis(500);
const REV_FALL_THROTTLE: f32 = 0.1;
/// The longest a gear coming in waits in all: an engine that falls past the gear's speed, or a
/// blip that overshoots it, starts a new wait for the other side, and this bounds them
/// together (the longest fall and the longest blip).
const SEAT_MAX: Duration = Duration::from_millis(750);

/// How long a gear coming in waits for its engine speed (`game/transmission.rs`). Under the
/// gear's speed: as long as the blip gets ([`blip_wait_ms`]; what it hasn't made up by the end
/// is engine braking). Over it: [`REV_PRESEAT`], or with the throttle closed `REV_FALL` when
/// the engine was already over as the gear started coming in (a hard stop it hasn't fallen
/// from yet); a blip that overshoots gets only [`REV_PRESEAT`]. Unknown engine speed:
/// [`REV_PRESEAT`]. Each gear starts afresh (a quick 4 → 3 → 2 doesn't hand 2nd what is left of
/// 3rd's), and the engine crossing the gear's speed starts the wait for the new side, all
/// within `SEAT_MAX` of the gear starting to come in.
#[derive(Default)]
pub struct SeatWait {
    /// The gear coming in, and since when.
    gear: Since<i32>,
    /// The engine under the gear's speed or not, and since when.
    side: Since<bool>,
    /// The engine was over the gear's speed as the gear started coming in.
    started_over: bool,
    /// The blip's wait, from the shortfall when the engine went under.
    blip_wait: Duration,
}

impl SeatWait {
    /// `gear`: the gear coming in; `error`: [`rev_error`] (NaN unknown); `throttle`: the
    /// driver's pedal 0..1 (NaN: released). Returns whether it may still wait this tick.
    pub fn update(&mut self, gear: i32, error: f32, throttle: f32, now: Instant) -> bool {
        let under = error < 0.0;
        if self.gear.update(gear, now) {
            self.side.clear();
            self.started_over = error > 0.0;
        }
        if self.side.update(under, now) {
            self.blip_wait = Duration::from_millis(blip_wait_ms(-error));
        }
        let wait = if !error.is_finite() {
            REV_PRESEAT
        } else if under {
            self.blip_wait
        } else if !self.started_over || throttle > REV_FALL_THROTTLE {
            REV_PRESEAT
        } else {
            REV_FALL
        };
        let waited = self.side.elapsed(now).unwrap_or_default();
        let total = self.gear.elapsed(now).unwrap_or_default();
        waited < wait && total < SEAT_MAX
    }

    /// No gear coming in.
    pub fn clear(&mut self) {
        *self = SeatWait::default();
    }
}

/// Strict clutch's stop stall (module doc): gear `selected` in and the clutch out, braking
/// (or the handbrake) with no throttle, under the gear's full minimum speed, at least
/// `STOP_STALL_FLOOR`.
fn stop_stalls(
    selected: Option<i32>,
    clutch_in: bool,
    braking: bool,
    throttle: f32,
    speed: f32,
    min_speeds: &[f32],
) -> bool {
    let Some(g) = selected else { return false };
    let under = gear_value(g, min_speeds)
        .unwrap_or(0.0)
        .max(STOP_STALL_FLOOR);
    // NaN (pedal not seen yet) counts as released.
    let throttling = throttle > STOP_STALL_THROTTLE;
    !clutch_in && braking && !throttling && speed.abs() < under
}

/// Under this speed (m/s) the car counts as stopped and the brake sends nothing.
const STOPPED_SPEED: f32 = 0.05;

/// The game's (accelerate, decelerate) from the pedals: the throttle drives (decelerate in
/// R); the brake brakes against the direction of travel, and sends nothing once the car has
/// stopped. At a standstill decelerate means "drive backward": it revved the engine in a
/// forward gear and would drive the car in R (a light brake, under the automatic clutch's
/// 0.1, leaves the gear engaged). A stopped car with the brake over 0.1 is held instead
/// (target −1). While moving the brake keeps braking, also during a hold: target −1 keeps a
/// stopped car still but doesn't brake a moving one, so without the brake a held car could
/// roll away downhill.
pub fn route_pedals(throttle: f32, brake: f32, reverse_gear: bool, speed: f32) -> (f32, f32) {
    let (mut accel, mut decel) = if reverse_gear {
        (0.0, throttle)
    } else {
        (throttle, 0.0)
    };
    if speed.abs() < STOPPED_SPEED {
        // Stopped: the hold (or nothing, for a light brake) keeps it still.
    } else if speed < 0.0 {
        accel = accel.max(brake);
    } else {
        decel = decel.max(brake);
    }
    (accel, decel)
}

/// Whether the throttle would brake the car: the game takes it against the direction of travel as
/// a brake, about 1 g, with the gear out too, so it goes to the engine alone. From any speed: the
/// game's brake holds a car rolling back on a slope just under walking pace, where a threshold
/// would send it the throttle again and the engine would stay at idle.
pub fn throttle_brakes(gear_out: bool, reverse_gear: bool, speed: f32) -> bool {
    let along = if reverse_gear { -speed } else { speed };
    gear_out && along < 0.0
}

/// What the gearbox writes this tick (see the module doc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    /// The gear the shifter selects (0 reverse, 1..), `None` in neutral.
    pub selected: Option<i32>,
    /// The target gear: the last real gear, or −1 while holding.
    pub target: i32,
    /// The engaged gear: −1 in neutral, with the clutch in or stalled.
    pub engaged: i32,
    pub clutch_in: bool,
    /// The automatic clutch is in (without strict clutch).
    pub auto_clutch: bool,
    /// The engine is off: stalled this tick or before ([`Engine`]).
    pub stalled: bool,
    /// What stalls the engine this tick, if anything does ([`Engine::update`] latches it).
    pub stall: Option<StallCause>,
    /// The car is held at a standstill (target −1).
    pub holding: bool,
}

impl Decision {
    /// The car rolls by itself: no gear in, by the lever, the clutch or a refusal. Not while it is
    /// held, and not stalled in gear with the clutch out, where the dead engine is still on the
    /// wheels.
    pub fn rolls_free(&self) -> bool {
        let off_the_wheels = self.selected.is_none() || self.clutch_in;
        self.engaged == -1 && !self.holding && (!self.stalled || off_the_wheels)
    }
}

/// Decide the gears for `shifter` on a car with `forward` gears. `last_gear` is the last real
/// gear selected (0 reverse, 1..), kept through neutral and updated to the selection (the
/// caller starts it again for each car). `was_holding`: the car was held last tick.
/// `engine_off`: the engine is stalling or off after a stall ([`Engine::stalling`], [`Engine::off`]).
pub fn decide(
    shifter: Gear,
    forward: i32,
    last_gear: &mut i32,
    brake_clutch: &mut bool,
    was_holding: bool,
    engine_off: bool,
    input: &Inputs,
) -> Decision {
    let selected = match shifter {
        Gear::Reverse => Some(0),
        Gear::Neutral => None,
        Gear::Forward(n) => Some(i32::from(n).min(forward)),
    };
    // A refused gear isn't the last gear: the target stays on the gear before it.
    let refused = input.refused.is_some();
    if let Some(g) = selected.filter(|_| !refused) {
        *last_gear = g;
    }
    // Without strict clutch the handbrake near a stop disengages too, so it wins over
    // 1st; with strict clutch it stalls instead (module doc).
    let braking = input.brake > CLUTCH_STOP_BRAKE || input.handbrake;
    let stall_speed = selected.and_then(|g| gear_value(g, input.stall_speeds));
    let assist = clutch_assist(
        brake_clutch,
        input.brake,
        input.throttle,
        input.handbrake,
        input.speed,
        stall_speed,
    );
    let auto_clutch = (!input.strict_clutch || input.paddles)
        && (assist || (input.own_clutch && input.handbrake && selected.is_some_and(|g| g >= 1)));
    let clutch_in = input.clutch_in || auto_clutch;
    // Strict clutch: shifting or stopping in gear without the clutch stalls (module doc).
    // A refused gear never went in, so it can't lug, roll the wrong way or stop the engine;
    // only strict clutch stalls on the refusal itself.
    let in_gear = selected.filter(|_| !refused);
    // On the plugin's clutch the engine pulls, lugs or dies by its own torque, off the throttle
    // too. It was cut at 1,029 RPM and full throttle for a road speed just under the gear's, with
    // the wheels faster, and coasting in 4th at 1,130 RPM (G29, 2026-12-17 and 18).
    let driven = input.own_clutch && !input.choked && !input.was_stalled;
    // The clutch keeps the engine off the wheels: pressed (unless it has choked the engine),
    // automatic or slipping.
    let clutch_open = auto_clutch || (input.clutch_in && !input.choked) || input.slipping;
    let stall = if input.strict_clutch && input.refused == Some(Refused::NoClutch) {
        Some(StallCause::NoClutch)
    } else if !input.paddles && wrong_way(in_gear, clutch_open, input.speed) {
        Some(StallCause::WrongWay)
    } else if input.strict_clutch
        && !input.paddles
        && (stop_stalls(
            in_gear,
            clutch_in,
            braking,
            input.throttle,
            input.speed,
            input.min_speeds,
        ) || (input.blocked && in_gear.is_some()))
    {
        Some(StallCause::StoppedInGear)
    } else if input.dead {
        // The plugin's clutch held the engine down until it died: a stall like any other,
        // which [`Engine`] keeps off. The brake's automatic clutch or neutral don't undo it.
        Some(StallCause::Clutch)
    } else if !input.paddles
        && stalls(
            in_gear,
            clutch_open || driven,
            input.speed,
            input.stall_speeds,
        )
    {
        Some(StallCause::Speed)
    } else {
        None
    };
    let stalled = engine_off || stall.is_some();
    let engaged = if selected.is_some() && !clutch_in && !stalled && !refused {
        *last_gear
    } else {
        -1
    };
    // A dead engine in gear, clutch up, holds the car as a real one does: a car stalled on a 2%
    // hill crept back at up to 0.4 km/h on the game's neutral brake (G29, 2026-12-18).
    let locked = stalled && selected.is_some() && !clutch_in;
    let holding = holds(
        was_holding,
        engaged,
        braking || input.hill_hold || locked,
        input.speed,
    );
    Decision {
        selected,
        target: if holding { -1 } else { *last_gear },
        engaged,
        clutch_in,
        auto_clutch,
        stalled,
        stall,
        holding,
    }
}

/// A gear in with the clutch out while the car rolls the other way faster than
/// `WRONG_WAY_SPEED`: 1st and up rolling backward, R rolling forward.
fn wrong_way(selected: Option<i32>, clutch_open: bool, speed: f32) -> bool {
    !clutch_open
        && match selected {
            Some(0) => !reverse_allowed(speed),
            Some(_) => speed < -WRONG_WAY_SPEED,
            None => false,
        }
}

/// The engine's state ([`Engine::state`]), by number for recordings ([`EngineState::NAMES`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EngineState {
    #[default]
    Running = 0,
    /// The stall shudder plays; the clutch or neutral can still save it.
    Stalling = 1,
    /// Stalled, waiting for a start.
    Off = 2,
    /// The starter turns.
    Cranking = 3,
}

impl EngineState {
    /// Each state's name, by number.
    pub const NAMES: [&'static str; 4] = ["running", "stalling", "off", "cranking"];

    /// The name, as in [`EngineState::NAMES`].
    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }
}

/// The stall shudder plays this long after the engine stalls, and the clutch or neutral can save
/// it meanwhile.
pub const STALL_SHUDDER: Duration = Duration::from_millis(1000);
/// The same with strict clutch: a shorter window to catch it (owner, PR 94 review, 2026-12-18).
pub const STRICT_STALL_SHUDDER: Duration = Duration::from_millis(500);
/// The starter turns this long before the engine runs (the FFB plays the crank meanwhile).
pub const CRANK: Duration = Duration::from_millis(500);

/// The engine as the manual gearbox models it (module doc): running, or off after a stall
/// until it is started again. Start a new one for each car.
#[derive(Clone, Copy, Debug, Default)]
pub struct Engine {
    off: Option<Off>,
    /// Strict clutch (setting `gearbox.strict_clutch`): the shudder and the save window last
    /// [`STRICT_STALL_SHUDDER`]. Set by the caller before [`Engine::update`].
    pub strict_clutch: bool,
}

#[derive(Clone, Copy, Debug)]
struct Off {
    cause: StallCause,
    /// When it began stalling; it is off (no longer stalling) from `STALL_SHUDDER` later.
    at: Instant,
    dead: bool,
    /// The starter has turned since then, and whether the throttle turned it ([`auto_start`]).
    cranking: Option<(Instant, bool)>,
}

/// Without strict clutch, the throttle past this starts a stalled engine ([`auto_start`]).
const AUTO_START_THROTTLE: f32 = 0.1;
/// The throttle starts a stalled engine only this long after the stall, so a stall with the
/// throttle still down (flooring it into a wall) is felt before the engine comes back.
pub const AUTO_START_DELAY: Duration = Duration::from_millis(1500);

/// Without strict clutch, the throttle starts a stalled engine, whatever the clutch (module
/// doc). With a gear from the H-shifter (`lever`), only one that pulls at `speed`: 1st and R
/// always, a higher gear at or over its stall speed (`stall_speeds`), so 4th doesn't start
/// from a stop but does at 40 mph, as do 3rd, 2nd and 1st. NaN (pedal not seen yet) doesn't.
pub fn auto_start(
    strict_clutch: bool,
    throttle: f32,
    lever: Option<i32>,
    speed: f32,
    stall_speeds: &[f32],
) -> bool {
    let pulls = match lever {
        Some(g) if g >= 2 => gear_value(g, stall_speeds).is_none_or(|stall| speed >= stall),
        _ => true,
    };
    !strict_clutch && throttle > AUTO_START_THROTTLE && pulls
}

/// A push start needs at least this speed (m/s, 10 mph), whatever the gear: under it the
/// wheels can't turn the engine over (owner, 2026-12-19: 1st's stall speed, about 2 mph, was
/// too easy).
pub const PUSH_START_SPEED: f32 = 4.47;

/// A push start: with the engine off, letting the clutch pedal up (`clutch_released`, from in
/// last tick) in a forward gear the H-shifter picked (`gear`) while rolling forward at or over
/// [`PUSH_START_SPEED`] and that gear's stall speed (`stall_speeds`, [`Inputs::stall_speeds`])
/// turns the engine over, so it starts without the button. Unknown speeds don't.
pub fn push_start(
    gear: Option<i32>,
    clutch_released: bool,
    speed: f32,
    stall_speeds: &[f32],
) -> bool {
    clutch_released
        && speed >= PUSH_START_SPEED
        && gear.filter(|&g| g >= 1).is_some_and(|g| {
            gear_value(g, stall_speeds).is_some_and(|stall| stall.is_finite() && speed >= stall)
        })
}

/// An engine started by the throttle ([`auto_start`]) takes the lowest forward gear with room
/// under its top speed: at most this share of it.
const AUTO_GEAR_HEADROOM: f32 = 0.8;

/// The gear for the car's `speed` (m/s) after the throttle starts a stalled engine: R when
/// rolling backward over `WRONG_WAY_SPEED`, else the lowest forward gear that doesn't stall at
/// this speed (1st never does) and is under `AUTO_GEAR_HEADROOM` of its top speed; failing
/// that the lowest that is under its top speed, else the top gear. An unknown speed is no
/// limit.
pub fn gear_for_speed(speed: f32, forward: i32, speeds: &GearSpeeds) -> Gear {
    if speed < -WRONG_WAY_SPEED {
        return Gear::Reverse;
    }
    let at = |v: &[f32], g: i32| {
        usize::try_from(g - 1)
            .ok()
            .and_then(|i| v.get(i).copied())
            .filter(|x| x.is_finite())
    };
    let v = speed.max(0.0);
    let pulls = |g: i32| g == 1 || at(speeds.min, g).is_none_or(|m| v >= m * speeds.stall_share);
    let under = |g: i32, share: f32| at(speeds.max, g).is_none_or(|m| v <= m * share);
    let forward = forward.clamp(1, i32::from(u8::MAX));
    let gear = (1..=forward)
        .find(|&g| pulls(g) && under(g, AUTO_GEAR_HEADROOM))
        .or_else(|| (1..=forward).find(|&g| pulls(g) && under(g, 1.0)))
        .unwrap_or(forward);
    Gear::Forward(u8::try_from(gear).unwrap_or(u8::MAX))
}

impl Engine {
    /// The engine is off (stalled and not started again).
    pub fn off(&self) -> bool {
        self.off.is_some_and(|o| o.dead)
    }

    /// The engine is stalling: for `STALL_SHUDDER` from the stall, before it is off. The
    /// clutch in, neutral or (for a lug) a gear that pulls meanwhile saves it
    /// ([`Engine::update`]).
    pub fn stalling(&self) -> bool {
        self.off.is_some_and(|o| !o.dead)
    }

    /// Running, stalling, off or cranking.
    pub fn state(&self) -> EngineState {
        match self.off {
            None => EngineState::Running,
            Some(o) if !o.dead => EngineState::Stalling,
            Some(o) if o.cranking.is_some() => EngineState::Cranking,
            Some(_) => EngineState::Off,
        }
    }

    /// What stalls or stalled it, while stalling or off.
    pub fn cause(&self) -> Option<StallCause> {
        self.off.map(|o| o.cause)
    }

    /// The driver switches the engine off (the ignition): off at once, with no shudder, running
    /// or stalling. It stays off until the start input, as after a stall, but the throttle
    /// never starts it ([`auto_start`]): the key is off. Already off, nothing changes.
    pub fn switch_off(&mut self, now: Instant) {
        if !self.off() {
            self.off = Some(Off {
                cause: StallCause::SwitchedOff,
                at: now,
                dead: true,
                cranking: None,
            });
        }
    }

    /// The starter is turning.
    pub fn cranking(&self) -> bool {
        self.off.is_some_and(|o| o.cranking.is_some())
    }

    /// One tick. `stall`: what stalls the engine this tick ([`Decision::stall`]); `free`: the
    /// clutch is in or no gear is selected; `start`: the start input this tick; `auto`: the
    /// throttle starts it ([`auto_start`]).
    ///
    /// Running, a stall starts it stalling ([`Engine::stalling`]): for `STALL_SHUDDER` the
    /// shudder plays, and `free` saves it (running again, as a real engine caught by the
    /// clutch), as does a lug stall's gear no longer lugging (a downshift: `stall` is none).
    /// After that it is off. Off, the start input with `free`, or `auto` from
    /// `AUTO_START_DELAY` after the stall began, turns the starter, and the engine runs once it
    /// has turned for `CRANK`; losing what turned it (`free`, or `auto` for the throttle) stops
    /// the starter. Returns `Some(by_throttle)` on the tick the engine starts.
    pub fn update(
        &mut self,
        stall: Option<StallCause>,
        free: bool,
        start: bool,
        auto: bool,
        now: Instant,
    ) -> Option<bool> {
        let shudder_time = self.shudder_time();
        let Some(off) = &mut self.off else {
            self.off = stall.map(|cause| Off {
                cause,
                at: now,
                dead: false,
                cranking: None,
            });
            return None;
        };
        if !off.dead {
            // A lug ends with a gear that pulls at this speed (a downshift): saved too.
            let unlugged = off.cause == StallCause::Speed && stall.is_none();
            if free || unlugged {
                self.off = None;
            } else if now.saturating_duration_since(off.at) >= shudder_time {
                off.dead = true;
            }
            return None;
        }
        match off.cranking {
            Some((_, by_throttle)) if !(if by_throttle { auto } else { free }) => {
                off.cranking = None;
            }
            Some((t, by_throttle)) if now.saturating_duration_since(t) >= CRANK => {
                self.off = None;
                return Some(by_throttle);
            }
            Some(_) => {}
            None if auto
                && off.cause != StallCause::SwitchedOff
                && now.saturating_duration_since(off.at) >= AUTO_START_DELAY =>
            {
                off.cranking = Some((now, true));
            }
            None if free && start => off.cranking = Some((now, false)),
            None => {}
        }
        None
    }

    /// A push start ([`push_start`]): an engine that is off runs at once, without the starter.
    /// Not one the driver switched off ([`Engine::switch_off`]): the key is off. Returns
    /// whether it started.
    pub fn push_start(&mut self) -> bool {
        let started = self.off() && self.cause() != Some(StallCause::SwitchedOff);
        if started {
            self.off = None;
        }
        started
    }

    /// The FFB plays the stall shudder: while stalling ([`Engine::stalling`]).
    pub fn shudder(&self) -> bool {
        self.stalling()
    }

    /// How long it stalls before it is off: [`STALL_SHUDDER`], or [`STRICT_STALL_SHUDDER`].
    pub fn shudder_time(&self) -> Duration {
        if self.strict_clutch {
            STRICT_STALL_SHUDDER
        } else {
            STALL_SHUDDER
        }
    }
}

#[cfg(test)]
mod engine_tests {
    use std::time::{Duration, Instant};

    use super::{
        AUTO_START_DELAY, BLOCKED_TIME, Blocked, CRANK, Engine, EngineState, GearSpeeds, Inputs,
        Refused, STALL_SHUDDER, StallCause, auto_start, decide, gear_for_speed, push_start,
    };
    use crate::input::Gear;

    const MIN: [f32; 3] = [1.4, 7.8, 12.0];
    /// Half of each minimum speed ([`super::stall_speeds`] without the gears' engine speeds).
    const STALL: [f32; 3] = [0.7, 3.9, 6.0];

    fn inputs(clutch_in: bool, speed: f32, strict: bool) -> Inputs<'static> {
        Inputs {
            shifter: None,
            clutch_in,
            slipping: false,
            choked: false,
            dead: false,
            own_clutch: false,
            was_stalled: false,
            revving: false,
            brake: 0.0,
            throttle: 0.0,
            handbrake: false,
            speed,
            forward_gears: Some(3),
            min_speeds: &MIN,
            strict_clutch: strict,
            stall_speeds: if strict { &MIN } else { &STALL },
            refused: None,
            hill_hold: false,
            paddles: false,
            blocked: false,
            throttle_start: true,
        }
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn held_still_in_first_with_the_clutch_up_stalls_with_strict_clutch() {
        let t0 = Instant::now();
        let mut b = Blocked::default();
        // 1st, clutch up, against a wall: stalls once held still for BLOCKED_TIME.
        assert!(!b.update(Some(1), false, 0.0, t0));
        assert!(!b.update(Some(1), false, 0.1, t0 + ms(500)));
        assert!(b.update(Some(1), false, 0.0, t0 + BLOCKED_TIME));
        // Moving off, the clutch in, neutral or 2nd: never, and it starts over.
        assert!(!b.update(Some(1), false, 1.0, t0 + ms(800)));
        assert!(!b.update(Some(1), false, 0.0, t0 + ms(900)));
        assert!(!b.update(Some(1), true, 0.0, t0 + ms(2000)));
        assert!(!b.update(None, false, 0.0, t0 + ms(3000)));
        assert!(!b.update(Some(2), false, 0.0, t0 + ms(4000)));
        // R the same.
        let mut b = Blocked::default();
        b.update(Some(0), false, 0.0, t0);
        assert!(b.update(Some(0), false, -0.1, t0 + BLOCKED_TIME));

        // The gearbox stalls on it with strict clutch, not without, and not on the paddles.
        let mut last = 1;
        let mut input = inputs(false, 0.0, true);
        input.blocked = true;
        let d = decide(
            Gear::Forward(1),
            3,
            &mut last,
            &mut false,
            false,
            false,
            &input,
        );
        assert_eq!(d.stall, Some(StallCause::StoppedInGear));
        input.strict_clutch = false;
        let d = decide(
            Gear::Forward(1),
            3,
            &mut last,
            &mut false,
            false,
            false,
            &input,
        );
        assert_eq!(d.stall, None);
        input.strict_clutch = true;
        input.paddles = true;
        let d = decide(
            Gear::Forward(1),
            3,
            &mut last,
            &mut false,
            false,
            false,
            &input,
        );
        assert_eq!(d.stall, None);
    }

    #[test]
    fn letting_the_clutch_up_rolling_in_gear_push_starts() {
        // Over the gear's stall speed, the clutch let up in a forward gear.
        assert!(push_start(Some(2), true, 4.5, &STALL));
        assert!(push_start(Some(3), true, 6.0, &STALL));
        // Under 10 mph, even over the gear's stall speed; under the gear's stall speed.
        assert!(!push_start(Some(1), true, 4.0, &STALL));
        assert!(!push_start(Some(3), true, 5.0, &STALL));
        // The clutch not let up this tick, neutral, reverse or an unknown speed.
        assert!(!push_start(Some(2), false, 9.0, &STALL));
        assert!(!push_start(None, true, 9.0, &STALL));
        assert!(!push_start(Some(0), true, 9.0, &STALL));
        assert!(!push_start(Some(2), true, f32::NAN, &STALL));
        assert!(!push_start(Some(2), true, 9.0, &[f32::NAN, f32::NAN]));

        // An engine that is off runs at once; one that runs or is still stalling is left alone.
        let t0 = Instant::now();
        let (mut e, _) = stalled(StallCause::StoppedInGear, t0);
        assert!(e.push_start());
        assert_eq!(e.state(), EngineState::Running);
        assert!(!e.push_start());
        let mut e = Engine::default();
        e.update(Some(StallCause::Speed), false, false, false, t0);
        assert!(e.stalling());
        assert!(!e.push_start());
        assert!(e.stalling());
    }

    /// An engine stalled by `cause` at `t0`, off from the returned time.
    fn stalled(cause: StallCause, t0: Instant) -> (Engine, Instant) {
        let mut e = Engine::default();
        e.update(Some(cause), false, false, false, t0);
        // The cause holds through the shudder (a lug with no downshift).
        let t = t0 + STALL_SHUDDER;
        e.update(Some(cause), false, false, false, t);
        assert!(e.off());
        (e, t)
    }

    #[test]
    fn it_stalls_for_the_shudder_then_is_off() {
        let t0 = Instant::now();
        let mut e = Engine::default();
        assert!(!e.shudder());
        assert_eq!(e.state(), EngineState::Running);
        e.update(Some(StallCause::Speed), false, false, false, t0);
        assert!(e.stalling() && e.shudder() && !e.off());
        assert_eq!(e.state(), EngineState::Stalling);
        assert_eq!(e.cause(), Some(StallCause::Speed));
        e.update(
            Some(StallCause::Speed),
            false,
            false,
            false,
            t0 + STALL_SHUDDER - ms(1),
        );
        assert!(e.stalling());
        e.update(
            Some(StallCause::Speed),
            false,
            false,
            false,
            t0 + STALL_SHUDDER,
        );
        assert!(e.off() && !e.stalling() && !e.shudder());
    }

    #[test]
    fn the_clutch_or_neutral_while_stalling_saves_it() {
        let t0 = Instant::now();
        let mut e = Engine::default();
        e.update(Some(StallCause::NoClutch), false, false, false, t0);
        e.update(None, true, false, false, t0 + ms(500));
        assert!(!e.stalling() && !e.off() && !e.shudder());
        // A lug: a gear that pulls (a downshift) saves it too; another cause doesn't end that way.
        let mut e = Engine::default();
        e.update(Some(StallCause::Speed), false, false, false, t0);
        e.update(Some(StallCause::Speed), false, false, false, t0 + ms(300));
        assert!(e.stalling());
        e.update(None, false, false, false, t0 + ms(400));
        assert_eq!(e.state(), EngineState::Running);
        let mut e = Engine::default();
        e.update(Some(StallCause::NoClutch), false, false, false, t0);
        e.update(None, false, false, false, t0 + ms(400));
        assert!(e.stalling());
        // Too late: off already, the clutch only lets the starter turn.
        let (mut e, t) = stalled(StallCause::Speed, t0);
        e.update(None, true, false, false, t + ms(100));
        assert!(e.off());
    }

    #[test]
    fn a_stall_stays_off_through_the_clutch_neutral_and_a_lower_gear() {
        let (mut e, t) = stalled(StallCause::Speed, Instant::now());
        // No stall any more (clutch in, neutral, 1st): still off without the start input.
        e.update(None, true, false, false, t + ms(100));
        e.update(None, false, false, false, t + ms(2000));
        assert!(e.off());
    }

    #[test]
    fn it_starts_after_cranking_with_the_clutch_in_or_neutral() {
        let (mut e, t) = stalled(StallCause::StoppedInGear, Instant::now());
        // The start input in gear with the clutch out does nothing.
        e.update(None, false, true, false, t + ms(100));
        assert!(!e.cranking());
        assert_eq!(e.state(), EngineState::Off);
        e.update(None, true, true, false, t + ms(200));
        assert!(e.cranking() && !e.shudder());
        assert_eq!(e.state(), EngineState::Cranking);
        e.update(None, true, false, false, t + ms(200) + CRANK - ms(1));
        assert!(e.off());
        e.update(None, true, false, false, t + ms(200) + CRANK);
        assert!(!e.off());
    }

    #[test]
    fn letting_the_clutch_out_stops_the_starter() {
        let (mut e, t) = stalled(StallCause::Speed, Instant::now());
        e.update(None, true, true, false, t + ms(100));
        e.update(None, false, false, false, t + ms(300));
        assert!(!e.cranking());
        // Back in: the start input has to come again.
        e.update(None, true, false, false, t + ms(100) + CRANK * 2);
        assert!(e.off() && !e.cranking());
    }

    #[test]
    fn without_strict_clutch_the_throttle_starts_it_in_any_gear() {
        assert!(auto_start(false, 0.3, None, 0.0, &STALL));
        assert!(!auto_start(true, 0.3, None, 0.0, &STALL));
        assert!(!auto_start(false, 0.05, None, 0.0, &STALL));
        assert!(!auto_start(false, f32::NAN, None, 0.0, &STALL));
        // A gear from the H-shifter only if it pulls at this speed: 1st and R from a stop, 3rd
        // not from a stop but at its stall speed, and every gear under it there too.
        assert!(auto_start(false, 0.3, Some(1), 0.0, &STALL));
        assert!(auto_start(false, 0.3, Some(0), 0.0, &STALL));
        assert!(!auto_start(false, 0.3, Some(3), 0.0, &STALL));
        assert!(auto_start(false, 0.3, Some(3), 6.0, &STALL));
        assert!(auto_start(false, 0.3, Some(2), 6.0, &STALL));
        assert!(auto_start(false, 0.3, Some(1), 6.0, &STALL));
        let t0 = Instant::now();
        let (mut e, _) = stalled(StallCause::Speed, t0);
        // The throttle still down from before the stall: nothing until the delay.
        e.update(None, false, false, true, t0 + AUTO_START_DELAY - ms(1));
        assert!(!e.cranking());
        // In gear, clutch out: the throttle turns the starter.
        let t1 = t0 + AUTO_START_DELAY;
        assert_eq!(e.update(None, false, false, true, t1), None);
        assert!(e.cranking());
        assert_eq!(e.update(None, false, false, true, t1 + CRANK), Some(true));
        assert!(!e.off());
    }

    #[test]
    fn lifting_off_the_throttle_stops_its_starter() {
        let t0 = Instant::now();
        let (mut e, _) = stalled(StallCause::Speed, t0);
        let t1 = t0 + AUTO_START_DELAY;
        e.update(None, true, false, true, t1);
        assert!(e.cranking());
        // The clutch is in, but the throttle turned it: lifting stops it.
        e.update(None, true, false, false, t1 + ms(100));
        assert!(!e.cranking());
    }

    #[test]
    fn the_start_button_needs_no_delay() {
        let (mut e, t) = stalled(StallCause::Speed, Instant::now());
        e.update(None, true, true, false, t + ms(100));
        assert_eq!(
            e.update(None, true, false, false, t + ms(100) + CRANK),
            Some(false)
        );
    }

    #[test]
    fn the_gear_for_the_speed() {
        // 1st 0-15 m/s, 2nd from 7.8 (stalls under 3.9) to 25, 3rd from 12 (6) to 40.
        let speeds = GearSpeeds {
            min: &[1.4, 7.8, 12.0],
            max: &[15.0, 25.0, 40.0],
            stall_share: 0.5,
        };
        assert_eq!(gear_for_speed(0.0, 3, &speeds), Gear::Forward(1));
        assert_eq!(gear_for_speed(11.0, 3, &speeds), Gear::Forward(1));
        // Over 0.8 of 1st's top speed: 2nd.
        assert_eq!(gear_for_speed(13.0, 3, &speeds), Gear::Forward(2));
        assert_eq!(gear_for_speed(30.0, 3, &speeds), Gear::Forward(3));
        // Past every headroom: the lowest under its top speed; past them all, the top gear.
        assert_eq!(gear_for_speed(38.0, 3, &speeds), Gear::Forward(3));
        assert_eq!(gear_for_speed(50.0, 3, &speeds), Gear::Forward(3));
        assert_eq!(gear_for_speed(-2.0, 3, &speeds), Gear::Reverse);
        assert_eq!(gear_for_speed(-0.5, 3, &speeds), Gear::Forward(1));
        // No gear table: 1st.
        let none = GearSpeeds {
            min: &[],
            max: &[],
            stall_share: 0.5,
        };
        assert_eq!(gear_for_speed(30.0, 6, &none), Gear::Forward(1));
    }

    #[test]
    fn an_engine_off_engages_no_gear() {
        let mut last = 1;
        let d = decide(
            Gear::Forward(1),
            3,
            &mut last,
            &mut false,
            false,
            true,
            &inputs(false, 5.0, false),
        );
        assert!(d.stalled);
        assert_eq!(d.stall, None);
        assert_eq!(d.engaged, -1);
        let d = decide(
            Gear::Forward(1),
            3,
            &mut last,
            &mut false,
            false,
            false,
            &inputs(false, 5.0, false),
        );
        assert!(!d.stalled);
        assert_eq!(d.engaged, 1);
    }

    #[test]
    fn a_gear_against_the_rolling_direction_stalls() {
        let mut last = 1;
        let back = inputs(false, -1.5, false);
        let d = decide(
            Gear::Forward(1),
            3,
            &mut last,
            &mut false,
            false,
            false,
            &back,
        );
        assert_eq!(d.stall, Some(StallCause::WrongWay));
        assert_eq!(d.engaged, -1);
        let d = decide(
            Gear::Reverse,
            3,
            &mut last,
            &mut false,
            false,
            false,
            &inputs(false, 1.5, false),
        );
        assert_eq!(d.stall, Some(StallCause::WrongWay));
        // Creeping back on a hill start, the clutch in, or R going backward: no stall.
        for (gear, input) in [
            (Gear::Forward(1), inputs(false, -0.5, false)),
            (Gear::Forward(1), inputs(true, -3.0, false)),
            (Gear::Reverse, inputs(false, -3.0, false)),
        ] {
            assert_eq!(
                decide(gear, 3, &mut last, &mut false, false, false, &input).stall,
                None
            );
        }
    }

    #[test]
    fn lug_and_stop_stalls_name_their_cause() {
        let mut last = 1;
        let d = decide(
            Gear::Forward(3),
            3,
            &mut last,
            &mut false,
            false,
            false,
            &inputs(false, 2.0, false),
        );
        assert_eq!(d.stall, Some(StallCause::Speed));
        let stop = Inputs {
            brake: 0.5,
            ..inputs(false, 0.5, true)
        };
        let d = decide(
            Gear::Forward(1),
            3,
            &mut last,
            &mut false,
            false,
            false,
            &stop,
        );
        assert_eq!(d.stall, Some(StallCause::StoppedInGear));
    }

    #[test]
    fn the_paddles_never_stall_like_a_dual_clutch() {
        let paddles = |clutch_in, speed, strict| Inputs {
            paddles: true,
            ..inputs(clutch_in, speed, strict)
        };
        let mut last = 1;
        let stall = |gear, input: &Inputs, last: &mut i32| {
            decide(gear, 3, last, &mut false, false, false, input).stall
        };
        // Rolling against the gear, or a gear too high for the speed: no stall.
        assert_eq!(
            stall(Gear::Forward(1), &paddles(false, -1.5, false), &mut last),
            None
        );
        assert_eq!(
            stall(Gear::Reverse, &paddles(false, 1.5, false), &mut last),
            None
        );
        assert_eq!(
            stall(Gear::Forward(3), &paddles(false, 2.0, false), &mut last),
            None
        );
        // Braked to a stop in gear with strict clutch: the clutch opens, as a dual clutch's does.
        let stop = Inputs {
            brake: 0.5,
            ..paddles(false, 0.5, true)
        };
        let d = decide(
            Gear::Forward(1),
            3,
            &mut last,
            &mut false,
            false,
            false,
            &stop,
        );
        assert_eq!((d.stall, d.auto_clutch, d.engaged), (None, true, -1));
        // The H-shifter's gear still stalls there.
        let lever = Inputs {
            brake: 0.5,
            ..inputs(false, 0.5, true)
        };
        assert_eq!(
            stall(Gear::Forward(1), &lever, &mut last),
            Some(StallCause::StoppedInGear)
        );
    }

    #[test]
    fn a_paddle_gear_too_slow_for_the_speed_steps_down() {
        use super::Sequential;
        let mut s = Sequential::default();
        s.adopt(Gear::Forward(3));
        // Fast enough for 3rd: it stays.
        assert_eq!(s.fit(&STALL, 7.0), Gear::Forward(3));
        // Slowing under 3rd's stall speed: 2nd, then 1st under 2nd's.
        assert_eq!(s.fit(&STALL, 5.0), Gear::Forward(2));
        assert_eq!(s.fit(&STALL, 1.0), Gear::Forward(1));
        // From 3rd straight to the gear that pulls.
        s.adopt(Gear::Forward(3));
        assert_eq!(s.fit(&STALL, 0.0), Gear::Forward(1));
        // An upshift too high for the speed doesn't go in.
        s.update(true, false, None, 3, 2.0);
        assert_eq!(s.fit(&STALL, 2.0), Gear::Forward(1));
        // Unknown stall speeds: left as it is.
        s.adopt(Gear::Forward(3));
        assert_eq!(s.fit(&[], 0.0), Gear::Forward(3));
        // A gear the H-shifter set is the driver's.
        let mut s = Sequential::default();
        s.update(false, false, Some(Gear::Forward(3)), 3, 1.0);
        assert_eq!(s.fit(&STALL, 1.0), Gear::Forward(3));
    }

    #[test]
    fn switched_off_stays_off_until_the_start_input() {
        let t0 = Instant::now();
        let mut e = Engine::default();
        e.switch_off(t0);
        assert_eq!(e.state(), EngineState::Off);
        assert_eq!(e.cause(), Some(StallCause::SwitchedOff));
        assert!(!e.shudder());
        // The throttle doesn't start it, however long after: the key is off.
        let late = t0 + AUTO_START_DELAY * 3;
        assert_eq!(e.update(None, true, false, true, late), None);
        assert_eq!(e.state(), EngineState::Off);
        // Nor does a push start.
        assert!(!e.push_start());
        // In gear with the clutch up, the start input doesn't either.
        assert_eq!(e.update(None, false, true, false, late), None);
        assert_eq!(e.state(), EngineState::Off);
        // Clutch in or neutral and the start input: the starter, then it runs.
        assert_eq!(e.update(None, true, true, false, late), None);
        assert_eq!(e.state(), EngineState::Cranking);
        assert_eq!(
            e.update(None, true, false, false, late + CRANK),
            Some(false)
        );
        assert_eq!(e.state(), EngineState::Running);
        // Switched off while stalling: off at once. Already off: the stall's cause is kept.
        e.update(Some(StallCause::Speed), false, false, false, late);
        assert!(e.stalling());
        e.switch_off(late);
        assert_eq!(
            (e.state(), e.cause()),
            (EngineState::Off, Some(StallCause::SwitchedOff))
        );
        let mut e = Engine::default();
        e.update(Some(StallCause::Speed), false, false, false, t0);
        e.update(
            Some(StallCause::Speed),
            false,
            false,
            false,
            t0 + STALL_SHUDDER,
        );
        e.switch_off(t0 + STALL_SHUDDER);
        assert_eq!(e.cause(), Some(StallCause::Speed));
    }

    #[test]
    fn strict_clutch_has_half_a_second_to_save_it() {
        let t0 = Instant::now();
        let mut e = Engine {
            strict_clutch: true,
            ..Engine::default()
        };
        e.update(Some(StallCause::Speed), false, false, false, t0);
        e.update(Some(StallCause::Speed), false, false, false, t0 + ms(499));
        assert!(e.stalling());
        e.update(Some(StallCause::Speed), false, false, false, t0 + ms(500));
        assert!(e.off());
        // Without strict clutch the full second.
        let mut e = Engine::default();
        e.update(Some(StallCause::Speed), false, false, false, t0);
        e.update(Some(StallCause::Speed), false, false, false, t0 + ms(500));
        assert!(e.stalling() && e.shudder_time() == STALL_SHUDDER);
    }

    #[test]
    fn a_shift_without_the_clutch_stalls_only_with_strict_clutch() {
        let shifted = |strict| Inputs {
            refused: Some(Refused::NoClutch),
            ..inputs(false, 15.0, strict)
        };
        let mut last = 3;
        let d = decide(
            Gear::Forward(4),
            6,
            &mut last,
            &mut false,
            false,
            false,
            &shifted(true),
        );
        assert_eq!(d.stall, Some(StallCause::NoClutch));
        assert_eq!(d.engaged, -1);
        // Without strict clutch the gear only stays out, and the engine runs.
        let mut last = 3;
        let d = decide(
            Gear::Forward(4),
            6,
            &mut last,
            &mut false,
            false,
            false,
            &shifted(false),
        );
        assert_eq!((d.stall, d.engaged, d.stalled), (None, -1, false));
        // A refused gear that would lug or roll the wrong way never went in: no stall.
        for (gear, speed) in [(Gear::Forward(3), 2.0), (Gear::Forward(1), -3.0)] {
            let input = Inputs {
                refused: Some(Refused::NoClutch),
                ..inputs(false, speed, false)
            };
            let mut last = 1;
            assert_eq!(
                decide(gear, 3, &mut last, &mut false, false, false, &input).stall,
                None
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GearBands, stall_speeds, stalls};

    #[test]
    fn a_slipping_clutch_doesnt_stall_the_gear() {
        use super::{Gear, Inputs, decide};
        let stalled = |clutch_in, slipping, choked| {
            let input = Inputs {
                shifter: Some(Gear::Forward(3)),
                clutch_in,
                slipping,
                choked,
                dead: false,
                own_clutch: false,
                was_stalled: false,
                revving: false,
                brake: 0.0,
                throttle: 1.0,
                handbrake: false,
                speed: 2.0,
                forward_gears: Some(7),
                min_speeds: AVENGER.min_speeds,
                strict_clutch: false,
                stall_speeds: &[f32::NAN, f32::NAN, 6.0],
                refused: None,
                hill_hold: false,
                paddles: false,
                blocked: false,
                throttle_start: true,
            };
            let d = decide(
                Gear::Forward(3),
                7,
                &mut 3,
                &mut false,
                false,
                false,
                &input,
            );
            (d.stalled, d.engaged)
        };
        // Pulling away in 3rd: the engine is the clutch's business until it closes.
        assert_eq!(stalled(true, false, false), (false, -1));
        assert_eq!(stalled(false, true, false), (false, 3));
        assert_eq!(stalled(false, false, false), (true, -1));
        // Dragged down to where the engine dies, with the pedal still half in.
        assert_eq!(stalled(true, false, true), (true, -1));
    }

    #[test]
    fn a_dead_engine_stalls_any_gear_and_the_handbrake_doesnt_undo_it() {
        use super::{Gear, Inputs, decide};
        let at = |gear: u8, dead, own_clutch, handbrake, strict_clutch| {
            let input = Inputs {
                shifter: Some(Gear::Forward(gear)),
                clutch_in: false,
                slipping: false,
                choked: dead,
                dead,
                own_clutch,
                was_stalled: false,
                revving: false,
                brake: 0.0,
                throttle: 1.0,
                handbrake,
                speed: 18.0,
                forward_gears: Some(7),
                min_speeds: AVENGER.min_speeds,
                strict_clutch,
                stall_speeds: &[f32::NAN, f32::NAN, 6.0],
                refused: None,
                hill_hold: false,
                paddles: false,
                blocked: false,
                throttle_start: true,
            };
            let d = decide(
                Gear::Forward(gear),
                7,
                &mut 3,
                &mut false,
                false,
                false,
                &input,
            );
            (d.stalled, d.auto_clutch, d.engaged)
        };
        assert_eq!(at(3, true, false, false, false), (true, false, -1));
        assert_eq!(at(1, true, false, false, false), (true, false, -1));
        assert_eq!(at(3, false, false, true, false), (false, false, 3));
        // With the plugin's clutch the handbrake opens it at once, but an engine already dead
        // stays a stall: the automatic clutch doesn't start it.
        assert_eq!(at(3, false, true, true, false), (false, true, -1));
        assert_eq!(at(3, true, true, true, false), (true, true, -1));
        assert_eq!(at(3, false, true, false, false), (false, false, 3));
        // Strict clutch has no such help.
        assert_eq!(at(3, false, true, true, true), (false, false, 3));
        assert_eq!(at(3, true, true, true, true), (true, false, -1));
    }

    #[test]
    fn a_driven_engine_decides_on_the_stall_itself_and_stays_dead() {
        use super::{Gear, Inputs, decide};
        let at = |gear: u8, speed, throttle, choked, dead, was_stalled| {
            let input = Inputs {
                shifter: Some(Gear::Forward(gear)),
                clutch_in: false,
                slipping: false,
                choked,
                dead,
                own_clutch: true,
                was_stalled,
                revving: false,
                brake: 0.0,
                throttle,
                handbrake: false,
                speed,
                forward_gears: Some(7),
                min_speeds: AVENGER.min_speeds,
                strict_clutch: false,
                stall_speeds: &[f32::NAN, f32::NAN, 6.0],
                refused: None,
                hill_hold: false,
                paddles: false,
                blocked: false,
                throttle_start: true,
            };
            decide(
                Gear::Forward(gear),
                7,
                &mut 3,
                &mut false,
                false,
                false,
                &input,
            )
            .stalled
        };
        // Just under 3rd's speed: it pulls with the throttle, and lugs on without.
        assert!(!at(3, 5.8, 1.0, false, false, false));
        assert!(!at(3, 5.8, 0.0, false, false, false));
        assert!(at(3, 5.8, 0.0, true, false, false));
        // Dragged down, or already off: the throttle doesn't bring it back.
        assert!(at(3, 5.8, 1.0, true, false, false));
        assert!(at(3, 5.8, 1.0, false, false, true));
        // Dead in 1st at walking pace is a stall too, and off, it stays off there.
        assert!(at(1, 0.5, 1.0, false, true, false));
        assert!(at(1, 0.5, 1.0, false, true, true));
    }

    #[test]
    fn a_car_stalled_in_gear_is_held_once_slow_and_rolls_with_the_clutch_in_or_neutral() {
        use super::{Gear, Inputs, decide};
        let at = |shifter, clutch_in, speed: f32, was_holding| {
            let input = Inputs {
                shifter: Some(shifter),
                clutch_in,
                slipping: false,
                choked: false,
                dead: false,
                own_clutch: true,
                was_stalled: true,
                revving: false,
                brake: 0.0,
                throttle: 0.0,
                handbrake: false,
                speed,
                forward_gears: Some(6),
                min_speeds: &[],
                strict_clutch: false,
                stall_speeds: &[0.0, 2.0, 4.0, 6.0, 8.0, 10.0],
                refused: None,
                hill_hold: false,
                paddles: false,
                blocked: false,
                throttle_start: true,
            };
            // The engine is off after a stall (`Engine`).
            let d = decide(shifter, 6, &mut 3, &mut false, was_holding, true, &input);
            (d.stalled, d.holding)
        };
        let third = Gear::Forward(3);
        // Rolling back slowly, stalled in 3rd: held from under 0.3 m/s, and stays held.
        assert_eq!(at(third, false, -0.2, false), (true, true));
        assert_eq!(at(third, false, -0.5, true), (true, true));
        // Not while it still rolls faster.
        assert_eq!(at(third, false, -0.5, false), (true, false));
        // Neutral or the clutch: nothing holds it, it rolls, and the engine stays off.
        assert_eq!(at(Gear::Neutral, false, -0.2, false), (true, false));
        assert_eq!(at(third, true, -0.2, true), (true, false));
    }

    #[test]
    fn hill_start_assist_holds_for_a_moment_or_until_the_clutch_bites() {
        use super::{Gear, Hill, HillHold};
        use std::time::{Duration, Instant};
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let hill = |brake, share| Hill {
            held: true,
            gear: Some(Gear::Forward(1)),
            clutch_in: true,
            share: Some(share),
            brake,
            handbrake: false,
            pitch: 0.08,
        };
        let mut h = HillHold::default();
        // Never braked: nothing to keep. Braked, then let go: 2 s from there.
        assert!(!h.update(&hill(0.0, 0.0), t));
        assert!(h.update(&hill(0.5, 0.0), at(1000)));
        assert!(h.update(&hill(0.0, 0.0), at(2900)));
        assert!(!h.update(&hill(0.0, 0.0), at(3100)));
        // The clutch bites: let go at once, and it doesn't come back.
        assert!(h.update(&hill(0.5, 0.0), at(4000)));
        assert!(h.update(&hill(0.0, 0.05), at(4100)));
        assert!(!h.update(&hill(0.0, 0.12), at(4200)));
        assert!(!h.update(&hill(0.0, 0.0), at(4300)));
        // Not in neutral, on the flat, downhill, from the handbrake or with the pedal up; in
        // reverse with the nose down.
        let mut braked = |change: fn(&mut Hill)| {
            let (mut on, mut off) = (hill(0.5, 0.0), hill(0.0, 0.0));
            change(&mut on);
            change(&mut off);
            h.update(&on, at(5000));
            h.update(&off, at(5100))
        };
        assert!(braked(|_| {}));
        assert!(!braked(|h| h.gear = Some(Gear::Neutral)));
        assert!(!braked(|h| h.pitch = 0.01));
        assert!(!braked(|h| h.pitch = -0.08));
        assert!(!braked(|h| h.pitch = f32::NAN));
        assert!(!braked(|h| h.handbrake = true));
        assert!(!braked(|h| h.clutch_in = false));
        assert!(braked(|h| (h.gear, h.pitch) = (Some(Gear::Reverse), -0.08)));
    }

    #[test]
    fn a_car_out_of_gear_rolls_free_unless_held_or_stalled() {
        let d = |engaged, stalled, holding| super::Decision {
            selected: Some(1),
            target: 1,
            engaged,
            clutch_in: false,
            auto_clutch: false,
            stalled,
            stall: None,
            holding,
        };
        assert!(d(-1, false, false).rolls_free());
        assert!(!d(1, false, false).rolls_free());
        assert!(!d(-1, true, false).rolls_free() && !d(-1, false, true).rolls_free());
        // An engine off after a stall rolls in neutral or with the clutch in.
        let neutral = super::Decision {
            selected: None,
            ..d(-1, true, false)
        };
        let clutch = super::Decision {
            clutch_in: true,
            ..d(-1, true, false)
        };
        assert!(neutral.rolls_free() && clutch.rolls_free());
    }

    #[test]
    fn a_shift_sounds_once_as_the_gear_goes_in() {
        use super::{ShiftCue, ShiftCues};
        let mut cues = ShiftCues::default();
        let mut play = |shown: Option<i32>| cues.update(shown).map(|c| (c.up, c.gear));
        // The gear already in makes no sound.
        assert_eq!(play(Some(2)), None);
        assert_eq!(play(Some(2)), None);
        // A paddle: straight from gear to gear.
        assert_eq!(play(Some(3)), Some((true, 3)));
        assert_eq!(play(Some(3)), None);
        assert_eq!(play(Some(2)), Some((false, 2)));
        // The H-shifter: through neutral, one sound.
        assert_eq!(play(Some(-1)), None);
        assert_eq!(play(Some(3)), Some((true, 3)));
        assert_eq!(play(Some(-1)), None);
        assert_eq!(play(Some(2)), Some((false, 2)));
        // The same gear again, reverse, and out of it.
        assert_eq!(play(Some(-1)), None);
        assert_eq!(play(Some(2)), Some((true, 2)));
        assert_eq!(play(Some(0)), Some((false, 0)));
        assert_eq!(play(Some(1)), Some((true, 1)));
        // Off, or another car: starts over.
        assert_eq!(play(None), None);
        assert_eq!(play(Some(4)), None);
        // Starting in neutral, the first gear does sound.
        let mut cues = ShiftCues::default();
        assert_eq!(cues.update(Some(-1)), None);
        let first = ShiftCue {
            up: true,
            gear: 1,
            from_gear: false,
        };
        assert_eq!(cues.update(Some(1)), Some(first));
        assert_eq!(cues.update(Some(-1)), None);
        assert!(cues.update(Some(2)).is_some_and(|cue| cue.from_gear));
    }

    const MIN: [f32; 3] = [1.4, 7.8, 12.0];
    const HALF: [f32; 3] = [0.7, 3.9, 6.0];

    /// The Type-66 Avenger's gear table (2026-12-11).
    const AVENGER: GearBands = GearBands {
        min_speeds: &[0.0, 12.0, 21.0, 27.0, 32.0, 36.0, 39.0],
        max_speeds: &[14.0, 22.0, 28.0, 33.0, 37.0, 40.0, 44.5],
        min_rpms: &[4488.0, 4620.0, 4824.0, 5168.0, 5382.0, 5600.0, 5832.0],
        max_rpms: &[6600.0, 6600.0, 6700.0, 6800.0, 6900.0, 7000.0, 8100.0],
    };
    const AVENGER_RPM: (f32, f32) = (800.0, 8100.0);

    #[test]
    fn spinning_wheels_dont_stall_the_gear() {
        let stalls_at = [f32::NAN, 2.7, 6.0];
        let spins =
            |gear, rpm| super::spins_past_stall(gear, rpm, &stalls_at, &AVENGER, AVENGER_RPM);
        assert!(spins(3, 4425.0));
        // Gripping, the engine is at the road's speed, or held at idle by the game.
        for speed in [0.0, 3.0, 5.9] {
            let rpm = super::matched_rpm(3, speed, &AVENGER, AVENGER_RPM).unwrap();
            assert!(!spins(3, rpm), "{speed}");
        }
        let rpm = super::matched_rpm(2, 2.6, &AVENGER, AVENGER_RPM).unwrap();
        assert!(!spins(2, rpm) && spins(2, 6000.0));
        assert!(!spins(3, f32::NAN) && !spins(-1, 8000.0));
    }

    #[test]
    fn a_gear_stalls_near_idle_on_the_games_line() {
        let kmh = |strict, throttle| -> Vec<f32> {
            stall_speeds(7, &AVENGER, AVENGER_RPM, 0.5, strict, throttle)
                .iter()
                .map(|v| v * 3.6)
                .collect()
        };
        let near = |v: f32, want: f32| assert!((v - want).abs() < 0.6, "{v} {want}");
        let coasting = kmh(false, 0.0);
        // 2nd has no push, so its ratio's idle; 3rd a little before the game holds it at 21.5.
        near(coasting[1], 9.6);
        near(coasting[2], 26.5);
        near(coasting[3], 44.1);
        // High gears: never above half the gear's minimum speed.
        near(coasting[5], 64.8);
        near(coasting[6], 70.2);
        // Pulling away in 2nd works; 3rd still stalls until the game's idle hold.
        let throttle = kmh(false, 0.9);
        assert!(throttle[1].is_nan());
        near(throttle[2], 21.5);
        // Strict clutch: the full minimum speeds. A pedal not seen yet is released.
        near(kmh(true, 0.9)[2], 75.6);
        near(kmh(false, f32::NAN)[2], 26.5);
    }

    #[test]
    fn stall_speeds_without_engine_speeds_use_the_share() {
        let bands = GearBands {
            min_speeds: &[0.0, 12.0, f32::NAN],
            ..GearBands::default()
        };
        let speeds = stall_speeds(4, &bands, AVENGER_RPM, 0.5, false, 0.0);
        assert_eq!(speeds[1], 6.0);
        assert!(speeds[2].is_nan() && speeds[3].is_nan());
        // An unknown minimum speed never stalls, though the engine speeds are known.
        let bands = GearBands {
            min_speeds: &[0.0, f32::NAN],
            ..AVENGER
        };
        assert!(stall_speeds(2, &bands, AVENGER_RPM, 0.5, false, 0.0)[1].is_nan());
    }

    #[test]
    fn strict_stalls_below_the_gears_minimum_speed_in_2nd_and_up() {
        assert!(stalls(Some(2), false, 3.0, &MIN));
        assert!(stalls(Some(3), false, 10.0, &MIN));
        assert!(stalls(Some(3), false, -1.0, &MIN));
        assert!(!stalls(Some(3), false, 12.5, &MIN));
    }

    #[test]
    fn otherwise_stalls_below_half_the_minimum_speed() {
        // 3rd: minimum 12, stalls under 6.
        assert!(!stalls(Some(3), false, 10.0, &HALF));
        assert!(!stalls(Some(3), false, 6.5, &HALF));
        assert!(stalls(Some(3), false, 5.5, &HALF));
        assert!(stalls(Some(2), false, 3.0, &HALF));
        assert!(!stalls(Some(2), false, 4.0, &HALF));
    }

    #[test]
    fn first_reverse_neutral_clutch_and_unknown_never_stall() {
        assert!(!stalls(Some(1), false, 0.0, &HALF));
        assert!(!stalls(Some(0), false, 0.0, &HALF));
        assert!(!stalls(None, false, 0.0, &HALF));
        assert!(!stalls(Some(3), true, 0.0, &HALF));
        assert!(!stalls(Some(4), false, 0.0, &HALF));
        assert!(!stalls(Some(2), false, 0.0, &[1.4, f32::NAN]));
    }
}

#[cfg(test)]
mod paddle_tests {
    use super::over_rev_tests::guard;
    use super::{
        GearBands, LeverStart, REV_MATCH_MARGIN, Sequential, matched_rpm, over_revs, rev_error,
    };
    use crate::input::Gear;

    /// Press and release one paddle; returns the gear after the press.
    fn tap(s: &mut Sequential, up: bool, h: Option<Gear>, speed: f32) -> Gear {
        let gear = s.update(up, !up, h, 5, speed);
        s.update(false, false, h, 5, speed);
        gear
    }

    #[test]
    fn the_up_paddle_gives_no_first_gear_while_rolling_backward() {
        let mut s = Sequential::default();
        s.adopt(Gear::Reverse);
        // Out of reverse at any speed, but not on into 1st at 8 m/s backward.
        assert_eq!(tap(&mut s, true, None, -8.0), Gear::Neutral);
        assert_eq!(tap(&mut s, true, None, -8.0), Gear::Neutral);
        // Slowed to a crawl, or rolling forward: 1st.
        assert_eq!(tap(&mut s, true, None, -0.5), Gear::Forward(1));
        let mut s = Sequential::default();
        assert_eq!(tap(&mut s, true, None, 30.0), Gear::Forward(1));
        let mut s = Sequential::default();
        assert_eq!(tap(&mut s, true, None, f32::NAN), Gear::Forward(1));
    }

    #[test]
    fn the_gear_knows_whether_the_lever_set_it() {
        let mut s = Sequential::default();
        assert!(!s.from_lever());
        // The lever sets 3rd; a paddle then takes over, and the lever's next move sets it again.
        assert_eq!(
            tap(&mut s, true, Some(Gear::Forward(3)), 10.0),
            Gear::Forward(4)
        );
        assert!(!s.from_lever());
        s.update(false, false, Some(Gear::Forward(2)), 5, 10.0);
        assert!(s.from_lever());
        // The lever resting where it is doesn't set the gear again.
        tap(&mut s, false, Some(Gear::Forward(2)), 10.0);
        assert!(!s.from_lever());
        s.adopt(Gear::Forward(3));
        assert!(!s.from_lever());
    }

    #[test]
    fn paddles_step_through_the_gears() {
        let mut s = Sequential::default();
        assert_eq!(tap(&mut s, true, None, 0.0), Gear::Forward(1));
        assert_eq!(tap(&mut s, true, None, 5.0), Gear::Forward(2));
        // Held: one shift per press, not per tick.
        assert_eq!(s.update(true, false, None, 5, 5.0), Gear::Forward(3));
        assert_eq!(s.update(true, false, None, 5, 5.0), Gear::Forward(3));
        s.update(false, false, None, 5, 5.0);
        for _ in 0..5 {
            tap(&mut s, true, None, 20.0);
        }
        // The top gear stays.
        assert_eq!(s.update(false, false, None, 5, 20.0), Gear::Forward(5));
        for _ in 0..4 {
            tap(&mut s, false, None, 5.0);
        }
        // Out of 1st into neutral only near a stop, or with the clutch pedal pressed.
        assert_eq!(tap(&mut s, false, None, 18.0), Gear::Forward(1));
        assert_eq!(tap(&mut s, false, None, 5.0), Gear::Forward(1));
        assert_eq!(tap(&mut s, false, None, 3.0), Gear::Neutral);
        s.adopt(Gear::Forward(1));
        s.clutch(true);
        assert_eq!(tap(&mut s, false, None, 18.0), Gear::Neutral);
    }

    #[test]
    fn reverse_only_near_a_stop() {
        let mut s = Sequential::default();
        assert_eq!(tap(&mut s, false, None, 3.0), Gear::Neutral);
        assert_eq!(tap(&mut s, false, None, 0.2), Gear::Reverse);
        // Down from R does nothing; up to N at any speed (R creeps on its own).
        assert_eq!(tap(&mut s, false, None, 0.0), Gear::Reverse);
        assert_eq!(tap(&mut s, true, None, -2.0), Gear::Neutral);
    }

    #[test]
    fn the_h_shifter_sets_the_gear_when_it_moves() {
        let mut s = Sequential::default();
        let third = Some(Gear::Forward(3));
        assert_eq!(s.update(false, false, third, 5, 10.0), Gear::Forward(3));
        // A paddle goes on from the H-shifter's gear, though the lever still sits in 3rd.
        assert_eq!(tap(&mut s, true, third, 10.0), Gear::Forward(4));
        // Moving the lever to neutral is a change: neutral.
        let n = Some(Gear::Neutral);
        assert_eq!(s.update(false, false, n, 5, 10.0), Gear::Neutral);
        assert_eq!(tap(&mut s, true, n, 10.0), Gear::Forward(1));
    }

    #[test]
    fn a_gear_that_would_over_rev_is_refused() {
        let max = [12.0, 22.0, 33.0, 45.0];
        // 1st (top 12 m/s) at 24 m/s; fine at 14.
        assert!(over_revs(1, 24.4, &guard(&max), false));
        assert!(!over_revs(1, 14.0, &guard(&max), false));
        assert!(over_revs(2, -30.0, &guard(&max), false));
        // Never the top gear, reverse, neutral or an unknown gear.
        assert!(!over_revs(4, 80.0, &guard(&max), false));
        assert!(!over_revs(0, 80.0, &guard(&max), false));
        assert!(!over_revs(-1, 80.0, &guard(&max), false));
        assert!(!over_revs(2, 80.0, &guard(&[12.0, f32::NAN]), false));
        assert!(!over_revs(3, 80.0, &guard(&[12.0]), false));
        // A downshift is refused sooner: 2nd (top 22 m/s) at 25 m/s.
        assert!(over_revs(2, 25.0, &guard(&max), true) && !over_revs(2, 25.0, &guard(&max), false));
        assert!(!over_revs(2, 21.0, &guard(&max), true));
        assert!(over_revs(2, 22.0, &guard(&max), true));
    }

    #[test]
    fn held_paddles_dont_shift_after_a_menu() {
        let mut s = Sequential::default();
        s.adopt(Gear::Forward(3));
        // In the menu the paddles are only noted; still held on leaving, no shift.
        assert_eq!(s.hold(true, false), Gear::Forward(3));
        assert_eq!(s.update(true, false, None, 5, 20.0), Gear::Forward(3));
        assert_eq!(s.gear(), Gear::Forward(3));
        // Released and pressed again: a shift.
        s.update(false, false, None, 5, 20.0);
        assert_eq!(s.update(true, false, None, 5, 20.0), Gear::Forward(4));
    }

    #[test]
    fn a_paddle_held_across_a_restart_doesnt_shift() {
        let mut s = Sequential::default();
        assert_eq!(s.update(false, true, None, 5, 0.0), Gear::Reverse);
        s.restart();
        assert_eq!(s.update(false, true, None, 5, 0.0), Gear::Neutral);
        // Released and pressed again: a shift.
        s.update(false, false, None, 5, 0.0);
        assert_eq!(s.update(false, true, None, 5, 0.0), Gear::Reverse);
    }

    #[test]
    fn the_games_gear_is_kept_when_the_manual_gearbox_comes_on() {
        // Wherever the lever rests (neutral or 5th), 3rd stays and the paddles go on from it.
        for rest in [Gear::Neutral, Gear::Forward(5)] {
            let (mut s, mut l) = (Sequential::default(), LeverStart::default());
            s.adopt(Gear::Forward(3));
            let h = l.update(rest);
            assert_eq!(s.update(false, false, h, 5, 20.0), Gear::Forward(3));
            assert_eq!(tap(&mut s, true, h, 20.0), Gear::Forward(4));
            // Moving the lever sets the gear.
            let h = l.update(Gear::Forward(2));
            assert_eq!(s.update(false, false, h, 5, 20.0), Gear::Forward(2));
        }
    }

    #[test]
    fn the_lever_is_ignored_in_a_new_car_until_it_moves() {
        let mut l = LeverStart::default();
        // Entering a car with the lever resting in 3rd: ignored (neutral).
        assert_eq!(l.update(Gear::Forward(3)), None);
        assert_eq!(l.update(Gear::Forward(3)), None);
        // Moved to 2nd: 2nd, and from then on the lever counts, 3rd included.
        assert_eq!(l.update(Gear::Forward(2)), Some(Gear::Forward(2)));
        assert_eq!(l.update(Gear::Forward(3)), Some(Gear::Forward(3)));
        // The next car: ignored again where it rests, also when that's neutral.
        l.reset();
        assert_eq!(l.update(Gear::Forward(3)), None);
        l.reset();
        assert_eq!(l.update(Gear::Neutral), None);
        assert_eq!(l.update(Gear::Forward(1)), Some(Gear::Forward(1)));
    }

    #[test]
    fn the_matched_engine_speed_follows_the_road_speed() {
        const TOP: [f32; 3] = [15.0, 30.0, 45.0];
        const RPM: [f32; 3] = [8000.0, 8000.0, f32::NAN];
        let range = (1000.0, 9000.0);
        // 2nd at half its top speed: half its top engine speed.
        fn bands(max_speeds: &[f32]) -> GearBands<'_> {
            GearBands {
                max_speeds,
                max_rpms: &RPM,
                ..GearBands::default()
            }
        }
        assert_eq!(matched_rpm(2, 15.0, &bands(&TOP), range), Some(4000.0));
        // Backward counts the same; under idle is idle; over the top is the engine's maximum.
        assert_eq!(matched_rpm(2, -15.0, &bands(&TOP), range), Some(4000.0));
        assert_eq!(matched_rpm(2, 1.0, &bands(&TOP), range), Some(1000.0));
        assert_eq!(matched_rpm(1, 30.0, &bands(&TOP), range), Some(9000.0));
        // No top engine speed for the gear: the engine's maximum.
        assert_eq!(matched_rpm(3, 22.5, &bands(&TOP), range), Some(4500.0));
        // Reverse, neutral and unknown gears have none.
        assert_eq!(matched_rpm(0, 5.0, &bands(&TOP), range), None);
        assert_eq!(matched_rpm(-1, 5.0, &bands(&TOP), range), None);
        assert_eq!(matched_rpm(4, 5.0, &bands(&TOP), range), None);
        assert_eq!(matched_rpm(2, 5.0, &bands(&[15.0, f32::NAN]), range), None);
        // With the gear's low end: a line from (10 m/s, 3000) to (30 m/s, 8000), carried on
        // past both ends and kept within the engine's range.
        let banded = GearBands {
            min_speeds: &[0.0, 10.0],
            max_speeds: &TOP,
            min_rpms: &[1000.0, 3000.0],
            max_rpms: &RPM,
        };
        assert_eq!(matched_rpm(2, 10.0, &banded, range), Some(3000.0));
        assert_eq!(matched_rpm(2, 20.0, &banded, range), Some(5500.0));
        assert_eq!(matched_rpm(2, 6.0, &banded, range), Some(2000.0));
        assert_eq!(matched_rpm(2, 0.0, &banded, range), Some(1000.0));
        assert_eq!(matched_rpm(2, 40.0, &banded, range), Some(9000.0));
        // 1st's band starts at a standstill: from 0 RPM there, whatever its low engine speed.
        assert_eq!(matched_rpm(1, 7.5, &banded, range), Some(4000.0));
        // A low end that isn't below the top is ignored.
        let bad = GearBands {
            min_speeds: &[0.0, 30.0],
            ..banded
        };
        assert_eq!(matched_rpm(2, 15.0, &bad, range), Some(4000.0));
        // Over by more than 5% of the range (400 here).
        assert!(rev_error(8500.0, 4000.0, range) > REV_MATCH_MARGIN);
        assert!(rev_error(4300.0, 4000.0, range) < REV_MATCH_MARGIN);
        assert!(rev_error(3500.0, 4000.0, range) < -REV_MATCH_MARGIN);
        // Unknown is NaN: neither over nor under in a comparison.
        assert!(rev_error(f32::NAN, 4000.0, range).is_nan());
    }
}

#[cfg(test)]
mod pedal_tests {
    use super::{clutch_assist, holds, route_pedals, stop_stalls};

    #[test]
    fn clutch_assists_fire_on_brake_and_handbrake() {
        let assist = |brake, handbrake, speed, stall| {
            clutch_assist(&mut false, brake, 0.0, handbrake, speed, stall)
        };
        // Hard braking anywhere.
        assert!(assist(0.7, false, 30.0, None));
        // Lighter braking or the handbrake only near a stop.
        assert!(assist(0.2, false, 3.0, None));
        assert!(assist(0.0, true, 3.0, None));
        assert!(!assist(0.2, false, 5.0, None));
        assert!(!assist(0.0, true, 5.0, None));
        assert!(!assist(0.0, false, 0.0, None));
        // A high gear: from its stall speed (15 m/s here), not under a low gear's.
        assert!(assist(0.2, false, 14.0, Some(15.0)));
        assert!(!assist(0.2, false, 14.0, Some(2.0)));
        assert!(assist(0.2, false, 3.0, Some(f32::NAN)));
    }

    #[test]
    fn braked_under_the_gears_stall_speed_the_clutch_stays_open_until_the_throttle() {
        let mut latched = false;
        let mut assist = |brake, throttle, speed| {
            clutch_assist(&mut latched, brake, throttle, false, speed, Some(20.0))
        };
        // Braking hard in 7th (stalls under 20 m/s) down to 8 m/s, then off the brake.
        assert!(assist(0.7, 0.0, 46.0));
        assert!(assist(0.7, 0.0, 8.0));
        assert!(assist(0.0, 0.0, 6.0));
        assert!(assist(0.0, 0.0, 3.0));
        // The throttle takes the gear back.
        assert!(!assist(0.0, 0.4, 3.0));
        // A light brake under the stall speed opens it, and it stays open off the brake.
        assert!(assist(0.2, 0.0, 15.0));
        assert!(assist(0.0, 0.0, 15.0));
        // Let go over the stall speed, the gear comes back.
        assert!(assist(0.7, 0.0, 40.0));
        assert!(!assist(0.0, 0.0, 30.0));
        // Never braked: coasting under the stall speed doesn't open it by itself.
        let mut fresh = false;
        assert!(!clutch_assist(&mut fresh, 0.0, 0.0, false, 6.0, Some(20.0)));
    }

    #[test]
    fn a_hard_brake_keeps_the_clutch_open_until_the_brake_is_released() {
        let mut latched = false;
        let mut assist = |brake| clutch_assist(&mut latched, brake, 0.0, false, 30.0, None);
        assert!(!assist(0.5));
        assert!(assist(0.7));
        // Easing off across the threshold and back doesn't flip the gear in and out.
        assert!(assist(0.55));
        assert!(assist(0.65));
        assert!(assist(0.2));
        // Released: the gear comes back, and a light brake alone doesn't open it again.
        assert!(!assist(0.05));
        assert!(!assist(0.5));
        assert!(assist(0.7));
        assert!(!assist(f32::NAN));
    }

    #[test]
    fn the_blip_ends_early_enough_for_the_engines_run_on() {
        use super::{blip_throttle, engine_off_the_gears_speed};
        // Engine flat: full until it is within 10% under, none from there, over, or unknown.
        assert_eq!(blip_throttle(-0.6, 0.0), 1.0);
        assert_eq!(blip_throttle(-0.25, 0.0), 1.0);
        // Near and flat: a nudge, smaller the nearer.
        assert!((blip_throttle(-0.15, 0.0) - 0.65).abs() < 1e-4);
        assert!((blip_throttle(-0.11, 0.0) - 0.37).abs() < 1e-4);
        assert_eq!(blip_throttle(-0.09, 0.0), 0.0);
        // Falling: judged where it is heading. 6 under and falling 0.7 ranges a second is
        // 13 under.
        assert!((blip_throttle(-0.06, -0.7) - 0.51).abs() < 1e-4);
        assert!(engine_off_the_gears_speed(-0.06, -0.7));
        assert!(!engine_off_the_gears_speed(-0.06, 0.0));
        // Rising and near: the run-on does the rest.
        assert_eq!(blip_throttle(-0.15, 1.0), 0.0);
        assert_eq!(blip_throttle(0.3, 0.0), 0.0);
        assert_eq!(blip_throttle(f32::NAN, 0.0), 0.0);
        // Climbing at 2.5 ranges a second it will gain 25 points: the blip ends 45 under.
        assert_eq!(blip_throttle(-0.80, 2.5), 1.0);
        assert_eq!(blip_throttle(-0.40, 2.5), 0.0);
        // A falling engine or a bad rate counts as steady.
        assert_eq!(blip_throttle(-0.6, -3.0), 1.0);
        assert_eq!(blip_throttle(-0.6, f32::NAN), 1.0);
        // The gear goes in a little under its speed, and earlier while the engine climbs.
        assert!(!engine_off_the_gears_speed(-0.08, 0.0));
        assert!(!engine_off_the_gears_speed(0.04, 0.0));
        assert!(engine_off_the_gears_speed(-0.2, 0.0));
        assert!(!engine_off_the_gears_speed(-0.2, 2.5));
        assert!(engine_off_the_gears_speed(-0.3, 2.5));
        // At most 120 ms up to 20 points short, 250 ms from 60 short.
        assert_eq!(super::blip_wait_ms(0.15), 120);
        assert_eq!(super::blip_wait_ms(0.40), 185);
        assert_eq!(super::blip_wait_ms(0.9), 250);
        assert_eq!(super::blip_wait_ms(f32::NAN), 0);
        // Over the gear's speed, or unknown: it waits (briefly) either way.
        assert!(engine_off_the_gears_speed(0.1, 0.0));
        assert!(engine_off_the_gears_speed(f32::NAN, 0.0));
    }

    #[test]
    fn a_gear_coming_in_waits_per_gear_and_side_within_a_limit() {
        use super::SeatWait;
        use std::time::{Duration, Instant};
        let ms = |n| Duration::from_millis(n);
        let t = Instant::now();
        // Under: the blip's wait (120 ms up to 20 points short).
        let mut s = SeatWait::default();
        assert!(s.update(3, -0.15, 0.0, t));
        assert!(s.update(3, -0.15, 0.0, t + ms(110)));
        assert!(!s.update(3, -0.15, 0.0, t + ms(130)));
        // A blip that overshoots, throttle closed: only the short wait, not the fall's.
        let mut s = SeatWait::default();
        assert!(s.update(3, -0.4, 0.0, t));
        assert!(s.update(3, 0.08, 0.0, t + ms(100)));
        assert!(s.update(3, 0.08, 0.0, t + ms(170)));
        assert!(!s.update(3, 0.08, 0.0, t + ms(190)));
        // Over from the start, throttle closed (a hard stop): the fall's wait; with the
        // throttle held, the short one.
        let mut s = SeatWait::default();
        assert!(s.update(3, 0.2, 0.0, t));
        assert!(s.update(3, 0.2, 0.0, t + ms(450)));
        assert!(!s.update(3, 0.2, 0.0, t + ms(510)));
        let mut s = SeatWait::default();
        assert!(s.update(3, 0.2, 0.5, t));
        assert!(!s.update(3, 0.2, 0.5, t + ms(90)));
        // Falling past the gear's speed: a new wait for the blip, within the limit of 750 ms.
        let mut s = SeatWait::default();
        assert!(s.update(3, 0.2, 0.0, t));
        assert!(s.update(3, -0.5, 0.0, t + ms(400)));
        assert!(s.update(3, -0.5, 0.0, t + ms(600)));
        assert!(!s.update(3, -0.5, 0.0, t + ms(760)));
        // Back and forth across the gear's speed doesn't wait past the limit.
        let mut s = SeatWait::default();
        for (i, e) in [-0.5, 0.2, -0.5, 0.2, -0.5].iter().enumerate() {
            let at = t + ms(150 * i as u64);
            assert!(s.update(3, *e, 0.0, at));
        }
        assert!(!s.update(3, 0.2, 0.0, t + ms(760)));
        // Another gear starts afresh: 2nd doesn't get what is left of 3rd's wait.
        let mut s = SeatWait::default();
        assert!(s.update(3, -0.15, 0.0, t));
        assert!(s.update(2, -0.5, 0.0, t + ms(100)));
        assert!(s.update(2, -0.5, 0.0, t + ms(300)));
        assert!(!s.update(2, -0.5, 0.0, t + ms(360)));
        // Unknown engine speed: the short wait.
        let mut s = SeatWait::default();
        assert!(s.update(3, f32::NAN, 0.0, t));
        assert!(!s.update(3, f32::NAN, 0.0, t + ms(90)));
    }

    #[test]
    fn a_hard_brake_with_the_throttle_held_keeps_the_gear() {
        let mut latched = false;
        // Left-foot braking, or the brake pressed during a shift: not a clutch.
        assert!(!clutch_assist(&mut latched, 0.8, 0.5, false, 30.0, None));
        // Off the throttle it opens, and stays open if the throttle comes back on the brake.
        assert!(clutch_assist(&mut latched, 0.8, 0.0, false, 30.0, None));
        assert!(clutch_assist(&mut latched, 0.8, 0.5, false, 30.0, None));
        assert!(!clutch_assist(&mut latched, 0.0, 0.5, false, 30.0, None));
        // Near a stop the brake opens it whatever the throttle.
        assert!(clutch_assist(&mut latched, 0.3, 0.5, false, 2.0, None));
    }

    #[test]
    fn strict_stop_stall_uses_the_gears_speed_and_spares_the_throttle() {
        const MIN: [f32; 3] = [1.4, 5.0, 12.0];
        let stop = |gear, braking, throttle, speed| {
            stop_stalls(Some(gear), false, braking, throttle, speed, &MIN)
        };
        // 1st: under its minimum (1.4), not at 3 m/s creeping in traffic.
        assert!(stop(1, true, 0.0, 1.0));
        assert!(!stop(1, true, 0.0, 3.0));
        // R has no minimum: the floor (1 m/s).
        assert!(stop(0, true, 0.0, 0.5));
        assert!(!stop(0, true, 0.0, 1.5));
        // 2nd: under its minimum.
        assert!(stop(2, true, 0.0, 4.0));
        // Not without the brake, with the throttle (hill start) or with the clutch in.
        assert!(!stop(1, false, 0.0, 0.0));
        assert!(!stop(1, true, 0.4, 0.0));
        assert!(stop(1, true, f32::NAN, 0.0));
        assert!(!stop_stalls(Some(1), true, true, 0.0, 0.0, &MIN));
        assert!(!stop_stalls(None, false, true, 0.0, 0.0, &MIN));
    }

    #[test]
    fn hold_starts_slow_and_stays_until_released() {
        // Starts under 0.3 m/s with the gear out and the brake on.
        assert!(holds(false, -1, true, 0.2));
        assert!(!holds(false, -1, true, 0.5));
        // Once held, the car creeping at 0.3 doesn't end it (that flipped the gear).
        assert!(holds(true, -1, true, 0.5));
        // Released, engaged or moving: it ends.
        assert!(!holds(true, -1, false, 0.0));
        assert!(!holds(true, 1, true, 0.0));
        assert!(!holds(true, -1, true, 1.5));
    }

    #[test]
    fn pedals_follow_gear_and_direction() {
        // Forward gear, rolling forward: throttle accelerates, brake decelerates.
        use super::throttle_brakes;
        assert!(throttle_brakes(true, false, -3.5) && throttle_brakes(true, true, 3.5));
        assert!(!throttle_brakes(false, false, -3.5));
        assert!(!throttle_brakes(true, false, 3.5) && !throttle_brakes(true, false, 0.0));
        // Held by the game's brake on a slope, just under a standstill: still the engine's.
        assert!(throttle_brakes(true, false, -0.023));
        assert_eq!(route_pedals(0.5, 0.3, false, 5.0), (0.5, 0.3));
        // Rolling back in neutral or a forward gear: the brake is accelerate.
        assert_eq!(route_pedals(0.0, 0.8, false, -1.0), (0.8, 0.0));
        // R, rolling back: throttle drives backward, brake brakes.
        assert_eq!(route_pedals(0.6, 0.2, true, -2.0), (0.2, 0.6));
        // Stopped: the brake sends nothing (decelerate there drives backward), in R too.
        assert_eq!(route_pedals(0.0, 0.9, false, 0.01), (0.0, 0.0));
        assert_eq!(route_pedals(0.0, 0.08, true, 0.0), (0.0, 0.0));
        // Still rolling: the brake keeps braking, also during a hold (else it rolled away).
        assert_eq!(route_pedals(0.0, 0.9, false, 0.5), (0.0, 0.9));
        assert_eq!(route_pedals(0.0, 0.9, false, -0.5), (0.9, 0.0));
    }
}

#[cfg(test)]
mod high_gear_tests {
    use super::{FreeRev, GearSpeeds, HighGears};
    use crate::input::Gear;

    // An 8-speed car: 1st up to 15 m/s, 7th from 30 (stalls under 15 at half), 8th from 35.
    const MIN: [f32; 8] = [0.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0];
    const MAX: [f32; 8] = [15.0, 22.0, 30.0, 38.0, 46.0, 55.0, 65.0, 80.0];

    fn speeds() -> GearSpeeds<'static> {
        GearSpeeds {
            min: &MIN,
            max: &MAX,
            stall_share: 0.5,
        }
    }

    /// Position `p` at `speed`, coming from gear `last`, on the 8-speed.
    fn shift(h: &mut HighGears, p: Gear, last: i32, speed: f32) -> Gear {
        h.update(p, 8, last, speed, &speeds())
    }

    #[test]
    fn six_seven_eight_in_order() {
        let mut h = HighGears::default();
        assert_eq!(shift(&mut h, Gear::Forward(1), 6, 40.0), Gear::Forward(7));
        // Held while the lever stays, even as the car slows into 1st's band.
        assert_eq!(shift(&mut h, Gear::Forward(1), 7, 10.0), Gear::Forward(7));
        // Through neutral (the last gear stays 7th) into "2": 8th.
        assert_eq!(shift(&mut h, Gear::Neutral, 7, 40.0), Gear::Neutral);
        assert_eq!(shift(&mut h, Gear::Forward(2), 7, 40.0), Gear::Forward(8));
        // Down from 8th: "1" is 7th again.
        assert_eq!(shift(&mut h, Gear::Forward(1), 8, 40.0), Gear::Forward(7));
    }

    #[test]
    fn free_rev_follows_the_throttle_between_idle_and_the_limiter() {
        let range = (800.0, 8000.0);
        let mut f = FreeRev::default();
        assert_eq!(f.update(false, 5000.0, 1.0, range, 0.01), None);
        assert_eq!(f.update(true, f32::NAN, 1.0, range, 0.01), None);
        let mut rpm = 0.0;
        for _ in 0..200 {
            rpm = f.update(true, 3000.0, 1.0, range, 0.01).unwrap();
        }
        assert!(rpm > 7900.0 && rpm <= 8000.0, "{rpm}");
        let first_down = f.update(true, 3000.0, 0.0, range, 0.01).unwrap();
        assert!(first_down < rpm);
        for _ in 0..600 {
            rpm = f.update(true, 3000.0, 0.0, range, 0.01).unwrap();
        }
        assert!((800.0..850.0).contains(&rpm), "{rpm}");
        // Out and in again starts from the engine's speed then.
        f.update(false, 0.0, 0.0, range, 0.01);
        let again = f.update(true, 4000.0, 0.0, range, 0.01).unwrap();
        assert!(again > 3900.0 && again < 4000.0, "{again}");
    }

    #[test]
    fn clutch_share_runs_from_open_to_closed_around_the_bite_point() {
        use super::clutch_share;
        assert_eq!(clutch_share(1.0, 0.5), 0.0);
        assert!(clutch_share(0.7, 0.5) < 1e-6);
        assert!((clutch_share(0.5, 0.5) - 0.5).abs() < 1e-6);
        assert!((clutch_share(0.4, 0.5) - 0.75).abs() < 1e-6);
        assert!(clutch_share(0.3, 0.5) > 1.0 - 1e-6);
        assert_eq!(clutch_share(0.0, 0.5), 1.0);
        assert_eq!(clutch_share(f32::NAN, 0.5), 1.0);
        // Wherever the bite point is set, up is closed and down is open.
        for bite in [0.05, 0.1, 0.9, 0.95] {
            assert_eq!(
                (clutch_share(0.0, bite), clutch_share(1.0, bite)),
                (1.0, 0.0)
            );
        }
    }

    #[test]
    fn no_skipping_into_the_high_gears() {
        // 5th to "1" is 1st, not 7th; 6th to "2" is 2nd, not 8th.
        let mut h = HighGears::default();
        assert_eq!(shift(&mut h, Gear::Forward(1), 5, 40.0), Gear::Forward(1));
        let mut h = HighGears::default();
        assert_eq!(shift(&mut h, Gear::Forward(2), 6, 40.0), Gear::Forward(2));
    }

    #[test]
    fn literal_gear_when_it_fits_or_no_high_gear() {
        // 1st fits a crawl.
        let mut h = HighGears::default();
        assert_eq!(shift(&mut h, Gear::Forward(1), 6, 3.0), Gear::Forward(1));
        // A six-speed car never maps.
        let mut h = HighGears::default();
        assert_eq!(
            h.update(Gear::Forward(1), 6, 6, 40.0, &speeds()),
            Gear::Forward(1)
        );
        // 3rd's high gear (9th) doesn't exist on an 8-speed.
        let mut h = HighGears::default();
        assert_eq!(shift(&mut h, Gear::Forward(3), 8, 50.0), Gear::Forward(3));
    }

    #[test]
    fn literal_gear_when_neither_fits_or_speeds_unknown() {
        // At 20 m/s 1st is over its 15 m/s top. 7th fits from half its 30 m/s minimum
        // (the default stall share), but with strict clutch it needs all 30: neither fits.
        let mut h = HighGears::default();
        assert_eq!(shift(&mut h, Gear::Forward(1), 6, 20.0), Gear::Forward(7));
        let strict = GearSpeeds {
            stall_share: 1.0,
            ..speeds()
        };
        let mut h = HighGears::default();
        assert_eq!(
            h.update(Gear::Forward(1), 8, 6, 20.0, &strict),
            Gear::Forward(1)
        );
        let unknown = GearSpeeds {
            min: &[],
            max: &[],
            stall_share: 0.5,
        };
        let mut h = HighGears::default();
        assert_eq!(
            h.update(Gear::Forward(1), 8, 6, 40.0, &unknown),
            Gear::Forward(1)
        );
    }

    #[test]
    fn slow_first_after_neutral_and_reverse() {
        let mut h = HighGears::default();
        assert_eq!(shift(&mut h, Gear::Forward(1), 6, 40.0), Gear::Forward(7));
        assert_eq!(shift(&mut h, Gear::Neutral, 7, 5.0), Gear::Neutral);
        // From 7th but slow: 1st fits, so 1st.
        assert_eq!(shift(&mut h, Gear::Forward(1), 7, 5.0), Gear::Forward(1));
        assert_eq!(shift(&mut h, Gear::Reverse, 1, 0.0), Gear::Reverse);
    }
}

#[cfg(test)]
mod shifter_tests {
    use super::over_rev_tests::{guard, no_guard};
    use super::{
        ClutchPedal, ClutchToShift, GearBands, HIGH_GEAR_SETTLE, Lever, SHIFT_LIFT, SettledGear,
        ShiftLift, downshift_waits, refuses_over_rev, revs_fit,
    };
    use crate::input::Gear;
    use std::time::{Duration, Instant};

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn the_clutch_pedal_is_in_at_the_bite_point_and_out_a_little_below() {
        let mut c = ClutchPedal::default();
        assert!(!c.update(0.49, 0.5));
        assert!(c.update(0.5, 0.5));
        // Hovering just under the bite point keeps it in.
        assert!(c.update(0.45, 0.5));
        assert!(!c.update(0.41, 0.5));
        // Not seen yet: released.
        assert!(c.update(0.9, 0.5));
        assert!(!c.update(f32::NAN, 0.5));
        // A very low bite point can still be released: out under half of it.
        assert!(c.update(0.05, 0.05));
        assert!(c.update(0.03, 0.05));
        assert!(!c.update(0.02, 0.05));
    }

    #[test]
    fn the_lever_takes_a_gear_once_it_holds_and_neutral_at_once() {
        let t = Instant::now();
        let mut l = Lever::default();
        // The first reading is taken as it is.
        assert_eq!(l.update(Gear::Forward(2), t), Gear::Forward(2));
        // Out of the gate: neutral at once.
        assert_eq!(l.update(Gear::Neutral, t + 10 * MS), Gear::Neutral);
        // A gear waits until it has held.
        assert_eq!(l.update(Gear::Forward(3), t + 20 * MS), Gear::Neutral);
        assert_eq!(l.update(Gear::Forward(3), t + 50 * MS), Gear::Neutral);
        assert_eq!(l.update(Gear::Forward(3), t + 60 * MS), Gear::Forward(3));
        // A gate brushed for a moment isn't a gear, and leaving it is neutral again.
        assert_eq!(l.update(Gear::Neutral, t + 70 * MS), Gear::Neutral);
        assert_eq!(l.update(Gear::Forward(4), t + 80 * MS), Gear::Neutral);
        assert_eq!(l.update(Gear::Neutral, t + 90 * MS), Gear::Neutral);
    }

    #[test]
    fn revs_fit_within_a_few_percent_of_the_gears_speed() {
        let (max, rpms, range) = ([12.0, 22.0, 30.0, 40.0], [f32::NAN; 4], (800.0, 7000.0));
        let bands = GearBands {
            max_speeds: &max,
            max_rpms: &rpms,
            ..GearBands::default()
        };
        let fit = |gear, rpm, speed| revs_fit(gear, rpm, speed, &bands, range);
        // 3rd at 15 m/s needs 3500 RPM.
        assert!(fit(Gear::Forward(3), 3600.0, 15.0));
        assert!(fit(Gear::Forward(3), 3350.0, 15.0));
        assert!(!fit(Gear::Forward(3), 4000.0, 15.0));
        assert!(!fit(Gear::Forward(3), f32::NAN, 15.0));
        // Never neutral or reverse, nor under the rev-match speed or below idle.
        assert!(!fit(Gear::Neutral, 3500.0, 15.0));
        assert!(!fit(Gear::Reverse, 800.0, 2.0));
        assert!(!fit(Gear::Forward(1), 800.0, 2.0));
        assert!(!fit(Gear::Forward(4), 800.0, 4.0));
        // Faster than 1st's top speed: the matched speed clamps to the limiter, not a fit.
        assert!(!fit(Gear::Forward(1), 7000.0, 20.0));
    }

    #[test]
    fn a_gear_without_the_clutch_is_blocked_until_the_clutch_or_neutral() {
        let t = Instant::now();
        let (n, third) = (Gear::Neutral, Gear::Forward(3));
        let mut c = ClutchToShift::default();
        assert!(!c.update(n, false, false, true, false, true, t));
        // Into 3rd without the clutch: blocked; the buzz starts after 200 ms.
        assert!(c.update(third, false, false, true, false, true, t + 10 * MS));
        assert!(!c.grinding(t + 100 * MS));
        assert!(c.update(third, false, false, true, false, true, t + 220 * MS));
        assert!(c.grinding(t + 300 * MS) && !c.grinding(t + 600 * MS));
        // The clutch lets it in, and it stays in after the pedal comes out.
        assert!(!c.update(third, true, false, true, false, true, t + 700 * MS));
        assert!(!c.update(third, false, false, true, false, true, t + 800 * MS));
        // A quick dip before the lever arrives counts.
        assert!(!c.update(n, false, false, true, false, true, t + 900 * MS));
        assert!(!c.update(
            Gear::Forward(4),
            false,
            false,
            true,
            false,
            true,
            t + 1000 * MS
        ));
        // Later than that it doesn't; neutral, a paddle or the setting off end the block.
        assert!(!c.update(n, false, false, true, false, true, t + 2000 * MS));
        assert!(c.update(third, false, false, true, false, true, t + 2010 * MS));
        assert!(!c.update(third, false, false, true, true, true, t + 2020 * MS));
        assert!(!c.update(n, false, false, true, false, true, t + 2030 * MS));
        assert!(c.update(third, false, false, true, false, true, t + 3000 * MS));
        assert!(!c.update(third, false, false, false, false, true, t + 3010 * MS));
        // Revs that fit let the gear in without the clutch.
        assert!(!c.update(n, false, false, true, false, true, t + 4000 * MS));
        assert!(!c.update(third, false, true, true, false, true, t + 4010 * MS));
        // Another car: the lever resting in a gear there isn't a move.
        c.reset();
        assert!(!c.update(third, false, false, true, false, true, t + 5000 * MS));
    }

    #[test]
    fn only_a_gear_that_stayed_in_is_the_last_gear() {
        let t = Instant::now();
        let mut g = SettledGear::default();
        assert_eq!(g.update(0, t), 0);
        // 6th engages: not the last gear until it has stayed in.
        assert_eq!(g.update(6, t + 10 * MS), 0);
        assert_eq!(g.update(6, t + 10 * MS + HIGH_GEAR_SETTLE), 6);
        // 4th brushed on the way: 6th stays the last gear.
        let later = t + Duration::from_secs(2);
        assert_eq!(g.update(4, later), 6);
        assert_eq!(g.update(4, later + 100 * MS), 6);
        assert_eq!(g.update(4, later + HIGH_GEAR_SETTLE), 4);
    }

    #[test]
    fn the_throttle_lifts_between_gears_without_the_clutch() {
        let t = Instant::now();
        let mut l = ShiftLift::default();
        assert!(!l.update(Some(2), false, 1.0, 20.0, t));
        // The lever leaves 2nd with the throttle held: lifted until 3rd is selected.
        assert!(l.update(None, false, 1.0, 20.0, t + 10 * MS));
        assert!(l.update(None, false, 1.0, 20.0, t + 200 * MS));
        assert!(!l.update(Some(3), false, 1.0, 20.0, t + 300 * MS));
        // Sitting in neutral: the throttle comes back after the longest lift.
        assert!(l.update(None, false, 1.0, 20.0, t + 400 * MS));
        assert!(!l.update(None, false, 1.0, 20.0, t + 400 * MS + SHIFT_LIFT));
        // With the clutch pedal the throttle is the driver's; near a stop too; and leaving
        // reverse isn't a shift between forward gears.
        assert!(!l.update(Some(3), false, 1.0, 20.0, t + 2000 * MS));
        assert!(!l.update(None, true, 1.0, 20.0, t + 2010 * MS));
        assert!(!l.update(None, false, 1.0, 20.0, t + 2020 * MS));
        assert!(!l.update(Some(1), false, 1.0, 1.0, t + 3000 * MS));
        assert!(!l.update(None, false, 1.0, 1.0, t + 3010 * MS));
        assert!(!l.update(Some(0), false, 1.0, 5.0, t + 4000 * MS));
        assert!(!l.update(None, false, 1.0, 5.0, t + 4010 * MS));
        // A downshift blip: out of gear off the throttle, then a fresh press. Never cut.
        assert!(!l.update(Some(4), false, 0.0, 20.0, t + 5000 * MS));
        assert!(!l.update(None, false, 0.0, 20.0, t + 5010 * MS));
        assert!(!l.update(None, false, 0.6, 20.0, t + 5100 * MS));
        // Letting go of the throttle during a lift ends it; pressing again isn't cut.
        assert!(!l.update(Some(4), false, 1.0, 20.0, t + 6000 * MS));
        assert!(l.update(None, false, 1.0, 20.0, t + 6010 * MS));
        assert!(!l.update(None, false, 0.0, 20.0, t + 6050 * MS));
        assert!(!l.update(None, false, 0.8, 20.0, t + 6100 * MS));
        // Out of gear at half throttle, then pushed further: a blip, not cut from there on.
        assert!(!l.update(Some(3), false, 0.5, 20.0, t + 6500 * MS));
        assert!(l.update(None, false, 0.5, 20.0, t + 6510 * MS));
        assert!(l.update(None, false, 0.55, 20.0, t + 6520 * MS));
        assert!(!l.update(None, false, 0.9, 20.0, t + 6550 * MS));
        assert!(!l.update(None, false, 1.0, 20.0, t + 6600 * MS));
        assert!(!l.update(Some(4), false, f32::NAN, 20.0, t + 7000 * MS));
        assert!(!l.update(None, false, f32::NAN, 20.0, t + 7010 * MS));
    }

    #[test]
    fn over_rev_checks_for_the_paddles_and_the_lever() {
        let max = [12.0, 22.0, 33.0, 45.0];
        // 3rd at 25 m/s: 2nd (top 22) would land on the limiter, so the downshift waits.
        assert!(downshift_waits(Gear::Forward(3), 25.0, &guard(&max)));
        assert!(!downshift_waits(Gear::Forward(3), 20.0, &guard(&max)));
        assert!(!downshift_waits(Gear::Neutral, 25.0, &guard(&max)));
        // The lever into 1st at 24 m/s is refused; a gear already in is kept.
        let first = Some(Gear::Forward(1));
        assert!(refuses_over_rev(first, Some(-1), 3, 24.0, &guard(&max)));
        assert!(!refuses_over_rev(first, Some(1), 3, 24.0, &guard(&max)));
        // 2nd at 25 m/s: refused as a downshift from 3rd, taken on the way up from 1st.
        let second = Some(Gear::Forward(2));
        assert!(refuses_over_rev(second, Some(-1), 3, 25.0, &guard(&max)));
        assert!(!refuses_over_rev(second, Some(-1), 1, 25.0, &guard(&max)));
        assert!(!refuses_over_rev(
            Some(Gear::Neutral),
            Some(-1),
            3,
            80.0,
            &guard(&max)
        ));
        assert!(!refuses_over_rev(None, None, 3, 80.0, &guard(&max)));
        // Reverse isn't an over-rev: it has its own refusal.
        assert!(!refuses_over_rev(
            Some(Gear::Reverse),
            Some(-1),
            3,
            5.8,
            &guard(&max)
        ));
    }

    #[test]
    fn reverse_waits_while_rolling_forward_by_one_rule() {
        use super::{Prnd, next_down, refuses_reverse, reverse_allowed};
        // Not while rolling forward; rolling back, near a stop, unknown or already in, yes.
        let reverse = Some(Gear::Reverse);
        assert!(refuses_reverse(reverse, Some(-1), 5.8));
        assert!(!refuses_reverse(reverse, Some(-1), 0.5));
        assert!(!refuses_reverse(reverse, Some(-1), -5.8));
        assert!(!refuses_reverse(reverse, Some(0), 5.8));
        assert!(!refuses_reverse(Some(Gear::Forward(1)), Some(-1), 5.8));
        assert!(reverse_allowed(f32::NAN));
        // The paddles and the PRND selector by the same rule: rolling backward at any speed
        // (owner, 2026-12-19).
        assert_eq!(next_down(Gear::Neutral, 5.8, false), Gear::Neutral);
        assert_eq!(next_down(Gear::Neutral, 0.5, false), Gear::Reverse);
        assert_eq!(next_down(Gear::Neutral, -5.8, false), Gear::Reverse);
        assert_eq!(next_down(Gear::Neutral, f32::NAN, false), Gear::Reverse);
        assert!(!Prnd::N.allows(Prnd::R, 5.8));
        assert!(Prnd::N.allows(Prnd::R, -5.8));
        // P only near a stop, either way.
        assert!(!Prnd::R.allows(Prnd::P, -5.8));
    }

    #[test]
    fn without_the_guard_only_far_over_a_gears_top_speed_is_refused() {
        let max = [12.0, 22.0, 33.0, 45.0];
        let first = Some(Gear::Forward(1));
        // 1st (top 12 m/s): taken up to 1.5 times its top speed, on the limiter; not above.
        assert!(!refuses_over_rev(first, Some(-1), 3, 17.9, &no_guard(&max)));
        assert!(refuses_over_rev(first, Some(-1), 3, 18.1, &no_guard(&max)));
        // A gear already in is kept, and the top gear is never refused.
        assert!(!refuses_over_rev(first, Some(1), 3, 30.0, &no_guard(&max)));
        assert!(!refuses_over_rev(
            Some(Gear::Forward(4)),
            Some(-1),
            3,
            90.0,
            &no_guard(&max)
        ));
        // A downshift has the same ceiling, not the guard's 0.97: 2nd (top 22) from 3rd.
        assert!(!downshift_waits(Gear::Forward(3), 25.0, &no_guard(&max)));
        assert!(downshift_waits(Gear::Forward(3), 33.5, &no_guard(&max)));
    }
}

#[cfg(test)]
mod prnd_tests {
    use super::{Prnd, PrndPedals, PrndSelector, prnd_pedals};
    use crate::input::Gear;

    /// Press and release one paddle; returns the position after the press.
    fn tap(s: &mut PrndSelector, up: bool, h: Option<Gear>, speed: f32) -> Prnd {
        let pos = s.update(up, !up, h, speed);
        s.update(false, false, h, speed);
        pos
    }

    #[test]
    fn paddles_step_p_r_n_d_into_park_near_a_stop_and_reverse_not_rolling_forward() {
        let mut s = PrndSelector::default();
        assert_eq!(s.update(false, false, None, 0.0), Prnd::N);
        assert_eq!(tap(&mut s, true, None, 0.0), Prnd::D);
        assert_eq!(tap(&mut s, true, None, 10.0), Prnd::D);
        // Down to N while moving, but not on to R.
        assert_eq!(tap(&mut s, false, None, 10.0), Prnd::N);
        assert_eq!(tap(&mut s, false, None, 10.0), Prnd::N);
        assert_eq!(tap(&mut s, false, None, 0.5), Prnd::R);
        // Held: one step per press.
        assert_eq!(s.update(false, true, None, 0.0), Prnd::P);
        assert_eq!(s.update(false, true, None, 0.0), Prnd::P);
        s.update(false, false, None, 0.0);
        assert_eq!(tap(&mut s, false, None, 0.0), Prnd::P);
        // Out of P into R only near a stop; out of R into N at any speed.
        assert_eq!(tap(&mut s, true, None, 2.0), Prnd::P);
        assert_eq!(tap(&mut s, true, None, 0.0), Prnd::R);
        assert_eq!(tap(&mut s, true, None, -3.0), Prnd::N);
        // Back into R not while rolling forward, but rolling backward at any speed
        // (`reverse_allowed`, as the H-shifter).
        assert_eq!(tap(&mut s, false, None, 3.0), Prnd::N);
        assert_eq!(tap(&mut s, false, None, -3.0), Prnd::R);
    }

    #[test]
    fn held_paddles_dont_step_after_a_menu() {
        let mut s = PrndSelector::default();
        s.adopt(Prnd::D);
        assert_eq!(s.hold(false, true), Prnd::D);
        assert_eq!(s.update(false, true, None, 10.0), Prnd::D);
    }

    #[test]
    fn the_brake_never_drives_backward_in_d() {
        // Rolling forward: the brake decelerates.
        let p = prnd_pedals(Prnd::D, 0.0, 0.8, 5.0, 0.25);
        assert_eq!((p.accel, p.decel, p.hold), (0.0, 0.8, false));
        // Stopped on the brake: nothing sent, no creep, no handbrake.
        let p = prnd_pedals(Prnd::D, 0.0, 0.8, 0.0, 0.25);
        assert_eq!((p.accel, p.decel, p.hold), (0.0, 0.0, false));
    }

    #[test]
    fn d_and_r_creep_with_the_brake_released() {
        // D at a standstill: the full creep, half at half the creep speed, none past it.
        assert_eq!(prnd_pedals(Prnd::D, 0.0, 0.0, 0.0, 0.2).accel, 0.2);
        assert!((prnd_pedals(Prnd::D, 0.0, 0.0, 0.75, 0.2).accel - 0.1).abs() < 1e-6);
        assert_eq!(prnd_pedals(Prnd::D, 0.0, 0.0, 3.0, 0.2).accel, 0.0);
        // Rolling back in D: the full creep pulls forward.
        assert_eq!(prnd_pedals(Prnd::D, 0.0, 0.0, -1.0, 0.2).accel, 0.2);
        // More throttle than creep: the throttle.
        assert_eq!(prnd_pedals(Prnd::D, 0.5, 0.0, 0.0, 0.2).accel, 0.5);
        // R creeps backward, on decelerate.
        let p = prnd_pedals(Prnd::R, 0.0, 0.0, 0.0, 0.2);
        assert_eq!((p.accel, p.decel), (0.0, 0.2));
        assert_eq!(prnd_pedals(Prnd::R, 0.0, 0.0, -3.0, 0.2).decel, 0.0);
        // A brake, N, P or a creep of 0: none.
        assert_eq!(prnd_pedals(Prnd::D, 0.0, 0.1, 0.0, 0.2).accel, 0.0);
        assert_eq!(prnd_pedals(Prnd::N, 0.0, 0.0, 0.0, 0.2).accel, 0.0);
        assert_eq!(prnd_pedals(Prnd::P, 0.0, 0.0, 0.0, 0.2).accel, 0.0);
        assert_eq!(prnd_pedals(Prnd::D, 0.0, 0.0, 0.0, 0.0).accel, 0.0);
        // Brake not seen yet (NaN): released.
        assert_eq!(
            prnd_pedals(Prnd::D, f32::NAN, f32::NAN, 0.0, 0.2).accel,
            0.2
        );
    }

    #[test]
    fn each_position_routes_the_pedals() {
        let at = |pos, throttle, brake, speed| prnd_pedals(pos, throttle, brake, speed, 0.0);
        assert_eq!(
            at(Prnd::D, 0.6, 0.0, 0.0),
            PrndPedals {
                accel: 0.6,
                decel: 0.0,
                hold: false
            }
        );
        // R: the throttle is decelerate; rolling back, the brake is accelerate.
        assert_eq!(
            at(Prnd::R, 0.6, 0.0, 0.0),
            PrndPedals {
                accel: 0.0,
                decel: 0.6,
                hold: false
            }
        );
        assert_eq!(at(Prnd::R, 0.0, 0.5, -2.0).accel, 0.5);
        // N: no throttle, the brake still brakes.
        assert_eq!(
            at(Prnd::N, 0.9, 0.4, 5.0),
            PrndPedals {
                accel: 0.0,
                decel: 0.4,
                hold: false
            }
        );
        // P: nothing, always held.
        assert_eq!(
            at(Prnd::P, 0.9, 0.9, 0.0),
            PrndPedals {
                accel: 0.0,
                decel: 0.0,
                hold: true
            }
        );
    }
}

#[cfg(test)]
mod over_rev_tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    pub(super) fn guard(max_speeds: &[f32]) -> OverRev<'_> {
        OverRev {
            max_speeds,
            limiter_speeds: &[],
            forward: 4,
            guard: true,
        }
    }

    pub(super) fn no_guard(max_speeds: &[f32]) -> OverRev<'_> {
        OverRev {
            guard: false,
            ..guard(max_speeds)
        }
    }

    /// The Type-66 Avenger's 1st, and its engine's range.
    const AVENGER_FIRST: GearBands = GearBands {
        min_speeds: &[0.0],
        max_speeds: &[14.0],
        min_rpms: &[3500.0],
        max_rpms: &[6600.0],
    };
    const AVENGER_RPM: (f32, f32) = (800.0, 8100.0);

    #[test]
    fn a_gear_is_refused_past_the_engines_maximum() {
        // The limiter in 1st at about 61 km/h (57 to 61 read in game, 2026-12-16).
        let limiter = limiter_speed(1, &AVENGER_FIRST, AVENGER_RPM).unwrap();
        assert!((limiter * 3.6 - 61.9).abs() < 0.1, "{limiter}");
        let car = OverRev {
            max_speeds: &[14.0, 22.0],
            limiter_speeds: &[limiter],
            forward: 7,
            guard: false,
        };
        assert!(!over_revs(1, 60.0 / 3.6, &car, true));
        assert!(over_revs(1, 70.0 / 3.6, &car, true));
        assert!(over_revs(1, 70.0 / 3.6, &car, false));
        // A gear without a known limiter speed keeps the ceiling.
        assert!(!over_revs(2, 32.0, &car, true) && over_revs(2, 34.0, &car, true));
        // Unknown engine speed at the top, or no gear: no limiter speed.
        let unknown = GearBands {
            max_rpms: &[f32::NAN],
            ..AVENGER_FIRST
        };
        assert_eq!(limiter_speed(1, &unknown, AVENGER_RPM), None);
        assert_eq!(limiter_speed(2, &AVENGER_FIRST, AVENGER_RPM), None);
        assert_eq!(limiter_speed(0, &AVENGER_FIRST, AVENGER_RPM), None);
    }

    #[test]
    fn a_refused_lever_gear_waits_for_the_clutch() {
        let t = Instant::now();
        let mut h = OverRevHold::default();
        let (first, second) = (Some(Gear::Forward(1)), Some(Gear::Forward(2)));
        // In with the clutch at 90 km/h: refused, no grind until the clutch comes up.
        assert!(h.update(true, first, true, true, t));
        assert!(!h.grinding(t));
        assert!(h.update(true, first, true, false, t));
        assert!(h.grinding(t + 100 * MS) && !h.grinding(t + 600 * MS));
        // Slow enough now: it doesn't go in by itself.
        assert!(h.update(false, first, true, false, t + 2000 * MS));
        // The clutch pressed and let out: in.
        assert!(!h.update(false, first, true, true, t + 2100 * MS));
        assert!(!h.update(false, first, true, false, t + 2200 * MS));
        // Refused again, then the lever moves on: the other gear isn't held.
        assert!(h.update(true, first, true, false, t + 3000 * MS));
        assert!(h.grinding(t + 3000 * MS));
        assert!(!h.update(false, second, true, false, t + 3100 * MS));
        assert!(!h.grinding(t + 3100 * MS));
        // A paddle gear goes in once the car is slow enough.
        assert!(h.update(true, first, false, false, t + 4000 * MS));
        assert!(!h.grinding(t + 4000 * MS));
        assert!(!h.update(false, first, false, false, t + 4100 * MS));
    }

    #[test]
    fn the_clutch_pulls_a_slow_engine_up_to_the_gear() {
        let range = AVENGER_RPM;
        // From idle to 5000 RPM with the clutch closed: well under half a second.
        let (mut rpm, mut ticks) = (800.0, 0);
        while let Some(next) = clutch_pull(rpm, 5000.0, REV_MATCH_MARGIN, 1.0, range, 0.016) {
            assert!(next > rpm && next <= 5000.0);
            (rpm, ticks) = (next, ticks + 1);
        }
        assert!((6..=12).contains(&ticks), "{ticks}");
        // Part engaged: slower. Open, near the gear's speed, over it or unknown: nothing.
        let part = clutch_pull(800.0, 5000.0, REV_MATCH_MARGIN, 0.3, range, 0.016).unwrap();
        assert!(part < clutch_pull(800.0, 5000.0, REV_MATCH_MARGIN, 1.0, range, 0.016).unwrap());
        assert_eq!(
            clutch_pull(800.0, 5000.0, REV_MATCH_MARGIN, 0.0, range, 0.016),
            None
        );
        assert_eq!(
            clutch_pull(4800.0, 5000.0, REV_MATCH_MARGIN, 1.0, range, 0.016),
            None
        );
        // Slipping, all the way to the gear's speed and no further.
        assert_eq!(
            clutch_pull(4950.0, 5000.0, 0.0, 0.5, range, 0.016),
            Some(5000.0)
        );
        assert_eq!(clutch_pull(5000.0, 5000.0, 0.0, 0.5, range, 0.016), None);
        assert_eq!(
            clutch_pull(7000.0, 5000.0, REV_MATCH_MARGIN, 1.0, range, 0.016),
            None
        );
        assert_eq!(
            clutch_pull(f32::NAN, 5000.0, REV_MATCH_MARGIN, 1.0, range, 0.016),
            None
        );
    }
}
