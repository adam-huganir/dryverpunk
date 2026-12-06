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
//! Stall: the game holds each gear's minimum speed (TweakDB `minSpeed`) whatever the throttle,
//! so a high gear would launch the car from a stop. Instead, in 2nd or higher with the clutch
//! out below that gear's stall speed (the stall share of its minimum speed, half by default;
//! the full minimum with strict clutch) the engine stalls: the gear is disengaged (no push),
//! the throttle gives nothing and the FFB plays a low shudder. Shifting down to a
//! gear the speed allows (1st always does), or the clutch, ends it. Nothing is latched.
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
//! brakes, so a hill start on the handbrake works. Once stopped, a stop stall is silent (the
//! engine is off; the shudder only plays while the car slows), so waiting at a light in gear
//! doesn't buzz. Every stall is mild: nothing latches and there's no restart, so the clutch,
//! neutral, the throttle or letting go of the brake ends it at once.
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

/// What the gearbox needs each tick.
pub struct Inputs<'a> {
    /// H-shifter position, `None` without a wheel reading.
    pub shifter: Option<Gear>,
    /// Pedals 0..1 (NaN if not seen yet, which never counts as pressed).
    pub clutch: f32,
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
    /// Clutch pedal travel that counts as pressed (setting `gearbox.clutch_bite`).
    pub clutch_bite: f32,
    /// Share of a gear's minimum speed under which it stalls without strict clutch (setting
    /// `gearbox.stall_share`): some room to pull away or lug in a high gear. Between this and
    /// the full minimum the game's minimum-speed hold still pushes the car up.
    pub stall_share: f32,
    /// A paddle shift just happened ([`Sequential::dip`]) and the dip setting is over 0: the
    /// gear is out for a moment, like the clutch.
    pub shift_dip: bool,
    /// The selected gear isn't engaged yet and would over-rev the engine at this speed
    /// ([`over_revs`], setting `gearbox.over_rev_guard`): it stays out, like a gear that
    /// won't go in.
    pub over_rev: bool,
    /// The H-shifter moved into this gear without the clutch pedal (setting
    /// `gearbox.clutch_to_shift`): it stays out until the clutch is pressed.
    pub no_clutch: bool,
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
    shifted_at: Option<Instant>,
    /// The gear was taken over from the game ([`Sequential::adopt`]): the lever resting in
    /// neutral doesn't replace it on the first reading.
    adopted: bool,
}

impl Default for Sequential {
    fn default() -> Self {
        Sequential {
            gear: Gear::Neutral,
            up_held: false,
            down_held: false,
            last_h: None,
            shifted_at: None,
            adopted: false,
        }
    }
}

impl Sequential {
    /// Start from the gear the game is in (switching the manual gearbox on while driving),
    /// instead of neutral: it isn't a shift. The H-shifter resting in neutral keeps it; the
    /// lever in a gear, or any later move of it, sets the gear as usual.
    pub fn adopt(&mut self, gear: Gear) {
        self.gear = gear;
        self.adopted = true;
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
        now: Instant,
    ) -> Gear {
        let keeps_adopted = self.adopted && self.last_h.is_none() && h == Some(Gear::Neutral);
        if let Some(h) = h
            && self.last_h != Some(h)
            && !keeps_adopted
        {
            self.gear = h;
        }
        self.last_h = h;
        let before = self.gear;
        if up && !self.up_held {
            self.gear = next_up(self.gear, forward, speed);
        }
        if down && !self.down_held {
            self.gear = next_down(self.gear, speed);
        }
        (self.up_held, self.down_held) = (up, down);
        if self.gear != before {
            self.shifted_at = Some(now);
        }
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

    /// A paddle shift happened within `length` (setting `gearbox.paddle_dip_ms`; zero: never,
    /// the paddles go from gear to gear).
    pub fn dip(&self, now: Instant, length: Duration) -> bool {
        self.shifted_at
            .is_some_and(|t| now.saturating_duration_since(t) < length)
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
    let i = usize::try_from(gear - 1).ok()?;
    let top = max_speeds
        .get(i)
        .copied()
        .filter(|v| v.is_finite() && *v > 1.0)?;
    let top_rpm = max_rpms
        .get(i)
        .copied()
        .filter(|r| r.is_finite() && *r > idle)
        .unwrap_or(max);
    Some((speed.abs() / top * top_rpm).clamp(idle, max))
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
    usize::try_from(gear - 1)
        .ok()
        .and_then(|i| max_speeds.get(i).copied())
        .filter(|v| v.is_finite() && *v > 1.0)
        .is_some_and(|top| speed.abs() > limit * top)
}

/// Share of the engine's range the engine may turn over the matched speed before
/// [`revs_over`] counts it.
const REV_MATCH_MARGIN: f32 = 0.05;

/// The engine turns faster than the gear about to engage needs ([`matched_rpm`]): engaging
/// now would spin the driven wheels up to the engine instead of pulling the engine down, so
/// the throttle is cut meanwhile (`game/transmission.rs`). NaN (unknown) is never over.
pub fn revs_over(rpm: f32, matched: f32, (idle, max): (f32, f32)) -> bool {
    rpm > matched + REV_MATCH_MARGIN * (max - idle)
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
    /// The last decision on a car that has the higher gear, until [`HighGears::take_choice`]
    /// (for the log).
    choice: Option<HighChoice>,
}

/// One [`HighGears`] decision: lever position `pos` stood for gear `pos + 6` if all four
/// conditions held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HighChoice {
    pub pos: i32,
    pub last: i32,
    pub speed: f32,
    /// The last gear was next to the high gear.
    pub adjacent: bool,
    /// The high gear fits the speed.
    pub fits_high: bool,
    /// The lever's own gear fits the speed (then it wins).
    pub fits_low: bool,
    pub high: bool,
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
    /// `last`: the gearbox's last real gear (kept through neutral and set by the paddles too;
    /// see [`decide`]).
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
                    if high <= forward {
                        let c = HighChoice {
                            pos: i32::from(p),
                            last,
                            speed,
                            adjacent: (last - high).abs() == 1,
                            fits_high: speeds.fits(high, speed),
                            fits_low: speeds.fits(i32::from(p), speed),
                            high: false,
                        };
                        let high = c.adjacent && c.fits_high && !c.fits_low;
                        self.choice = Some(HighChoice { high, ..c });
                        if high { Gear::Forward(p + 6) } else { h }
                    } else {
                        h
                    }
                }
                other => other,
            });
        }
        self.gear.unwrap_or(h)
    }

    /// The decision made since the last call, if any (for the log).
    pub fn take_choice(&mut self) -> Option<HighChoice> {
        self.choice.take()
    }
}

/// The engine's speed with the drive disconnected (clutch pedal in, or neutral, while
/// rolling): the game keeps it tied to the wheels through the target gear, so the plugin
/// writes this instead (setting `gearbox.free_rev`). It follows the throttle between idle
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
    pub stalled: bool,
    /// The stall is strict clutch's stop stall.
    pub stopped_in_gear: bool,
    /// The car is held at a standstill (target −1).
    pub holding: bool,
}

/// Decide the gears for `shifter` on a car with `forward` gears. `last_gear` is the last real
/// gear selected (0 reverse, 1..), kept through neutral: updated to the selection, and kept in
/// this car's range. `was_holding`: the car was held last tick.
pub fn decide(
    shifter: Gear,
    forward: i32,
    last_gear: &mut i32,
    was_holding: bool,
    input: &Inputs,
) -> Decision {
    let selected = match shifter {
        Gear::Reverse => Some(0),
        Gear::Neutral => None,
        Gear::Forward(n) => Some(i32::from(n).min(forward)),
    };
    // A refused gear isn't the last gear: the target stays on the gear before it.
    let refused = input.over_rev || input.no_clutch;
    if let Some(g) = selected.filter(|_| !refused) {
        *last_gear = g;
    }
    // In neutral the last gear may be from a car with more gears: keep it in this car's range.
    *last_gear = (*last_gear).min(forward);
    // Without strict clutch the handbrake near a stop disengages too, so it wins over
    // 1st; with strict clutch it stalls instead (module doc).
    let braking = input.brake > CLUTCH_STOP_BRAKE || input.handbrake;
    let auto_clutch =
        !input.strict_clutch && clutch_assist(input.brake, input.handbrake, input.speed);
    let clutch_in = input.clutch > input.clutch_bite || auto_clutch || input.shift_dip;
    // Strict clutch: stopping in gear without the clutch stalls (module doc).
    let stopped_in_gear = input.strict_clutch
        && stop_stalls(
            selected,
            clutch_in,
            braking,
            input.throttle,
            input.speed,
            input.min_speeds,
        );
    let stalled = stopped_in_gear
        || stalls(
            selected,
            clutch_in,
            input.speed,
            input.min_speeds,
            input.stall_share(),
        );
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
        stopped_in_gear,
        holding,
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
    use super::{Sequential, matched_rpm, over_revs, revs_over};
    use crate::input::Gear;
    use std::time::{Duration, Instant};

    /// Press and release one paddle; returns the gear after the press.
    fn tap(s: &mut Sequential, up: bool, h: Option<Gear>, speed: f32, now: Instant) -> Gear {
        let gear = s.update(up, !up, h, 5, speed, now);
        s.update(false, false, h, 5, speed, now);
        gear
    }

    #[test]
    fn paddles_step_through_the_gears() {
        let now = Instant::now();
        let mut s = Sequential::default();
        assert_eq!(tap(&mut s, true, None, 0.0, now), Gear::Forward(1));
        assert_eq!(tap(&mut s, true, None, 5.0, now), Gear::Forward(2));
        // Held: one shift per press, not per tick.
        assert_eq!(s.update(true, false, None, 5, 5.0, now), Gear::Forward(3));
        assert_eq!(s.update(true, false, None, 5, 5.0, now), Gear::Forward(3));
        s.update(false, false, None, 5, 5.0, now);
        for _ in 0..5 {
            tap(&mut s, true, None, 20.0, now);
        }
        // The top gear stays.
        assert_eq!(s.update(false, false, None, 5, 20.0, now), Gear::Forward(5));
        for _ in 0..4 {
            tap(&mut s, false, None, 5.0, now);
        }
        assert_eq!(tap(&mut s, false, None, 5.0, now), Gear::Neutral);
    }

    #[test]
    fn reverse_only_near_a_stop() {
        let now = Instant::now();
        let mut s = Sequential::default();
        assert_eq!(tap(&mut s, false, None, 3.0, now), Gear::Neutral);
        assert_eq!(tap(&mut s, false, None, 0.2, now), Gear::Reverse);
        // Down from R does nothing; up to N only near a stop.
        assert_eq!(tap(&mut s, false, None, 0.0, now), Gear::Reverse);
        assert_eq!(tap(&mut s, true, None, -2.0, now), Gear::Reverse);
        assert_eq!(tap(&mut s, true, None, -0.5, now), Gear::Neutral);
    }

    #[test]
    fn the_h_shifter_sets_the_gear_when_it_moves() {
        let now = Instant::now();
        let mut s = Sequential::default();
        let third = Some(Gear::Forward(3));
        assert_eq!(
            s.update(false, false, third, 5, 10.0, now),
            Gear::Forward(3)
        );
        // A paddle goes on from the H-shifter's gear, though the lever still sits in 3rd.
        assert_eq!(tap(&mut s, true, third, 10.0, now), Gear::Forward(4));
        // Moving the lever to neutral is a change: neutral.
        let n = Some(Gear::Neutral);
        assert_eq!(s.update(false, false, n, 5, 10.0, now), Gear::Neutral);
        assert_eq!(tap(&mut s, true, n, 10.0, now), Gear::Forward(1));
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
        let now = Instant::now();
        let mut s = Sequential::default();
        s.adopt(Gear::Forward(3));
        // In the menu the paddles are only noted; still held on leaving, no shift.
        assert_eq!(s.hold(true, false), Gear::Forward(3));
        assert_eq!(s.update(true, false, None, 5, 20.0, now), Gear::Forward(3));
        assert_eq!(s.gear(), Gear::Forward(3));
        // Released and pressed again: a shift.
        s.update(false, false, None, 5, 20.0, now);
        assert_eq!(s.update(true, false, None, 5, 20.0, now), Gear::Forward(4));
    }

    #[test]
    fn a_paddle_shift_dips_the_clutch_briefly() {
        let now = Instant::now();
        let mut s = Sequential::default();
        let dip = Duration::from_millis(150);
        assert!(!s.dip(now, dip));
        tap(&mut s, true, None, 0.0, now);
        assert!(s.dip(now + Duration::from_millis(50), dip));
        assert!(!s.dip(now + dip, dip));
        // No dip set: gear to gear.
        assert!(!s.dip(now, Duration::ZERO));
        // An H-shifter move isn't a paddle shift.
        let mut h = Sequential::default();
        h.update(false, false, Some(Gear::Forward(2)), 5, 0.0, now);
        assert!(!h.dip(now, dip));
    }

    #[test]
    fn the_games_gear_is_kept_when_the_manual_gearbox_comes_on() {
        let now = Instant::now();
        let n = Some(Gear::Neutral);
        // Paddles only, and with the lever resting in neutral: 3rd stays, the paddles go on.
        for h in [None, n] {
            let mut s = Sequential::default();
            s.adopt(Gear::Forward(3));
            assert_eq!(s.update(false, false, h, 5, 20.0, now), Gear::Forward(3));
            assert!(!s.dip(now, Duration::from_millis(150)));
            assert_eq!(tap(&mut s, true, h, 20.0, now), Gear::Forward(4));
        }
        // The lever in a gear wins, and so does moving it later.
        let mut s = Sequential::default();
        s.adopt(Gear::Forward(3));
        let fifth = Some(Gear::Forward(5));
        assert_eq!(
            s.update(false, false, fifth, 5, 20.0, now),
            Gear::Forward(5)
        );
        assert_eq!(s.update(false, false, n, 5, 20.0, now), Gear::Neutral);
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
        assert!(revs_over(8500.0, 4000.0, range));
        assert!(!revs_over(4300.0, 4000.0, range));
        assert!(!revs_over(f32::NAN, 4000.0, range));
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
    fn the_high_gear_decision_is_kept_for_the_log() {
        let mut h = HighGears::default();
        let speeds = GearSpeeds {
            min: &[],
            max: &[10.0],
            stall_share: 0.5,
        };
        assert_eq!(
            h.update(Gear::Forward(1), 7, 6, 30.0, &speeds),
            Gear::Forward(7)
        );
        let c = h.take_choice().unwrap();
        assert!(c.high && c.adjacent && c.fits_high && !c.fits_low);
        assert_eq!((c.pos, c.last), (1, 6));
        assert_eq!(h.take_choice(), None);
        // After 4th the same move is 1st.
        let mut h = HighGears::default();
        assert_eq!(
            h.update(Gear::Forward(1), 7, 4, 30.0, &speeds),
            Gear::Forward(1)
        );
        assert!(!h.take_choice().unwrap().adjacent);
        // Six gears: nothing to decide.
        let mut h = HighGears::default();
        h.update(Gear::Forward(1), 6, 6, 30.0, &speeds);
        assert_eq!(h.take_choice(), None);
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
