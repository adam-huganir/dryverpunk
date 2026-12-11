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
//! The game's automatic must be off (the CET mod turns on `Vehicle/BlockChangeGear` while
//! this is enabled): otherwise its shift attempts fight the writes and surge the car.
//!
//! Clutch: the clutch pedal past its bite setting (half by default), or an automatic clutch
//! while braking hard or braking near a stop (each gear holds a minimum speed, so a stop needs
//! the clutch in). Strict clutch turns the automatic clutch off (below).
//!
//! Stall ([`Engine`]): the game holds each gear's minimum speed (TweakDB `minSpeed`) whatever
//! the throttle, so a high gear would launch the car from a stop. Instead the engine stalls
//! ([`StallCause`]) in 2nd or higher with the clutch out below that gear's stall speed (the
//! stall share of its minimum speed, half by default; the full minimum with strict clutch),
//! and in any gear with the clutch out while the car rolls the other way over
//! `WRONG_WAY_SPEED` (1st rolling backward, R rolling forward). First it stalls for
//! `STALL_SHUDDER`: the FFB plays a shudder, no gear is engaged (no push) and the throttle
//! gives nothing, and the clutch in or neutral saves it, as does a downshift to a gear that
//! doesn't lug at this speed (the paddles). Then it is off until started: it
//! starts again with the clutch in or no gear selected and the start input, after the starter
//! turns for `CRANK` (the crank plays meanwhile). Without strict
//! clutch the throttle alone starts it too ([`auto_start`]), and the gear then becomes the
//! one that fits the speed ([`gear_for_speed`]).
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
//! is needed to stop. Braking or the handbrake in gear with the clutch out and no throttle
//! stalls under that gear's stall speed (its full minimum speed, at least
//! `STOP_STALL_FLOOR`), in any gear (1st and R too); a gear also stalls below its full
//! minimum speed (else the stall share). The throttle keeps the engine running against the
//! brakes, so a hill start on the handbrake works. Moving the H-shifter into a gear without
//! the clutch ([`ClutchToShift`], which runs with strict clutch whatever
//! `gearbox.clutch_to_shift` says) stalls too, where clutch to shift alone only keeps the gear
//! out; a gear whose revs fit ([`revs_fit`]) goes in, and the paddles never need the clutch. Like every stall it stays off until restarted.
//!

use std::time::{Duration, Instant};

use crate::input::Gear;

/// Automatic clutch: brake pedal for a hard stop; brake pedal and speed (m/s) near a stop.
const CLUTCH_HARD_BRAKE: f32 = 0.6;
const CLUTCH_STOP_BRAKE: f32 = 0.1;
const CLUTCH_STOP_SPEED: f32 = 4.0;

/// Strict clutch: the lowest stop-stall speed (m/s), for 1st's small minimum and R's none.
const STOP_STALL_FLOOR: f32 = 1.0;
/// Strict clutch: throttle over this keeps the engine running while braking (hill start).
const STOP_STALL_THROTTLE: f32 = 0.05;
/// A gear stalls with the clutch out while the car rolls against it faster than this (m/s).
const WRONG_WAY_SPEED: f32 = 1.0;

/// What the gearbox needs each tick.
pub struct Inputs<'a> {
    /// H-shifter position, `None` without a wheel reading.
    pub shifter: Option<Gear>,
    /// The clutch pedal counts as pressed ([`ClutchPedal`]).
    pub clutch_in: bool,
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
    /// Share of a gear's minimum speed under which it stalls without strict clutch (setting
    /// `gearbox.stall_share`): some room to pull away or lug in a high gear. Between this and
    /// the full minimum the game's minimum-speed hold still pushes the car up.
    pub stall_share: f32,
    /// The selected gear isn't engaged yet and stays out, like a gear that won't go in.
    pub refused: Option<Refused>,
}

/// Why a selected gear stays out ([`Inputs::refused`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It would over-rev the engine at this speed ([`refuses_over_rev`], setting
    /// `gearbox.over_rev_guard`).
    OverRev,
    /// The H-shifter moved into it without the clutch pedal ([`ClutchToShift`], setting
    /// `gearbox.clutch_to_shift`). With strict clutch it stalls the engine as well
    /// ([`StallCause::NoClutch`]).
    NoClutch,
}

impl Refused {
    /// Names for recordings, by [`Refused::code`]: 0 is none.
    pub const NAMES: [&'static str; 3] = ["none", "over_rev", "no_clutch"];

    /// The recording's number for `refused` (0 none).
    pub fn code(refused: Option<Refused>) -> u8 {
        match refused {
            None => 0,
            Some(Refused::OverRev) => 1,
            Some(Refused::NoClutch) => 2,
        }
    }
}

/// N ↔ R with the paddles only below this speed (m/s), so a missed downshift while rolling
/// can't select reverse.
const PADDLE_REVERSE_SPEED: f32 = 1.0;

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
}

impl Default for Sequential {
    fn default() -> Self {
        Sequential {
            gear: Gear::Neutral,
            up_held: false,
            down_held: false,
            last_h: None,
        }
    }
}

impl Sequential {
    /// Start from the gear the game is in (switching the manual gearbox on while driving),
    /// instead of neutral: it isn't a shift. The H-shifter is ignored until it moves
    /// ([`LeverStart`]), and then sets the gear as usual.
    pub fn adopt(&mut self, gear: Gear) {
        self.gear = gear;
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
        }
        self.last_h = h;
        if up && !self.up_held {
            self.gear = next_up(self.gear, forward, speed);
        }
        if down && !self.down_held {
            self.gear = next_down(self.gear, speed);
        }
        (self.up_held, self.down_held) = (up, down);
        self.gear
    }

    /// The gear now, without reading the paddles.
    pub fn gear(&self) -> Gear {
        self.gear
    }

    /// Note which paddles are held without shifting (a menu is open and they are the pad's
    /// bumpers there), so a paddle still held when the menu closes doesn't shift.
    pub fn hold(&mut self, up: bool, down: bool) -> Gear {
        (self.up_held, self.down_held) = (up, down);
        self.gear
    }
}

/// The engine speed (RPM) forward gear `gear` turns at `speed` (m/s): the gear's top speed
/// (TweakDB `maxSpeed`) is taken as its top engine speed (`maxEngineRPM`, else the engine's
/// maximum), and the engine speed as proportional to the road speed below that. Within
/// `idle..max`. `None` for reverse, neutral, or a gear whose top speed isn't known.
pub fn matched_rpm(
    gear: i32,
    speed: f32,
    max_speeds: &[f32],
    max_rpms: &[f32],
    (idle, max): (f32, f32),
) -> Option<f32> {
    let top = top_speed(gear, max_speeds)?;
    let i = usize::try_from(gear - 1).ok()?;
    let top_rpm = max_rpms
        .get(i)
        .copied()
        .filter(|r| r.is_finite() && *r > idle)
        .unwrap_or(max);
    Some((speed.abs() / top * top_rpm).clamp(idle, max))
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

/// Forward gear `gear` would turn the engine past its top speed at `speed` (m/s): more
/// than [`OVER_REV`] times the gear's top speed (TweakDB `maxSpeed`), as 1st at motorway speed
/// would, or [`OVER_REV_DOWN`] times for a `downshift` (from a higher gear). Never for the
/// top gear of `forward` (the car may outrun it downhill), reverse, neutral, or a gear whose
/// top speed isn't known.
pub fn over_revs(gear: i32, speed: f32, max_speeds: &[f32], forward: i32, downshift: bool) -> bool {
    let limit = if downshift { OVER_REV_DOWN } else { OVER_REV };
    if gear < 1 || gear >= forward {
        return false;
    }
    top_speed(gear, max_speeds).is_some_and(|top| speed.abs() > limit * top)
}

/// A paddle downshift from `current` waits: the gear below would over-rev at this speed
/// (setting `gearbox.over_rev_guard`).
pub fn downshift_waits(current: Gear, speed: f32, max_speeds: &[f32], forward: i32) -> bool {
    matches!(current, Gear::Forward(n)
        if over_revs(i32::from(n) - 1, speed, max_speeds, forward, true))
}

/// The gear `shifter` selects isn't in yet (`written`: the engaged gear last tick) and would
/// over-rev, so it stays out; one already in is kept. A gear below `last_forward` (the last
/// forward gear engaged) is a downshift.
pub fn refuses_over_rev(
    shifter: Option<Gear>,
    written: Option<i32>,
    last_forward: i32,
    speed: f32,
    max_speeds: &[f32],
    forward: i32,
) -> bool {
    match shifter {
        Some(Gear::Forward(n)) => {
            let gear = i32::from(n).min(forward);
            written != Some(gear)
                && over_revs(gear, speed, max_speeds, forward, gear < last_forward)
        }
        _ => false,
    }
}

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
pub fn revs_fit(
    lever: Gear,
    rpm: f32,
    speed: f32,
    max_speeds: &[f32],
    max_rpms: &[f32],
    range: (f32, f32),
) -> bool {
    let Gear::Forward(n) = lever else {
        return false;
    };
    if speed.abs() < REV_MATCH_SPEED || !rpm.is_finite() {
        return false;
    }
    matched_rpm(i32::from(n), speed, max_speeds, max_rpms, range)
        .is_some_and(|m| m > range.0 && m < range.1 && (rpm - m).abs() <= REVS_FIT_SHARE * m)
}

/// The throttle lift between H-shifter gears (setting `gearbox.rev_match`): from the moment
/// the lever leaves a forward gear without the clutch pedal until the next gear is selected,
/// the throttle is cut, so the engine doesn't rev up in neutral and spin the driven wheels as
/// the next gear goes in. At most [`SHIFT_LIFT`]: past that the driver is sitting in neutral
/// and gets the throttle back. Only above [`REV_MATCH_SPEED`].
#[derive(Default)]
pub struct ShiftLift {
    /// The gear selected last tick (`None` in neutral, or before the first tick).
    last: Option<i32>,
    left_at: Option<Instant>,
}

/// The longest throttle lift between gears.
pub const SHIFT_LIFT: Duration = Duration::from_millis(500);

impl ShiftLift {
    /// `selected`: the gear the shifter selects this tick (0 reverse, 1.., `None` neutral).
    /// Returns whether the throttle is cut.
    pub fn update(
        &mut self,
        selected: Option<i32>,
        clutch_in: bool,
        speed: f32,
        now: Instant,
    ) -> bool {
        let left_forward = selected.is_none() && self.last.is_some_and(|g| g >= 1);
        self.last = selected;
        if selected.is_some() || clutch_in || speed.abs() < REV_MATCH_SPEED {
            self.left_at = None;
        } else if left_forward {
            self.left_at = Some(now);
        }
        self.left_at
            .is_some_and(|t| now.saturating_duration_since(t) < SHIFT_LIFT)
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
    gear: i32,
    since: Option<Instant>,
    settled: i32,
}

impl SettledGear {
    /// `engaged`: the last forward gear engaged (0 none yet).
    pub fn update(&mut self, engaged: i32, now: Instant) -> i32 {
        if engaged != self.gear || self.since.is_none() {
            self.gear = engaged;
            self.since = Some(now);
        } else if self
            .since
            .is_some_and(|t| now.saturating_duration_since(t) >= HIGH_GEAR_SETTLE)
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
/// `maxSpeed`, m/s; NaN or missing is no limit). A gear fits from the speed it stalls under
/// (`stall_share` of its minimum, as [`Inputs::stall_share`]) up to its maximum.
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

fn next_up(gear: Gear, forward: i32, speed: f32) -> Gear {
    match gear {
        Gear::Reverse if speed.abs() < PADDLE_REVERSE_SPEED => Gear::Neutral,
        Gear::Reverse => Gear::Reverse,
        Gear::Neutral => Gear::Forward(1),
        Gear::Forward(n) if i32::from(n) < forward => Gear::Forward(n + 1),
        g => g,
    }
}

fn next_down(gear: Gear, speed: f32) -> Gear {
    match gear {
        Gear::Forward(n) if n > 1 => Gear::Forward(n - 1),
        Gear::Forward(_) => Gear::Neutral,
        Gear::Neutral if speed.abs() < PADDLE_REVERSE_SPEED => Gear::Reverse,
        g => g,
    }
}

impl Inputs<'_> {
    /// The share of a gear's minimum speed it stalls under: all of it with strict clutch.
    pub fn stall_share(&self) -> f32 {
        if self.strict_clutch {
            1.0
        } else {
            self.stall_share
        }
    }
}

/// Whether the engine stalls: forward gear 2 or higher, clutch out, speed under that gear's
/// stall speed ([`stall_speed`]).
fn stalls(
    selected: Option<i32>,
    clutch_in: bool,
    speed: f32,
    min_speeds: &[f32],
    share: f32,
) -> bool {
    match selected {
        Some(g) if g >= 2 && !clutch_in => {
            stall_speed(g, min_speeds, share).is_some_and(|stall| speed < stall)
        }
        _ => false,
    }
}

/// The speed (m/s) under which forward gear `gear` stalls: `share` of its minimum speed
/// ([`Inputs::stall_share`]). `None` (or NaN) when unknown.
pub fn stall_speed(gear: i32, min_speeds: &[f32], share: f32) -> Option<f32> {
    let min = *min_speeds.get(usize::try_from(gear - 1).ok()?)?;
    Some(min * share)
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

/// The automatic clutch (module doc), without strict clutch: braking hard, or braking lightly
/// or on the handbrake near a stop.
fn clutch_assist(brake: f32, handbrake: bool, speed: f32) -> bool {
    brake > CLUTCH_HARD_BRAKE
        || ((brake > CLUTCH_STOP_BRAKE || handbrake) && speed.abs() < CLUTCH_STOP_SPEED)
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
    let under = stall_speed(g, min_speeds, 1.0)
        .unwrap_or(0.0)
        .max(STOP_STALL_FLOOR);
    // NaN (pedal not seen yet) counts as released.
    let throttling = throttle > STOP_STALL_THROTTLE;
    !clutch_in && braking && !throttling && speed.abs() < under
}

/// Under this speed (m/s) the car counts as stopped and the brake sends nothing.
pub const STOPPED_SPEED: f32 = 0.05;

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

/// Decide the gears for `shifter` on a car with `forward` gears. `last_gear` is the last real
/// gear selected (0 reverse, 1..), kept through neutral and updated to the selection (the
/// caller starts it again for each car). `was_holding`: the car was held last tick.
/// `engine_off`: the engine is stalling or off after a stall ([`Engine::stalling`], [`Engine::off`]).
pub fn decide(
    shifter: Gear,
    forward: i32,
    last_gear: &mut i32,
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
    let auto_clutch =
        !input.strict_clutch && clutch_assist(input.brake, input.handbrake, input.speed);
    let clutch_in = input.clutch_in || auto_clutch;
    // Strict clutch: shifting or stopping in gear without the clutch stalls (module doc).
    // A refused gear never went in, so it can't lug, roll the wrong way or stop the engine;
    // only strict clutch stalls on the refusal itself.
    let in_gear = selected.filter(|_| !refused);
    let stall = if input.strict_clutch && input.refused == Some(Refused::NoClutch) {
        Some(StallCause::NoClutch)
    } else if wrong_way(in_gear, clutch_in, input.speed) {
        Some(StallCause::WrongWay)
    } else if input.strict_clutch
        && stop_stalls(
            in_gear,
            clutch_in,
            braking,
            input.throttle,
            input.speed,
            input.min_speeds,
        )
    {
        Some(StallCause::Stop)
    } else if stalls(
        in_gear,
        clutch_in,
        input.speed,
        input.min_speeds,
        input.stall_share(),
    ) {
        Some(StallCause::Lug)
    } else {
        None
    };
    let stalled = engine_off || stall.is_some();
    let engaged = if selected.is_some() && !clutch_in && !stalled && !refused {
        *last_gear
    } else {
        -1
    };
    let holding = holds(was_holding, engaged, braking, input.speed);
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
fn wrong_way(selected: Option<i32>, clutch_in: bool, speed: f32) -> bool {
    !clutch_in
        && match selected {
            Some(0) => speed > WRONG_WAY_SPEED,
            Some(_) => speed < -WRONG_WAY_SPEED,
            None => false,
        }
}

/// What stalled the engine. "Lug" is the car term for an engine turning too slowly for its
/// gear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StallCause {
    /// 2nd or higher under its stall speed ([`stall_speed`]).
    Lug,
    /// Strict clutch: braking to a stop in gear without the clutch.
    Stop,
    /// The gear against the direction the car rolls ([`WRONG_WAY_SPEED`]).
    WrongWay,
    /// Strict clutch: the H-shifter moved into a gear without the clutch ([`Refused::NoClutch`]).
    NoClutch,
}

impl StallCause {
    /// Names for recordings and the log, by [`StallCause::code`]: 0 is none.
    pub const NAMES: [&'static str; 5] = ["none", "lug", "stop", "wrong_way", "no_clutch"];

    /// The recording's number for `cause` (0 none).
    pub fn code(cause: Option<StallCause>) -> u8 {
        match cause {
            None => 0,
            Some(StallCause::Lug) => 1,
            Some(StallCause::Stop) => 2,
            Some(StallCause::WrongWay) => 3,
            Some(StallCause::NoClutch) => 4,
        }
    }

    /// The name, as in [`StallCause::NAMES`].
    pub fn name(self) -> &'static str {
        Self::NAMES[usize::from(Self::code(Some(self)))]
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

/// The stall shudder plays this long after the engine stalls.
pub const STALL_SHUDDER: Duration = Duration::from_millis(1000);
/// The starter turns this long before the engine runs (the FFB plays the crank meanwhile).
pub const CRANK: Duration = Duration::from_millis(500);

/// The engine as the manual gearbox models it (module doc): running, or off after a stall
/// until it is started again. Start a new one for each car.
#[derive(Clone, Copy, Debug, Default)]
pub struct Engine {
    off: Option<Off>,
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

/// Without strict clutch, any throttle starts a stalled engine, whatever the clutch and the
/// gear (module doc). NaN (pedal not seen yet) doesn't.
pub fn auto_start(strict_clutch: bool, throttle: f32) -> bool {
    !strict_clutch && throttle > AUTO_START_THROTTLE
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
            let unlugged = off.cause == StallCause::Lug && stall.is_none();
            if free || unlugged {
                self.off = None;
            } else if now.saturating_duration_since(off.at) >= STALL_SHUDDER {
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
            None if auto && now.saturating_duration_since(off.at) >= AUTO_START_DELAY => {
                off.cranking = Some((now, true));
            }
            None if free && start => off.cranking = Some((now, false)),
            None => {}
        }
        None
    }

    /// The FFB plays the stall shudder: while stalling ([`Engine::stalling`]).
    pub fn shudder(&self) -> bool {
        self.stalling()
    }
}

#[cfg(test)]
mod engine_tests {
    use std::time::{Duration, Instant};

    use super::{
        AUTO_START_DELAY, CRANK, Engine, EngineState, GearSpeeds, Inputs, Refused, STALL_SHUDDER,
        StallCause, auto_start, decide, gear_for_speed,
    };
    use crate::input::Gear;

    const MIN: [f32; 3] = [1.4, 7.8, 12.0];

    fn inputs(clutch_in: bool, speed: f32, strict: bool) -> Inputs<'static> {
        Inputs {
            shifter: None,
            clutch_in,
            brake: 0.0,
            throttle: 0.0,
            handbrake: false,
            speed,
            forward_gears: Some(3),
            min_speeds: &MIN,
            strict_clutch: strict,
            stall_share: 0.5,
            refused: None,
        }
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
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
        e.update(Some(StallCause::Lug), false, false, false, t0);
        assert!(e.stalling() && e.shudder() && !e.off());
        assert_eq!(e.state(), EngineState::Stalling);
        assert_eq!(e.cause(), Some(StallCause::Lug));
        e.update(
            Some(StallCause::Lug),
            false,
            false,
            false,
            t0 + STALL_SHUDDER - ms(1),
        );
        assert!(e.stalling());
        e.update(
            Some(StallCause::Lug),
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
        e.update(Some(StallCause::Lug), false, false, false, t0);
        e.update(Some(StallCause::Lug), false, false, false, t0 + ms(300));
        assert!(e.stalling());
        e.update(None, false, false, false, t0 + ms(400));
        assert_eq!(e.state(), EngineState::Running);
        let mut e = Engine::default();
        e.update(Some(StallCause::NoClutch), false, false, false, t0);
        e.update(None, false, false, false, t0 + ms(400));
        assert!(e.stalling());
        // Too late: off already, the clutch only lets the starter turn.
        let (mut e, t) = stalled(StallCause::Lug, t0);
        e.update(None, true, false, false, t + ms(100));
        assert!(e.off());
    }

    #[test]
    fn a_stall_stays_off_through_the_clutch_neutral_and_a_lower_gear() {
        let (mut e, t) = stalled(StallCause::Lug, Instant::now());
        // No stall any more (clutch in, neutral, 1st): still off without the start input.
        e.update(None, true, false, false, t + ms(100));
        e.update(None, false, false, false, t + ms(2000));
        assert!(e.off());
    }

    #[test]
    fn it_starts_after_cranking_with_the_clutch_in_or_neutral() {
        let (mut e, t) = stalled(StallCause::Stop, Instant::now());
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
        let (mut e, t) = stalled(StallCause::Lug, Instant::now());
        e.update(None, true, true, false, t + ms(100));
        e.update(None, false, false, false, t + ms(300));
        assert!(!e.cranking());
        // Back in: the start input has to come again.
        e.update(None, true, false, false, t + ms(100) + CRANK * 2);
        assert!(e.off() && !e.cranking());
    }

    #[test]
    fn without_strict_clutch_the_throttle_starts_it_in_any_gear() {
        assert!(auto_start(false, 0.3));
        assert!(!auto_start(true, 0.3));
        assert!(!auto_start(false, 0.05));
        assert!(!auto_start(false, f32::NAN));
        let t0 = Instant::now();
        let (mut e, _) = stalled(StallCause::Lug, t0);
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
        let (mut e, _) = stalled(StallCause::Lug, t0);
        let t1 = t0 + AUTO_START_DELAY;
        e.update(None, true, false, true, t1);
        assert!(e.cranking());
        // The clutch is in, but the throttle turned it: lifting stops it.
        e.update(None, true, false, false, t1 + ms(100));
        assert!(!e.cranking());
    }

    #[test]
    fn the_start_button_needs_no_delay() {
        let (mut e, t) = stalled(StallCause::Lug, Instant::now());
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
        let d = decide(Gear::Forward(1), 3, &mut last, false, false, &back);
        assert_eq!(d.stall, Some(StallCause::WrongWay));
        assert_eq!(d.engaged, -1);
        let d = decide(
            Gear::Reverse,
            3,
            &mut last,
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
            assert_eq!(decide(gear, 3, &mut last, false, false, &input).stall, None);
        }
    }

    #[test]
    fn lug_and_stop_stalls_name_their_cause() {
        let mut last = 1;
        let d = decide(
            Gear::Forward(3),
            3,
            &mut last,
            false,
            false,
            &inputs(false, 2.0, false),
        );
        assert_eq!(d.stall, Some(StallCause::Lug));
        let stop = Inputs {
            brake: 0.5,
            ..inputs(false, 0.5, true)
        };
        let d = decide(Gear::Forward(1), 3, &mut last, false, false, &stop);
        assert_eq!(d.stall, Some(StallCause::Stop));
    }

    #[test]
    fn a_shift_without_the_clutch_stalls_only_with_strict_clutch() {
        let shifted = |strict| Inputs {
            refused: Some(Refused::NoClutch),
            ..inputs(false, 15.0, strict)
        };
        let mut last = 3;
        let d = decide(Gear::Forward(4), 6, &mut last, false, false, &shifted(true));
        assert_eq!(d.stall, Some(StallCause::NoClutch));
        assert_eq!(d.engaged, -1);
        // Without strict clutch the gear only stays out, and the engine runs.
        let mut last = 3;
        let d = decide(
            Gear::Forward(4),
            6,
            &mut last,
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
            assert_eq!(decide(gear, 3, &mut last, false, false, &input).stall, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::stalls;

    const MIN: [f32; 3] = [1.4, 7.8, 12.0];

    #[test]
    fn strict_stalls_below_the_gears_minimum_speed_in_2nd_and_up() {
        assert!(stalls(Some(2), false, 3.0, &MIN, 1.0));
        assert!(stalls(Some(3), false, 10.0, &MIN, 1.0));
        assert!(stalls(Some(3), false, -1.0, &MIN, 1.0));
        assert!(!stalls(Some(3), false, 12.5, &MIN, 1.0));
    }

    #[test]
    fn otherwise_stalls_below_half_the_minimum_speed() {
        // 3rd: minimum 12, stalls under 6.
        assert!(!stalls(Some(3), false, 10.0, &MIN, 0.5));
        assert!(!stalls(Some(3), false, 6.5, &MIN, 0.5));
        assert!(stalls(Some(3), false, 5.5, &MIN, 0.5));
        assert!(stalls(Some(2), false, 3.0, &MIN, 0.5));
        assert!(!stalls(Some(2), false, 4.0, &MIN, 0.5));
    }

    #[test]
    fn first_reverse_neutral_clutch_and_unknown_never_stall() {
        assert!(!stalls(Some(1), false, 0.0, &MIN, 0.5));
        assert!(!stalls(Some(0), false, 0.0, &MIN, 0.5));
        assert!(!stalls(None, false, 0.0, &MIN, 0.5));
        assert!(!stalls(Some(3), true, 0.0, &MIN, 0.5));
        assert!(!stalls(Some(4), false, 0.0, &MIN, 0.5));
        assert!(!stalls(Some(2), false, 0.0, &[1.4, f32::NAN], 0.5));
    }
}

#[cfg(test)]
mod paddle_tests {
    use super::{LeverStart, REV_MATCH_MARGIN, Sequential, matched_rpm, over_revs, rev_error};
    use crate::input::Gear;

    /// Press and release one paddle; returns the gear after the press.
    fn tap(s: &mut Sequential, up: bool, h: Option<Gear>, speed: f32) -> Gear {
        let gear = s.update(up, !up, h, 5, speed);
        s.update(false, false, h, 5, speed);
        gear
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
        assert_eq!(tap(&mut s, false, None, 5.0), Gear::Neutral);
    }

    #[test]
    fn reverse_only_near_a_stop() {
        let mut s = Sequential::default();
        assert_eq!(tap(&mut s, false, None, 3.0), Gear::Neutral);
        assert_eq!(tap(&mut s, false, None, 0.2), Gear::Reverse);
        // Down from R does nothing; up to N only near a stop.
        assert_eq!(tap(&mut s, false, None, 0.0), Gear::Reverse);
        assert_eq!(tap(&mut s, true, None, -2.0), Gear::Reverse);
        assert_eq!(tap(&mut s, true, None, -0.5), Gear::Neutral);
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
        assert!(over_revs(1, 24.4, &max, 4, false));
        assert!(!over_revs(1, 14.0, &max, 4, false));
        assert!(over_revs(2, -30.0, &max, 4, false));
        // Never the top gear, reverse, neutral or an unknown gear.
        assert!(!over_revs(4, 80.0, &max, 4, false));
        assert!(!over_revs(0, 80.0, &max, 4, false));
        assert!(!over_revs(-1, 80.0, &max, 4, false));
        assert!(!over_revs(2, 80.0, &[12.0, f32::NAN], 4, false));
        assert!(!over_revs(3, 80.0, &[12.0], 4, false));
        // A downshift is refused sooner: 2nd (top 22 m/s) at 25 m/s.
        assert!(over_revs(2, 25.0, &max, 4, true) && !over_revs(2, 25.0, &max, 4, false));
        assert!(!over_revs(2, 21.0, &max, 4, true));
        assert!(over_revs(2, 22.0, &max, 4, true));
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
        assert_eq!(matched_rpm(2, 15.0, &TOP, &RPM, range), Some(4000.0));
        // Backward counts the same; under idle is idle; over the top is the engine's maximum.
        assert_eq!(matched_rpm(2, -15.0, &TOP, &RPM, range), Some(4000.0));
        assert_eq!(matched_rpm(2, 1.0, &TOP, &RPM, range), Some(1000.0));
        assert_eq!(matched_rpm(1, 30.0, &TOP, &RPM, range), Some(9000.0));
        // No top engine speed for the gear: the engine's maximum.
        assert_eq!(matched_rpm(3, 22.5, &TOP, &RPM, range), Some(4500.0));
        // Reverse, neutral and unknown gears have none.
        assert_eq!(matched_rpm(0, 5.0, &TOP, &RPM, range), None);
        assert_eq!(matched_rpm(-1, 5.0, &TOP, &RPM, range), None);
        assert_eq!(matched_rpm(4, 5.0, &TOP, &RPM, range), None);
        assert_eq!(matched_rpm(2, 5.0, &[15.0, f32::NAN], &RPM, range), None);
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
        // Hard braking anywhere.
        assert!(clutch_assist(0.7, false, 10.0));
        // Light braking or the handbrake only near a stop.
        assert!(clutch_assist(0.2, false, 3.0));
        assert!(clutch_assist(0.0, true, 3.0));
        assert!(!clutch_assist(0.2, false, 5.0));
        assert!(!clutch_assist(0.0, true, 5.0));
        assert!(!clutch_assist(0.0, false, 0.0));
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
    use super::{
        ClutchPedal, ClutchToShift, HIGH_GEAR_SETTLE, Lever, SHIFT_LIFT, SettledGear, ShiftLift,
        downshift_waits, refuses_over_rev, revs_fit,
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
        let fit = |gear, rpm, speed| revs_fit(gear, rpm, speed, &max, &rpms, range);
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
        assert!(!l.update(Some(2), false, 20.0, t));
        // The lever leaves 2nd: lifted until 3rd is selected.
        assert!(l.update(None, false, 20.0, t + 10 * MS));
        assert!(l.update(None, false, 20.0, t + 200 * MS));
        assert!(!l.update(Some(3), false, 20.0, t + 300 * MS));
        // Sitting in neutral: the throttle comes back after the longest lift.
        assert!(l.update(None, false, 20.0, t + 400 * MS));
        assert!(!l.update(None, false, 20.0, t + 400 * MS + SHIFT_LIFT));
        // With the clutch pedal the throttle is the driver's; near a stop too; and leaving
        // reverse isn't a shift between forward gears.
        assert!(!l.update(Some(3), false, 20.0, t + 2000 * MS));
        assert!(!l.update(None, true, 20.0, t + 2010 * MS));
        assert!(!l.update(None, false, 20.0, t + 2020 * MS));
        assert!(!l.update(Some(1), false, 1.0, t + 3000 * MS));
        assert!(!l.update(None, false, 1.0, t + 3010 * MS));
        assert!(!l.update(Some(0), false, 5.0, t + 4000 * MS));
        assert!(!l.update(None, false, 5.0, t + 4010 * MS));
    }

    #[test]
    fn over_rev_checks_for_the_paddles_and_the_lever() {
        let max = [12.0, 22.0, 33.0, 45.0];
        // 3rd at 25 m/s: 2nd (top 22) would land on the limiter, so the downshift waits.
        assert!(downshift_waits(Gear::Forward(3), 25.0, &max, 4));
        assert!(!downshift_waits(Gear::Forward(3), 20.0, &max, 4));
        assert!(!downshift_waits(Gear::Neutral, 25.0, &max, 4));
        // The lever into 1st at 24 m/s is refused; a gear already in is kept.
        let first = Some(Gear::Forward(1));
        assert!(refuses_over_rev(first, Some(-1), 3, 24.0, &max, 4));
        assert!(!refuses_over_rev(first, Some(1), 3, 24.0, &max, 4));
        // 2nd at 25 m/s: refused as a downshift from 3rd, taken on the way up from 1st.
        let second = Some(Gear::Forward(2));
        assert!(refuses_over_rev(second, Some(-1), 3, 25.0, &max, 4));
        assert!(!refuses_over_rev(second, Some(-1), 1, 25.0, &max, 4));
        assert!(!refuses_over_rev(
            Some(Gear::Neutral),
            Some(-1),
            3,
            80.0,
            &max,
            4
        ));
        assert!(!refuses_over_rev(None, None, 3, 80.0, &max, 4));
    }
}
