//! The manual gearbox's writes into the player car's transmission
//! (docs/internals/memory-layout.md#transmission). The gear logic is in
//! `dryverpunk_core::gearbox`, which describes the target and engaged gears, the stall and
//! the hold.
//!
//! Game 2.5 only. Before each write the current values are read back and must look like
//! gears; if not (other build, other vehicle type), nothing is written and the status says why.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox::{
    Decision, Engine, EngineState, FreeRev, Inputs, REV_MATCH_MARGIN, REV_MATCH_SPEED, Refused,
    ShiftLift, StallCause, auto_start, decide, matched_rpm, rev_error,
};
use dryverpunk_core::input::Gear;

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

/// What rev matching needs (setting `gearbox.rev_match`).
pub struct Revs<'a> {
    /// The engine speed now, RPM (NaN if unknown).
    pub rpm: f32,
    /// Each forward gear's top speed (m/s) and top engine speed (RPM), 1st first.
    pub max_speeds: &'a [f32],
    pub max_rpms: &'a [f32],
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
    /// The engine, off after a stall until started again (`gearbox::Engine`); kept while
    /// nothing is written (alt-tab), started again by [`Gearbox::reset_engine`].
    engine: Engine,
    /// Stalling or stalled this tick (`gearbox::Engine`): no gear, no throttle, no engine FFB.
    pub stalled: bool,
    /// The FFB plays the stall shudder as the engine stalls, and the crank while the starter
    /// turns.
    pub shudder: bool,
    pub crank: bool,
    /// The throttle started the engine this tick (`gearbox::auto_start`): the caller sets the
    /// gear for the speed (`gearbox::gear_for_speed`).
    pub auto_started: bool,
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
    free_at: Option<Instant>,
    /// The engine speed written this tick while free-revving (RPM), for the log.
    pub free_rpm: Option<f32>,
    /// Since when a gear has waited for its engine speed (`REV_PRESEAT`), and whether it
    /// waits this tick.
    seat_since: Option<Instant>,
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
            engine: Engine::default(),
            stalled: false,
            shudder: false,
            crank: false,
            auto_started: false,
            reverse: false,
            active: false,
            holding: false,
            held_at: None,
            cut_throttle: false,
            throttle_scale: 1.0,
            cut_at: None,
            refused: None,
            lift: ShiftLift::default(),
            last_forward: 0,
            last_engaged: None,
            engaged_at: None,
            free: FreeRev::default(),
            free_at: None,
            free_rpm: None,
            seat_since: None,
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
    /// A running engine: for another car, or the manual gearbox switched on or off.
    pub fn reset_engine(&mut self) {
        self.engine = Engine::default();
    }

    /// The engine's state and what stalled it, whether or not the gearbox wrote this tick.
    pub fn engine_state(&self) -> EngineState {
        self.engine.state()
    }

    pub fn stall_cause(&self) -> Option<StallCause> {
        self.engine.cause()
    }

    /// The engine is off after a stall, whether or not the gearbox wrote this tick.
    pub fn engine_off(&self) -> bool {
        self.engine.off()
    }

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
    ///
    /// `start`: the engine start input this tick (`gearbox::Engine::update`).
    pub fn update(
        &mut self,
        enabled: bool,
        vehicle: usize,
        start: bool,
        input: &Inputs,
        revs: Option<&Revs>,
    ) -> Option<i32> {
        let held_at = self.held_at.take();
        let written = self.write_gear(enabled, vehicle, start, input, revs);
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
        start: bool,
        input: &Inputs,
        revs: Option<&Revs>,
    ) -> Option<i32> {
        self.cut_throttle = false;
        self.refused = None;
        self.free_rpm = None;
        self.selected_gear = None;
        self.stalled = false;
        self.shudder = false;
        self.crank = false;
        self.auto_started = false;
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
            was_holding,
            self.engine.off() || self.engine.stalling(),
            input,
        );
        // The gear that is in, or goes in when the clutch comes out, and the engine speed it
        // needs at this road speed.
        let matched = revs.and_then(|r| {
            d.selected
                .filter(|g| *g >= 1 && input.speed >= REV_MATCH_SPEED && !d.stalled)
                .and_then(|g| matched_rpm(g, input.speed, r.max_speeds, r.max_rpms, r.range))
        });
        // A gear coming in from neutral or the clutch: its engine speed first (`REV_PRESEAT`).
        self.preseat = false;
        match (revs, matched) {
            (Some(r), Some(m)) if d.engaged >= 1 && self.last_engaged == Some(-1) => {
                let now = Instant::now();
                let since = *self.seat_since.get_or_insert(now);
                let off = rev_error(r.rpm, m, r.range).abs() > REV_MATCH_MARGIN;
                if (off || !r.rpm.is_finite()) && now.saturating_duration_since(since) < REV_PRESEAT
                {
                    self.preseat = true;
                    d.engaged = -1;
                }
            }
            _ => self.seat_since = None,
        }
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
        if ok {
            let now = Instant::now();
            let free = d.clutch_in || d.selected.is_none();
            let auto = auto_start(input.strict_clutch, input.throttle);
            self.auto_started = self.engine.update(d.stall, free, start, auto, now) == Some(true);
            self.shudder = self.engine.shudder();
            self.crank = self.engine.cranking();
        }
        self.stalled = ok && d.stalled;
        self.holding = ok && d.holding;
        if self.holding {
            self.held_at = Some(base);
        }
        self.reverse = ok && d.selected == Some(0);
        self.active = ok;
        self.refused = input.refused.filter(|_| ok && d.selected.is_some());
        if ok {
            self.rev_match(base, &d, input, revs, matched);
        }
        self.decision = Some(d);
        self.status = self.status_text(&d, ok, input);
        ok.then_some(d.engaged)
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
    ) {
        let now = Instant::now();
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
        let dt = self
            .free_at
            .replace(now)
            .map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32());
        let free = revs.free_rev
            && d.engaged == -1
            && !d.stalled
            && !d.holding
            && input.speed.abs() >= REV_MATCH_SPEED
            && input.clutch_in
            && d.selected.is_some();
        self.free_rpm = self
            .free
            .update(free, revs.rpm, input.throttle, revs.range, dt);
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
        // neutral.
        let lift = self
            .lift
            .update(d.selected, input.clutch_in, input.speed, now);
        // Free-revving, the throttle is the driver's (a blip before the clutch comes out).
        let over = (d.engaged == -1 || settling)
            && matched.is_some_and(|m| rev_error(revs.rpm, m, revs.range) > REV_MATCH_MARGIN);
        self.lifted = lift;
        self.cut_throttle = self.free_rpm.is_none() && (over || lift);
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
        if self.cut_throttle {
            status += "  rev match";
        }
        if self.free_rpm.is_some() {
            status += "  free rev";
        }
        // Stalled, the stall says why no gear is in.
        match self.refused.filter(|_| !self.stalled) {
            Some(Refused::NoClutch) => status += "  needs the clutch (not engaged)",
            Some(Refused::OverRev) => status += "  too fast for this gear (not engaged)",
            None => {}
        }
        if self.stalled {
            status += if self.engine.stalling() {
                "  STALLING"
            } else {
                "  STALLED"
            };
            status += match self.engine.cause() {
                Some(StallCause::Lug) => " (too slow for the gear)",
                Some(StallCause::Stop) => " (stopped without the clutch)",
                Some(StallCause::WrongWay) => " (rolling against the gear)",
                Some(StallCause::NoClutch) => " (shifted without the clutch)",
                None => "",
            };
            status += if self.engine.stalling() {
                ": clutch in or neutral to save it"
            } else if self.engine.cranking() {
                ", starting"
            } else if self.engine.off() && input.strict_clutch {
                ": clutch in or neutral, then start"
            } else if self.engine.off() {
                ": throttle to start"
            } else {
                ""
            };
        }
        status
    }
}
