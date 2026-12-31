//! The vibration cues, played one at a time on the wheel's sine effect: slip
//! (a fine buzz near the front grip limit, a coarser
//! rumble when the rear slides, a wheelspin buzz from the game's wheel slip), engine and drivetrain (engine buzz with RPM,
//! shift kick, rev limiter, stall shudder), and the impact thump, road texture and
//! braking cues from their own modules.

use super::braking::{BUZZ_HZ, LOCK_HZ};
use super::impact::THUMP_HZ;
use super::types::{Cue, CueLevels};

/// Slip vibration: grip in use where the front buzz starts (full at 1.0), its strength and
/// frequency; the rear rumble's strength and frequency.
pub(super) const FRONT_VIB_START: f32 = 0.85;
const FRONT_VIB: f32 = 0.15;
pub(super) const FRONT_VIB_HZ: f32 = 40.0;
pub(super) const REAR_VIB: f32 = 0.25;
const REAR_VIB_HZ: f32 = 15.0;
/// Wheelspin: the game's wheel slip level where the vibration starts and is full (part
/// throttle reads 0.2-0.5, launches 0.75-1.0, real spin up to 5), the least throttle, and
/// the vibration's strength and frequency.
const SPIN_START: f32 = 1.5;
const SPIN_FULL: f32 = 5.0;
const SPIN_THROTTLE: f32 = 0.3;
pub(super) const SPIN_VIB: f32 = 0.2;
const SPIN_HZ: f32 = 25.0;
/// The road texture's strongest buzz (it only plays when no slip cue is active) and its
/// frequency.
pub(super) const ROAD_VIB: f32 = 0.12;
const ROAD_HZ: f32 = 30.0;
/// Flat tires are noisier: the road texture and wheelspin vibrations are this much stronger
/// with any tire flat.
pub(super) const FLAT_NOISE: f32 = 1.4;
/// Stalled engine (manual gearbox): a slow sawtooth shudder as it dies, and the starter's
/// faster, lighter one while it cranks (both [`Cue::waveform`] saw).
pub(super) const STALL_VIB: f32 = 0.3;
const STALL_HZ: f32 = 5.0;
pub(super) const CRANK_VIB: f32 = 0.2;
const CRANK_HZ: f32 = 8.0;
/// Rev limiter: RPM fraction where the shudder starts (steady, a sawtooth like the stall's, at a
/// higher frequency), its strength and frequency. Just below where cars sit at the limiter.
const LIMITER_START: f32 = 0.93;
pub(super) const LIMITER_VIB: f32 = 0.2;
pub(super) const LIMITER_HZ: f32 = 18.0;
/// Engine buzz: strength and frequency at idle and at max RPM, linear in the RPM fraction
/// between; times the `ffb.engine_buzz` setting.
const ENGINE_VIB: (f32, f32) = (0.02, 0.05);
const ENGINE_HZ: (f32, f32) = (25.0, 60.0);
/// Shift kick: least speed (m/s; selecting a gear at a standstill gives none), the pulse's
/// strength (times the `ffb.shift_kick` setting), frequency and decay time constant (s).
const SHIFT_MIN_SPEED: f32 = 1.0;
pub(super) const SHIFT_VIB: f32 = 0.3;
const SHIFT_HZ: f32 = 12.0;
const SHIFT_TAU: f32 = 0.06;
/// Vibration below this counts as none: the engine buzz plays under it, and the decaying
/// thump and shift kick are cut to 0 there (an exponential decay never reaches 0, and its
/// tail would keep the buzz off for seconds).
pub(super) const CUE_FLOOR: f32 = 1e-3;

/// The front buzz, 0..`FRONT_VIB`, from the grip in use.
pub(super) fn front_buzz(grip_use: f32) -> f32 {
    FRONT_VIB * ((grip_use - FRONT_VIB_START) / (1.0 - FRONT_VIB_START)).clamp(0.0, 1.0)
}

/// How much of the game's wheel slip counts as wheelspin, 0..1: only on the throttle and on
/// the ground.
pub(super) fn wheelspin(wheel_slip: f32, throttle: f32, in_air: bool) -> f32 {
    if throttle > SPIN_THROTTLE && !in_air {
        ((wheel_slip - SPIN_START) / (SPIN_FULL - SPIN_START)).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The rev limiter's shudder at `rpm_fraction`, before its switch; none when stalled.
pub(super) fn limiter(stalled: bool, rpm_fraction: Option<f32>) -> f32 {
    if !stalled && rpm_fraction.is_some_and(|r| r >= LIMITER_START) {
        LIMITER_VIB
    } else {
        0.0
    }
}

/// Engine buzz at `rpm_fraction` (0 idle .. 1 max RPM): strength (before the setting) and
/// frequency, Hz.
pub(super) fn engine_buzz(rpm_fraction: f32) -> (f32, f32) {
    let t = rpm_fraction.clamp(0.0, 1.0);
    (
        ENGINE_VIB.0 + (ENGINE_VIB.1 - ENGINE_VIB.0) * t,
        ENGINE_HZ.0 + (ENGINE_HZ.1 - ENGINE_HZ.0) * t,
    )
}

/// Each cue's frequency, Hz; the engine buzz's follows `rpm_fraction` (idle without one).
pub(super) fn cue_hz(rpm_fraction: Option<f32>) -> CueLevels {
    CueLevels {
        front_buzz: FRONT_VIB_HZ,
        rear_rumble: REAR_VIB_HZ,
        wheelspin: SPIN_HZ,
        thump: THUMP_HZ,
        road: ROAD_HZ,
        stall: STALL_HZ,
        engine: engine_buzz(rpm_fraction.unwrap_or(0.0)).1,
        shift: SHIFT_HZ,
        limiter: LIMITER_HZ,
        crank: CRANK_HZ,
        brake: BUZZ_HZ,
        lockup: LOCK_HZ,
    }
}

/// The cue strengths this frame, each after its switch (and the flat-tire noise).
pub(super) struct Cues {
    pub front: f32,
    pub rear: f32,
    pub spin: f32,
    pub thump: f32,
    pub stall: f32,
    pub crank: f32,
    pub limiter: f32,
    pub road: f32,
    pub shift: f32,
    pub brake: f32,
    pub lockup: f32,
}

/// The cue playing: its strength, frequency and kind.
pub(super) type Playing = (f32, f32, Cue);

impl Cues {
    /// The strongest cue (one vibration at a time). The road texture only plays when no slip
    /// cue is active, so it can't hide their onsets.
    pub(super) fn strongest(&self) -> Playing {
        let slipping = [self.front, self.rear, self.spin, self.brake, self.lockup]
            .iter()
            .any(|&level| level > 0.0);
        [
            (self.front, FRONT_VIB_HZ, Cue::FrontBuzz),
            (self.rear, REAR_VIB_HZ, Cue::RearRumble),
            (self.spin, SPIN_HZ, Cue::Wheelspin),
            (self.thump, THUMP_HZ, Cue::Thump),
            (self.stall, STALL_HZ, Cue::Stall),
            (self.crank, CRANK_HZ, Cue::Crank),
            (self.limiter, LIMITER_HZ, Cue::Limiter),
            (if slipping { 0.0 } else { self.road }, ROAD_HZ, Cue::Road),
            (self.shift, SHIFT_HZ, Cue::Shift),
            (self.brake, BUZZ_HZ, Cue::Brake),
            (self.lockup, LOCK_HZ, Cue::Lockup),
        ]
        .into_iter()
        .fold((0.0, FRONT_VIB_HZ, Cue::None), |best, cue| {
            if cue.0 > best.0 { cue } else { best }
        })
    }
}

/// Engine buzz, the background: it replaces only the road texture, and only when stronger,
/// so smooth roads' light floor doesn't silence it; any other cue wins. None when stalled or
/// the engine is off. `setting` is `ffb.engine_buzz`, `switch` its category (0 or 1). Returns
/// the cue playing and the buzz (0 unless it plays).
pub(super) fn with_engine(
    playing: Playing,
    stalled: bool,
    rpm_fraction: Option<f32>,
    setting: f32,
    switch: f32,
) -> (Playing, f32) {
    let (vibration, _, cue) = playing;
    if (vibration < CUE_FLOOR || cue == Cue::Road)
        && !stalled
        && let Some(rpm) = rpm_fraction
    {
        let (level, hz) = engine_buzz(rpm);
        let buzz = level * setting * switch;
        if buzz > 0.0 && buzz >= vibration {
            return ((buzz, hz, Cue::Engine), buzz);
        }
    }
    (playing, 0.0)
}

/// The shift kick: the last engaged gear (neutral skipped) and the decaying pulse.
#[derive(Default)]
pub(super) struct ShiftKick {
    last_gear: Option<i32>,
    level: f32,
}

impl ShiftKick {
    /// Shift kick, 0..`SHIFT_VIB`: a pulse when the engaged gear changes while moving faster
    /// than `SHIFT_MIN_SPEED`, decaying over `SHIFT_TAU`. Neutral (-1) is skipped, so 2-N-3
    /// is one shift and 1-N-1 none; an unknown gear forgets the last one. Tracked whether or
    /// not the gate is open, so a shift isn't replayed when it opens.
    pub(super) fn update(&mut self, gear: Option<i32>, speed: f32, dt: f32) -> f32 {
        self.level *= (-dt / SHIFT_TAU).exp();
        if self.level < CUE_FLOOR {
            self.level = 0.0;
        }
        match gear {
            None => self.last_gear = None,
            Some(-1) => {}
            Some(gear) => {
                if self.last_gear.is_some_and(|last| last != gear) && speed.abs() > SHIFT_MIN_SPEED
                {
                    self.level = SHIFT_VIB;
                }
                self.last_gear = Some(gear);
            }
        }
        self.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_buzz_rises_with_rpm() {
        let (idle, idle_hz) = engine_buzz(0.0);
        let (max, max_hz) = engine_buzz(1.0);
        assert_eq!((idle, idle_hz), (ENGINE_VIB.0, ENGINE_HZ.0));
        assert_eq!((max, max_hz), (ENGINE_VIB.1, ENGINE_HZ.1));
        let (mid, mid_hz) = engine_buzz(0.5);
        assert!(idle < mid && mid < max && idle_hz < mid_hz && mid_hz < max_hz);
    }

    #[test]
    fn shift_kick_on_engaged_gear_changes_while_moving() {
        let dt = 0.016;
        let mut kick = ShiftKick::default();
        // The first gear seen doesn't kick; a change at speed does, then decays.
        assert_eq!(kick.update(Some(1), 10.0, dt), 0.0);
        let first = kick.update(Some(2), 10.0, dt);
        assert_eq!(first, SHIFT_VIB);
        let mut last = first;
        for _ in 0..30 {
            last = kick.update(Some(2), 10.0, dt);
        }
        assert!(last < 0.01, "{last}");
        // Through neutral: 2-N-3 is one shift, 3-N-3 none.
        let mut kick = ShiftKick::default();
        kick.update(Some(2), 10.0, dt);
        assert_eq!(kick.update(Some(-1), 10.0, dt), 0.0);
        assert_eq!(kick.update(Some(3), 10.0, dt), SHIFT_VIB);
        let mut kick = ShiftKick::default();
        kick.update(Some(3), 10.0, dt);
        kick.update(Some(-1), 10.0, dt);
        assert_eq!(kick.update(Some(3), 10.0, dt), 0.0);
        // At a standstill, and after the gear was unknown: none.
        let mut kick = ShiftKick::default();
        kick.update(Some(0), 0.0, dt);
        assert_eq!(kick.update(Some(1), 0.0, dt), 0.0);
        kick.update(None, 10.0, dt);
        assert_eq!(kick.update(Some(2), 10.0, dt), 0.0);
    }
}
