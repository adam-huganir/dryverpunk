//! Manual gearbox, first version (docs/tasks/09-manual-gearbox.md): the H-shifter selects the
//! gear by writing the transmission state the memory scan found (docs/internals/memory-scan.md):
//!
//! - `[vehicle+0xbc8]+0x1c4` target gear: the last real gear, also in neutral (the game
//!   indexes a gear table with it; writing −1 while moving crashed), except −1 during the
//!   standstill hold below (only from under 0.3 m/s, at most 1 m/s);
//! - `[vehicle+0xbc8]+0x1c8` engaged gear: the gear while driving, −1 for neutral or with the
//!   clutch in (the game does this during every shift; tested safe).
//!
//! The game's automatic must be off (the CET mod turns on `Vehicle/BlockChangeGear` while
//! this is enabled): otherwise its shift attempts fight the writes and surge the car.
//!
//! Clutch: the clutch pedal past its bite setting (half by default), or an automatic clutch while braking hard or
//! braking near a stop (each gear holds a minimum speed, so a stop needs the clutch in). Strict
//! clutch turns the automatic clutch off (below).
//!
//! Stall: the game holds each gear's minimum speed (TweakDB `minSpeed`) whatever the throttle,
//! so 6th from a stop launched the car. Instead, in 2nd or higher with the clutch out below
//! that gear's stall speed (the stall share of its minimum speed, half by default; the full
//! minimum with strict clutch) the
//! engine stalls: the gear is disengaged (no push), the throttle
//! gives nothing and the FFB plays a low shudder (ffb.rs). Shifting down to a gear the speed
//! allows (1st always does), or the clutch, ends it. Nothing is latched.
//!
//! Pedals (lib.rs, [`route_pedals`]): the game's inputs mean different things by direction:
//! while it counts the car as reversing, decelerate drives backward and accelerate brakes. So
//! the throttle goes to decelerate in R and to accelerate otherwise; the brake goes to
//! decelerate rolling forward and to accelerate rolling backward. The game's own `isReversing`
//! can't choose: the brake pressed at a standstill sets it (it means "reverse" there).
//!
//! Hold: stopped, the game only holds a car with target gear −1 (on the automatic it sits at
//! exactly 0; with a real target gear even full brake left a steady ~0.1 m/s creep and let
//! the car turn in place). So once under [`HOLD_SPEED`] with the gear disengaged and the brake
//! or handbrake on, the target gear is written −1 (the engaged gear is −1 already, and is
//! written first); the brake keeps braking until the car is under [`STOPPED_SPEED`], then
//! sends nothing (decelerate at a standstill only revs). The hold stays until the brake and handbrake are both released, the
//! gear engages or the car passes [`HOLD_RELEASE_SPEED`]: a first version also ended it above
//! `HOLD_SPEED`, and with the car sitting at 0.29–0.30 m/s the target gear flipped several
//! times a second. Released, the target gear is the selected one again and neutral rolls
//! freely. If the gearbox stops writing during a hold (alt-tab, out of the car, no wheel), the
//! held transmission gets its real target gear back at once. Target −1 crashed the game while
//! moving (speed not recorded), hence the low thresholds.
//!
//! Handbrake: without strict clutch, near a stop it also disengages the gear (like the
//! brake's automatic clutch), so in 1st the handbrake holds the car instead of the gear
//! pulling it. With strict clutch it stalls instead (below).
//!
//! Strict clutch (`Inputs::strict_clutch`, setting): no clutch assists, so the clutch pedal
//! is needed to stop. Braking or the handbrake in gear with the clutch out and no throttle
//! stalls under that gear's stall speed (its full minimum speed, at least
//! [`STOP_STALL_FLOOR`]), in any gear (1st and R too); a gear also stalls below its full
//! minimum speed (else the stall share). The throttle keeps the engine running against the
//! brakes, so a hill start on the handbrake works. Once stopped, a stop stall is silent (the
//! engine is off; the shudder only plays while the car slows), so waiting at a light in gear
//! doesn't buzz. Deliberately mild, like every stall here: nothing latches and there's no
//! restart, so the clutch, neutral, the throttle or letting go of the brake ends it at once.
//!
//! Game 2.5 only. Before each write the current values are read back and must look like
//! gears; if not (other build, other vehicle type), nothing is written and the status says why.

use std::time::{Duration, Instant};

use dryverpunk_core::wheel::Gear;

use crate::memscan::{looks_like_pointer, read, write};

// Offsets and what not to write: docs/internals/memory-layout.md#transmission.
// `[vehicle+0x5f8]+0x1e0` reached the same object on some loads but not after a reload.
const TRANSMISSION: usize = 0xbc8;
const TARGET_GEAR: usize = 0x1c4;
const ENGAGED_GEAR: usize = 0x1c8;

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
    /// A paddle shift just happened ([`Sequential::dip`]): the gear is out for a moment,
    /// like the clutch.
    pub shift_dip: bool,
}

/// How long a paddle shift holds the gear out (the clutch the paddles don't need).
const SHIFT_DIP: Duration = Duration::from_millis(150);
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
}

impl Default for Sequential {
    fn default() -> Self {
        Sequential {
            gear: Gear::Neutral,
            up_held: false,
            down_held: false,
            last_h: None,
            shifted_at: None,
        }
    }
}

impl Sequential {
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
        if let Some(h) = h
            && self.last_h != Some(h)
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

    /// A paddle shift happened within [`SHIFT_DIP`].
    pub fn dip(&self, now: Instant) -> bool {
        self.shifted_at
            .is_some_and(|t| now.saturating_duration_since(t) < SHIFT_DIP)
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
    /// `last`: the gearbox's last real gear ([`Gearbox::last_gear`], kept through neutral and
    /// set by the paddles too).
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
    fn stall_share(&self) -> f32 {
        if self.strict_clutch {
            1.0
        } else {
            self.stall_share
        }
    }
}

pub struct Gearbox {
    /// Last real gear selected (0 reverse, 1..); the target gear while in neutral.
    last_gear: i32,
    pub status: String,
    /// The gear the shifter selects this tick (−1 neutral, 0 reverse, 1..), whatever is engaged
    /// (the clutch in or a stall engage neutral); `None` when the gearbox isn't reading the
    /// shifter. For the HUD.
    pub selected_gear: Option<i32>,
    /// Stalled this tick (see the module doc): no throttle, no engine FFB.
    pub stalled: bool,
    /// Stalled and the FFB plays the stall shudder: not for a stop stall once stopped.
    pub shudder: bool,
    /// Reverse selected and written this tick: the throttle drives with decelerate.
    pub reverse: bool,
    /// The gear was written this tick (the pedals are routed, [`route_pedals`]).
    pub active: bool,
    /// The car is held at a standstill this tick (target gear −1).
    pub holding: bool,
    /// The held transmission (its base address), to restore the target gear if writing stops.
    held_at: Option<usize>,
}

impl Default for Gearbox {
    fn default() -> Self {
        Gearbox {
            last_gear: 1,
            status: "off".into(),
            selected_gear: None,
            stalled: false,
            shudder: false,
            reverse: false,
            active: false,
            holding: false,
            held_at: None,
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
fn stall_speed(gear: i32, min_speeds: &[f32], share: f32) -> Option<f32> {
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
/// [`STOP_STALL_FLOOR`].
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
const STOPPED_SPEED: f32 = 0.05;

/// The game's (accelerate, decelerate) from the pedals: the throttle drives (decelerate in
/// R); the brake brakes against the direction of travel, and sends nothing once the car has
/// stopped. At a standstill decelerate means "drive backward": it revved the engine in a
/// forward gear and would drive the car in R (a light brake, under the automatic clutch's
/// 0.1, leaves the gear engaged). A stopped car with the brake over 0.1 is held instead
/// (target −1). While moving the brake keeps braking, also during a hold: target −1 keeps a
/// stopped car still but doesn't brake a moving one, and withholding the brake for the whole
/// hold let the car roll away downhill, end the hold over 1 m/s and start it again, about
/// once a second (`telemetry-20261126-212137.csv`).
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

fn read_i32(addr: usize) -> Option<i32> {
    let mut b = [0u8; 4];
    read(addr, &mut b).then(|| i32::from_le_bytes(b))
}

impl Gearbox {
    /// The last real gear selected (0 reverse, 1..), kept through neutral.
    pub fn last_gear(&self) -> i32 {
        self.last_gear
    }

    /// Write the selected gear for the player's car (game thread). Returns the engaged gear
    /// written (−1 neutral), or `None` when nothing was written.
    ///
    /// If the car was held (target −1) and nothing is written this tick (alt-tab, out of the
    /// car, no wheel, no gear table), the held transmission gets its real target gear back, so
    /// −1 can't stay in memory while the car starts rolling.
    pub fn update(&mut self, enabled: bool, vehicle: usize, input: &Inputs) -> Option<i32> {
        let held_at = self.held_at.take();
        let written = self.write_gear(enabled, vehicle, input);
        if written.is_none()
            && let Some(base) = held_at
            && read_i32(base + TARGET_GEAR) == Some(-1)
        {
            write(base + TARGET_GEAR, &self.last_gear.to_le_bytes());
        }
        written
    }

    fn write_gear(&mut self, enabled: bool, vehicle: usize, input: &Inputs) -> Option<i32> {
        self.selected_gear = None;
        self.stalled = false;
        self.shudder = false;
        self.reverse = false;
        self.active = false;
        let was_holding = std::mem::take(&mut self.holding);
        if !enabled {
            self.status = "off".into();
            return None;
        }
        if vehicle == 0 {
            self.status = "on, not driving".into();
            return None;
        }
        let Some(forward) = input.forward_gears.filter(|&n| n >= 1) else {
            self.status = "on, waiting for the car's gear table (CET)".into();
            return None;
        };
        let Some(shifter) = input.shifter else {
            self.status = "on, no wheel".into();
            return None;
        };

        // The transmission object, and a sanity check that both fields hold gears.
        let mut p = [0u8; 8];
        if !read(vehicle + TRANSMISSION, &mut p) || !looks_like_pointer(usize::from_le_bytes(p)) {
            self.status = "on, transmission pointer not found (not written)".into();
            return None;
        }
        let base = usize::from_le_bytes(p);
        let looks_like_gear = |v: Option<i32>| v.is_some_and(|g| (-1..=forward).contains(&g));
        let (target, engaged) = (read_i32(base + TARGET_GEAR), read_i32(base + ENGAGED_GEAR));
        if !looks_like_gear(target) || !looks_like_gear(engaged) {
            self.status =
                format!("on, unexpected transmission values {target:?} {engaged:?} (not written)");
            return None;
        }

        let selected = match shifter {
            Gear::Reverse => Some(0),
            Gear::Neutral => None,
            Gear::Forward(n) => Some(i32::from(n).min(forward)),
        };
        self.selected_gear = Some(selected.unwrap_or(-1));
        if let Some(g) = selected {
            self.last_gear = g;
        }
        // In neutral the last gear may be from a car with more gears: keep it in this car's range.
        self.last_gear = self.last_gear.min(forward);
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
        let engaged = if selected.is_some() && !clutch_in && !stalled {
            self.last_gear
        } else {
            -1
        };

        let holding = holds(was_holding, engaged, braking, input.speed);
        let target = if holding { -1 } else { self.last_gear };

        // Never target −1 with a gear engaged, even between the two writes: into a hold the
        // engaged gear goes first, out of one the target does.
        let mut writes = [(TARGET_GEAR, target), (ENGAGED_GEAR, engaged)];
        if target == -1 {
            writes.reverse();
        }
        let ok = writes
            .iter()
            .all(|&(field, value)| write(base + field, &value.to_le_bytes()));
        // Only what was written takes effect (no throttle cut, shudder or hold otherwise).
        self.stalled = ok && stalled;
        // A stop stall goes quiet once stopped (module doc).
        self.shudder = self.stalled && !(stopped_in_gear && input.speed.abs() < STOPPED_SPEED);
        self.holding = ok && holding;
        if self.holding {
            self.held_at = Some(base);
        }
        self.reverse = ok && selected == Some(0);
        self.active = ok;
        let name = |g: i32| match g {
            -1 => "N".to_string(),
            0 => "R".to_string(),
            n => n.to_string(),
        };
        self.status = format!(
            "on, gear {} (engaged {}){}{}",
            name(self.last_gear),
            name(engaged),
            if clutch_in {
                if auto_clutch {
                    "  clutch auto"
                } else {
                    "  clutch in"
                }
            } else {
                ""
            },
            if ok { "" } else { "  WRITE FAILED" }
        );
        if self.holding {
            self.status += "  held";
        }
        if input.strict_clutch {
            self.status += "  strict";
        }
        if self.stalled && stopped_in_gear {
            self.status += "  STALLED (clutch in to stop)";
        } else if self.stalled {
            let stall = stall_speed(self.last_gear, input.min_speeds, input.stall_share())
                .unwrap_or(f32::NAN);
            self.status += &format!("  STALLED (needs {stall:.1} m/s; shift down)");
        }
        ok.then_some(engaged)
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
    use super::{SHIFT_DIP, Sequential};
    use dryverpunk_core::wheel::Gear;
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
    fn a_paddle_shift_dips_the_clutch_briefly() {
        let now = Instant::now();
        let mut s = Sequential::default();
        assert!(!s.dip(now));
        tap(&mut s, true, None, 0.0, now);
        assert!(s.dip(now + Duration::from_millis(50)));
        assert!(!s.dip(now + SHIFT_DIP));
        // An H-shifter move isn't a paddle shift.
        let mut h = Sequential::default();
        h.update(false, false, Some(Gear::Forward(2)), 5, 0.0, now);
        assert!(!h.dip(now));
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
    use super::{GearSpeeds, HighGears};
    use dryverpunk_core::wheel::Gear;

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
