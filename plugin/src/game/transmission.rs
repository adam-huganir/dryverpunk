//! The manual gearbox's writes into the player car's transmission
//! (docs/internals/memory-layout.md#transmission). The gear logic is in
//! `dryverpunk_core::gearbox`, which describes the target and engaged gears, the stall and
//! the hold.
//!
//! Game 2.5 only. Before each write the current values are read back and must look like
//! gears; if not (other build, other vehicle type), nothing is written and the status says why.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox::{
    Decision, FreeRev, GearBands, HOLD_UNDER, Inputs, REV_MATCH_MARGIN, REV_MATCH_SPEED, Refused,
    STOPPED_SPEED, ShiftLift, blip_throttle, blip_wait_ms, decide, engine_off_the_gears_speed,
    hold_throttle, matched_rpm, rev_error, stall_speed,
};
use dryverpunk_core::input::Gear;
use dryverpunk_core::signal::{Rate, Since};

use super::mem::{looks_like_pointer, read, write};

// Offsets and what not to write: docs/internals/memory-layout.md#transmission.
const TRANSMISSION: usize = 0xbc8;
const TARGET_GEAR: usize = 0x1c4;
const ENGAGED_GEAR: usize = 0x1c8;
/// The engine speed the game sets after a shift (RPM).
const SHIFT_RPM: usize = 0x1d0;

/// The throttle comes back over this long after a rev-matching cut ends.
const REV_MATCH_RAMP: Duration = Duration::from_millis(100);
/// After a gear engages, the engine speed it needs is written for this long: the game keeps
/// the last value written while the gear was out (free revving), whatever the road speed.
const REV_SEAT: Duration = Duration::from_millis(300);
/// A gear coming in from neutral or the clutch waits at most this long while its engine
/// speed is written first: the game takes the gear at the last speed written while the gear
/// was out (idle after a free rev off the throttle), and follows writes only while it is out.
const REV_PRESEAT: Duration = Duration::from_millis(80);
/// With the throttle closed (not over `REV_FALL_THROTTLE`) a gear waits this long for an
/// engine over its speed to fall to it. After 80 ms a Semimaru released from a 16 m/s² stop
/// took 3rd with the engine 17 to 22 points over and was pushed 0.6 to 1.3 m/s faster; the
/// engine falls about 40 points a second (G29, 2026-12-11).
const REV_FALL: Duration = Duration::from_millis(500);
const REV_FALL_THROTTLE: f32 = 0.1;
/// With a gear selected and the clutch pedal in, the throttle is cut while the engine is
/// over the gear's speed for this long at most: an upshift takes less, and past it the
/// driver is holding the clutch down and the engine is theirs to rev. The automatic clutch
/// has no such limit: nobody is holding a pedal, and an engine left to rev in neutral (the
/// throttle rolled on while trail braking keeps the hard-brake clutch open) would meet the
/// gear far over its speed.
const CLUTCH_CUT: Duration = Duration::from_millis(600);
/// The engine speed's rate of change is smoothed over this (seconds): the game can update
/// the engine speed less often than the plugin ticks.
const RPM_RATE_TAU: f32 = 0.04;

/// What rev matching needs (setting `gearbox.rev_match`).
pub struct Revs<'a> {
    /// The engine speed now, RPM (NaN if unknown).
    pub rpm: f32,
    /// Each forward gear's speed and engine-speed band, 1st first.
    pub bands: GearBands<'a>,
    /// The engine's `(idle, max)` RPM.
    pub range: (f32, f32),
    /// After a gear engages the throttle stays cut for at most this long while the engine is
    /// still over the matched speed (setting `gearbox.rev_match_ms`).
    pub settle: Duration,
    /// With a gear selected and the clutch pedal in, write a free-revving engine speed that
    /// follows the throttle (setting `gearbox.free_rev`).
    pub free_rev: bool,
}

pub struct Gearbox {
    /// The car the last gears below belong to: they start again in another car.
    vehicle: usize,
    /// Last real gear selected (0 reverse, 1..); the target gear while in neutral.
    last_gear: i32,
    pub status: String,
    /// The gear the shifter selects this tick (−1 neutral, 0 reverse, 1..), whatever is engaged
    /// (the clutch in or a stall engage neutral); `None` when the gearbox isn't reading the
    /// shifter. For the HUD.
    pub selected_gear: Option<i32>,
    /// Stalled this tick: no throttle, no engine FFB.
    pub stalled: bool,
    /// Stalled and the FFB plays the stall shudder: not for a stop stall once stopped.
    pub shudder: bool,
    /// Reverse selected and written this tick: the throttle drives with decelerate.
    pub reverse: bool,
    /// The gear was written this tick (the pedals are routed, `gearbox::route_pedals`).
    pub active: bool,
    /// The car is held at a standstill this tick (target gear −1).
    pub holding: bool,
    /// The held transmission (its base address), to restore the target gear if writing stops.
    held_at: Option<usize>,
    /// Rev matching cuts the throttle this tick: a gear is about to engage, or just did, with
    /// the engine over the speed that gear needs.
    pub cut_throttle: bool,
    /// The share of the throttle that passes, 0..1: 0 during a rev-matching cut, back to 1
    /// over `REV_MATCH_RAMP` after it.
    pub throttle_scale: f32,
    /// When the throttle was last cut.
    cut_at: Option<Instant>,
    /// The least throttle the game gets this tick, 0..1: a blip that brings the engine up to
    /// the selected gear's speed while the gear is out (`gearbox::blip_throttle`).
    pub blip: f32,
    /// The clutch pedal is down and the engine is kept near the selected gear's speed this
    /// tick (`gearbox::hold_throttle`, and the engine speed written as free rev's is).
    pub hold: bool,
    /// Since when a gear has been selected and out (`CLUTCH_CUT`).
    out_since: Option<Instant>,
    /// The last tick, for the seconds between ticks.
    tick_at: Option<Instant>,
    /// How fast the engine speed is rising, as a share of its range per second
    /// (`gearbox::blip_throttle`).
    rpm_rate: Rate,
    /// The gear was out last tick because of the clutch pedal: let out, it goes in at once.
    pedal_out: bool,
    /// The automatic clutch was opened by a hard brake and stays open until it is released.
    brake_clutch: bool,
    /// Why the selected gear is refused this tick (`Inputs::refused`), if it is.
    pub refused: Option<Refused>,
    /// The throttle lift between H-shifter gears.
    lift: ShiftLift,
    /// The last forward gear engaged (0 none yet), kept through neutral: a lower gear
    /// selected next is a downshift.
    pub last_forward: i32,
    /// The engaged gear written last tick, to see a gear engage.
    last_engaged: Option<i32>,
    /// When a forward gear last engaged while moving.
    engaged_at: Option<Instant>,
    /// The free-revving engine speed with the drive disconnected (`Revs::free_rev`).
    free: FreeRev,
    /// The engine speed written this tick while free-revving (RPM), for the log.
    pub free_rpm: Option<f32>,
    /// The gear coming in that waits for its engine speed (`REV_PRESEAT`), with the engine
    /// under its speed or not, and since when: another gear, or the engine crossing the
    /// gear's speed, starts the wait again.
    seat: Since<(i32, bool)>,
    /// How long the gear coming in waits for the blip (`gearbox::blip_wait_ms`), set when it
    /// starts coming in with the engine under its speed; zero for no blip.
    blip_wait: Duration,
    /// The engine speed the gear coming in needs and the engine's, as shares of its range
    /// (for the status line).
    seat_rpm: Option<(f32, f32)>,
    pub preseat: bool,
    /// This tick's decision as written (after the pre-seat), for recordings; `None` when
    /// nothing was decided.
    pub decision: Option<Decision>,
    /// The shifter's gear as the gearbox got it (−1 neutral, 0 reverse, 1..), `None` without
    /// a wheel.
    pub shifter: Option<i32>,
    /// The transmission's target and engaged gears as read before this tick's write.
    pub game_gears: Option<(i32, i32)>,
    /// The engine speed the selected gear needs at this road speed (RPM), when rev matching
    /// applies.
    pub matched_rpm: Option<f32>,
    /// The throttle is lifted between H-shifter gears this tick ([`ShiftLift`]).
    pub lifted: bool,
}

impl Default for Gearbox {
    fn default() -> Self {
        Gearbox {
            vehicle: 0,
            last_gear: 1,
            status: "off".into(),
            selected_gear: None,
            stalled: false,
            shudder: false,
            reverse: false,
            active: false,
            holding: false,
            held_at: None,
            cut_throttle: false,
            throttle_scale: 1.0,
            cut_at: None,
            blip: 0.0,
            hold: false,
            out_since: None,
            tick_at: None,
            rpm_rate: Rate::default(),
            pedal_out: false,
            brake_clutch: false,
            refused: None,
            lift: ShiftLift::default(),
            last_forward: 0,
            last_engaged: None,
            engaged_at: None,
            free: FreeRev::default(),
            free_rpm: None,
            seat: Since::default(),
            blip_wait: Duration::ZERO,
            seat_rpm: None,
            preseat: false,
            decision: None,
            shifter: None,
            game_gears: None,
            matched_rpm: None,
            lifted: false,
        }
    }
}

fn read_i32(addr: usize) -> Option<i32> {
    let mut b = [0u8; 4];
    read(addr, &mut b).then(|| i32::from_le_bytes(b))
}

impl Gearbox {
    /// Write the selected gear for the player's car (game thread). Returns the engaged gear
    /// written (−1 neutral), or `None` when nothing was written.
    ///
    /// If the car was held (target −1) and nothing is written this tick (alt-tab, out of the
    /// car, no wheel, no gear table), the held transmission gets its real target gear back, so
    /// −1 can't stay in memory while the car starts rolling.
    ///
    /// `revs`: rev matching (`None` = off). When a forward gear engages above
    /// `REV_MATCH_SPEED`, the engine speed that gear needs at this road speed
    /// (`gearbox::matched_rpm`) is written into the game's post-shift RPM, as the game's
    /// automatic does on its own shifts; and while a gear is selected with the clutch in, or
    /// for `Revs::settle` after it engaged, the throttle is cut as long as the engine is
    /// over that speed, and comes back over `REV_MATCH_RAMP`. Without it the game takes the gear at the engine's speed (the
    /// limiter, after a shift at full throttle) and spins the driven wheels up to it.
    pub fn update(
        &mut self,
        enabled: bool,
        vehicle: usize,
        input: &Inputs,
        revs: Option<&Revs>,
    ) -> Option<i32> {
        let held_at = self.held_at.take();
        let written = self.write_gear(enabled, vehicle, input, revs);
        if written.is_none() {
            self.last_engaged = None;
            self.engaged_at = None;
            self.cut_at = None;
        }
        let now = Instant::now();
        if self.cut_throttle {
            self.cut_at = Some(now);
        }
        self.throttle_scale = self.cut_at.map_or(1.0, |t| {
            (now.saturating_duration_since(t).as_secs_f32() / REV_MATCH_RAMP.as_secs_f32())
                .clamp(0.0, 1.0)
        });
        if written.is_none()
            && let Some(base) = held_at
            && read_i32(base + TARGET_GEAR) == Some(-1)
        {
            write(base + TARGET_GEAR, &self.last_gear.to_le_bytes());
        }
        written
    }

    fn write_gear(
        &mut self,
        enabled: bool,
        vehicle: usize,
        input: &Inputs,
        revs: Option<&Revs>,
    ) -> Option<i32> {
        let now = Instant::now();
        let dt = self
            .tick_at
            .replace(now)
            .map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32());
        self.cut_throttle = false;
        self.blip = 0.0;
        self.hold = false;
        self.refused = None;
        self.free_rpm = None;
        self.selected_gear = None;
        self.stalled = false;
        self.shudder = false;
        self.reverse = false;
        self.active = false;
        self.decision = None;
        self.shifter = input.shifter.map(|g| match g {
            Gear::Neutral => -1,
            Gear::Reverse => 0,
            Gear::Forward(n) => i32::from(n),
        });
        self.game_gears = None;
        self.matched_rpm = None;
        self.lifted = false;
        let was_holding = std::mem::take(&mut self.holding);
        if !enabled {
            self.status = "off".into();
            return None;
        }
        if vehicle == 0 {
            self.status = "on, not driving".into();
            return None;
        }
        // Nothing carries over from the last car.
        if vehicle != self.vehicle {
            self.vehicle = vehicle;
            self.last_gear = 1;
            self.last_forward = 0;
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
        self.game_gears = target.zip(engaged);
        if !looks_like_gear(target) || !looks_like_gear(engaged) {
            self.status =
                format!("on, unexpected transmission values {target:?} {engaged:?} (not written)");
            return None;
        }

        let mut d = decide(
            shifter,
            forward,
            &mut self.last_gear,
            &mut self.brake_clutch,
            was_holding,
            input,
        );
        // The gear that is in, or goes in when the clutch comes out, and the engine speed it
        // needs at this road speed.
        let matched = revs.and_then(|r| {
            d.selected
                .filter(|g| *g >= 1 && input.speed >= REV_MATCH_SPEED && !d.stalled)
                .and_then(|g| matched_rpm(g, input.speed, &r.bands, r.range))
        });
        let rate = self.track_rpm(revs, dt);
        // A gear coming in from neutral or the automatic clutch, or a lower gear taken
        // straight from a higher one (the paddles): its engine speed first (`REV_PRESEAT`).
        // Not from the clutch pedal: a clutch let out connects at once, and the engine was
        // kept near the gear's speed while it was down (`rev_match`). Not with strict
        // clutch: no assists.
        self.preseat = false;
        let from_out = self.last_engaged == Some(-1) && !self.pedal_out;
        let down = self.last_engaged.is_some_and(|g| g > d.engaged);
        match (revs, matched) {
            (Some(r), Some(m)) if !input.strict_clutch && d.engaged >= 1 && (from_out || down) => {
                let error = rev_error(r.rpm, m, r.range);
                let under = error < 0.0;
                // Each gear gets its own wait (a quick 4 → 3 → 2 doesn't hand 2nd what is
                // left of 3rd's), and so does an engine that started over the gear's speed
                // and fell past it.
                if self.seat.update((d.engaged, under), now) {
                    self.blip_wait = Duration::from_millis(blip_wait_ms(-error));
                }
                let waited = self.seat.elapsed(now).unwrap_or_default();
                // Engine speed unknown (another game build): the short wait, as before.
                // Under the gear's speed: as long as the blip gets (none when it isn't far
                // under: the gear's own tug is light). What the blip hasn't made up by the
                // end is engine braking.
                // Over it with the pedals off (a hard stop the engine hasn't fallen from
                // yet): until the engine has fallen to it (`REV_FALL`).
                let wait = if !error.is_finite() {
                    REV_PRESEAT
                } else if under {
                    self.blip_wait
                } else if input.throttle > REV_FALL_THROTTLE {
                    REV_PRESEAT
                } else {
                    REV_FALL
                };
                if engine_off_the_gears_speed(error, rate) && waited < wait {
                    let span = r.range.1 - r.range.0;
                    self.seat_rpm = Some(((m - r.range.0) / span, (r.rpm - r.range.0) / span));
                    self.preseat = true;
                    d.engaged = -1;
                }
            }
            _ => self.seat.clear(),
        }
        self.pedal_out = input.clutch_in && d.engaged == -1;
        self.selected_gear = Some(d.selected.unwrap_or(-1));
        self.matched_rpm = matched;

        // Never target −1 with a gear engaged, even between the two writes: into a hold the
        // engaged gear goes first, out of one the target does.
        let mut writes = [(TARGET_GEAR, d.target), (ENGAGED_GEAR, d.engaged)];
        if d.target == -1 {
            writes.reverse();
        }
        let ok = writes
            .iter()
            .all(|&(field, value)| write(base + field, &value.to_le_bytes()));
        // Only what was written takes effect (no throttle cut, shudder or hold otherwise).
        self.stalled = ok && d.stalled;
        // A stop stall goes quiet once stopped (module doc).
        self.shudder = self.stalled && !(d.stopped_in_gear && input.speed.abs() < STOPPED_SPEED);
        self.holding = ok && d.holding;
        if self.holding {
            self.held_at = Some(base);
        }
        self.reverse = ok && d.selected == Some(0);
        self.active = ok;
        self.refused = input.refused.filter(|_| ok && d.selected.is_some());
        if ok {
            self.rev_match(base, &d, input, revs, matched, (now, dt));
        }
        self.decision = Some(d);
        self.status = self.status_text(&d, ok, input);
        ok.then_some(d.engaged)
    }

    /// How fast the engine speed is rising (shares of its range per second), from this
    /// tick's reading and the last, smoothed. 0 when it is unknown.
    fn track_rpm(&mut self, revs: Option<&Revs>, dt: f32) -> f32 {
        let share = revs.and_then(|r| {
            let span = r.range.1 - r.range.0;
            (span > 0.0).then(|| (r.rpm - r.range.0) / span)
        });
        self.rpm_rate.update(share, dt, RPM_RATE_TAU)
    }

    /// Rev matching for this tick's written gears ([`Gearbox::update`]). `matched`: the
    /// engine speed the selected gear needs, when rev matching applies.
    fn rev_match(
        &mut self,
        base: usize,
        d: &Decision,
        input: &Inputs,
        revs: Option<&Revs>,
        matched: Option<f32>,
        (now, dt): (Instant, f32),
    ) {
        let rate = self.rpm_rate.get();
        let engaging = d.engaged >= 1 && self.last_engaged != Some(d.engaged);
        self.last_engaged = Some(d.engaged);
        if d.engaged < 1 {
            self.engaged_at = None;
        } else {
            self.last_forward = d.engaged;
        }
        let Some(revs) = revs else { return };
        // Free rev: rolling with a gear selected and the clutch pedal in. Not in neutral (the
        // game revs the engine there itself), during the automatic clutch, a stall or the hold.
        let free = revs.free_rev
            && d.engaged == -1
            && !d.stalled
            && !d.holding
            && input.speed.abs() >= REV_MATCH_SPEED
            && input.clutch_in
            && d.selected.is_some();
        // A gear selected and out (the clutch in, the automatic clutch, or waiting above).
        let out = d.engaged == -1 && d.selected.is_some();
        if !out {
            self.out_since = None;
        }
        let out_for =
            out.then(|| now.saturating_duration_since(*self.out_since.get_or_insert(now)));
        let clutch_cut = out_for.is_some_and(|t| t < CLUTCH_CUT);
        // The clutch pedal down with a gear selected: the engine is kept near that gear's
        // speed, so the gear meets a matched engine the moment the clutch comes up (not with
        // strict clutch: no assists; not for a gear that is refused). The speed is written
        // as free rev's is, which the game follows while the gear is out; the driver's
        // throttle revs the engine above it once the clutch has been down for `CLUTCH_CUT`
        // (at once with free rev on).
        let span = revs.range.1 - revs.range.0;
        let hold = matched.filter(|_| {
            !input.strict_clutch
                && input.clutch_in
                && input.refused.is_none()
                && d.engaged == -1
                && !d.holding
                && span > 0.0
        });
        self.hold = hold.is_some();
        let pedal = if free || !clutch_cut {
            input.throttle
        } else {
            0.0
        };
        self.free_rpm = self.free.update(
            free || self.hold,
            revs.rpm,
            pedal,
            hold.map(|m| m - HOLD_UNDER * span),
            revs.range,
            dt,
        );
        if engaging && matched.is_some() {
            self.engaged_at = Some(now);
        }
        let since_engaged = self.engaged_at.map(|t| now.saturating_duration_since(t));
        let seating = d.engaged >= 1 && since_engaged.is_some_and(|t| t < REV_SEAT);
        // Free-revving: the driver's engine speed. As a gear goes in and just after: the
        // speed that gear needs.
        if let Some(rpm) = self
            .free_rpm
            .or(matched.filter(|_| seating || self.preseat))
        {
            // Only over a value that reads like an engine speed (another build otherwise).
            let mut b = [0u8; 4];
            if read(base + SHIFT_RPM, &mut b) && (0.0..=30_000.0).contains(&f32::from_le_bytes(b)) {
                write(base + SHIFT_RPM, &rpm.to_le_bytes());
            }
        }
        let settling = since_engaged.is_some_and(|t| t < revs.settle);
        // Between H-shifter gears without the clutch: lifted, so the engine doesn't rev up in
        // neutral. Not with strict clutch: it saves a shift made without the clutch.
        let lift = self.lift.update(
            d.selected,
            input.clutch_in,
            input.throttle,
            input.speed,
            now,
        );
        let lift = lift && !input.strict_clutch;
        let error = matched.map(|m| rev_error(revs.rpm, m, revs.range));
        // Free-revving, the throttle is the driver's (a blip before the clutch comes out).
        // With strict clutch a pressed clutch leaves the engine to the driver from the start.
        let auto_open = d.auto_clutch && !input.clutch_in;
        let out_cut = !input.strict_clutch && (auto_open || clutch_cut);
        let over = (out_cut || settling) && error.is_some_and(|e| e > REV_MATCH_MARGIN);
        self.lifted = lift;
        self.cut_throttle = !free && (over || lift);
        // A gear coming in with the engine under its speed (`preseat`): a throttle blip brings
        // it up, so the gear doesn't go in at idle and drag the driven wheels. Not while the
        // automatic clutch is open: the engine idles there, as a real one does, and a gear
        // that is refused gets none.
        if self.preseat && self.free_rpm.is_none() {
            self.blip = error.map_or(0.0, |e| blip_throttle(e, rate));
        } else if let (Some(m), Some(e)) = (hold, error) {
            // The clutch pedal down: the throttle too keeps the engine near the gear's speed,
            // for where the game follows the throttle and not the speed written above.
            self.blip = hold_throttle((m - revs.range.0) / span, e, rate);
            self.seat_rpm = Some(((m - revs.range.0) / span, (revs.rpm - revs.range.0) / span));
        }
    }

    fn status_text(&self, d: &Decision, ok: bool, input: &Inputs) -> String {
        let name = |g: i32| match g {
            -1 => "N".to_string(),
            0 => "R".to_string(),
            n => n.to_string(),
        };
        let mut status = format!(
            "on, gear {} (engaged {}){}{}",
            name(self.last_gear),
            name(d.engaged),
            if d.clutch_in {
                if d.auto_clutch {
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
            status += "  held";
        }
        if input.strict_clutch {
            status += "  strict";
        }
        if d.selected.is_none() {
            status += "  neutral";
        }
        if self.preseat {
            status += "  waiting for the engine speed";
            if let Some((needs, has)) = self.seat_rpm {
                status += &format!(" (needs {:.0}%, at {:.0}%)", needs * 100.0, has * 100.0);
            }
        }
        if self.hold {
            status += "  holding revs";
            if let Some((needs, has)) = self.seat_rpm {
                status += &format!(" (needs {:.0}%, at {:.0}%)", needs * 100.0, has * 100.0);
            }
        }
        if self.blip > 0.0 {
            status += "  blip";
        }
        if self.cut_throttle {
            status += "  rev match";
        }
        if self.free_rpm.is_some() && !self.hold {
            status += "  free rev";
        }
        match self.refused {
            Some(Refused::NoClutch) => status += "  needs the clutch (not engaged)",
            Some(Refused::OverRev) => status += "  too fast for this gear (not engaged)",
            None => {}
        }
        if self.stalled && d.stopped_in_gear {
            status += "  STALLED (clutch in to stop)";
        } else if self.stalled {
            let stall = stall_speed(self.last_gear, input.min_speeds, input.stall_share())
                .unwrap_or(f32::NAN);
            status += &format!("  STALLED (needs {stall:.1} m/s; shift down)");
        }
        status
    }
}
