//! Reading and writing the player vehicle's native `Transmission` struct at
//! `[vehicle + TRANSMISSION]` (docs/internals/memory-layout.md#transmission).
//!
//! [`read_state`] snapshots the inline `GearData[8]` table and live gear fields (`targetGear`,
//! `engagedGear`, `prevGear`) after checking the back-pointer to `vehicle` and value ranges.
//! [`Gearbox`] writes the manual gearbox's target/engaged gears and post-shift RPM; the gear
//! logic lives in `dryverpunk_core::gearbox`. Before each write the current values are read
//! back and must look like gears; if not, nothing is written and the status says why.

use std::time::{Duration, Instant};

use dryverpunk_core::drag::ROLLING_RESISTANCE;
use dryverpunk_core::gearbox::{
    Decision, Engine, EngineState, FreeRev, GearBands, Inputs, REV_MATCH_MARGIN, REV_MATCH_SPEED,
    Refused, SeatWait, ShiftCues, ShiftLift, StallCause, auto_start, blip_throttle, clutch_pull,
    decide, engine_off_the_gears_speed, gear_value, matched_rpm, rev_error, spins_past_stall,
    throttle_brakes,
};
use dryverpunk_core::input::Gear;
use dryverpunk_core::signal::Rate;
use red4ext_rs::PluginOps;

use super::clutch_hook;
use super::mem::{f32_at, i32_at, ptr_at, read, u8_at, write};
use super::offsets::{
    ENGAGED_GEAR, ENGINE, ENGINE_CLUTCH, ENGINE_MAX_RPM, ENGINE_MIN_RPM, ENGINE_RPM,
    GEAR_DATA_SIZE, GEAR_IS_REVERSE, GEAR_LINE_RPM, GEAR_LINE_SLOPE, GEAR_MAX_RPM, GEAR_MAX_SPEED,
    GEAR_MIN_RPM, GEAR_MIN_SPEED, GEAR_TORQUE_MUL, MAX_GEARS, NEUTRAL_BRAKE, PHYS_OWNER_B,
    PHYSICS_BEFORE_DATA, PHYSICS_DATA, PREV_GEAR, SHIFT_RPM, SHIFT_TIME, SHIFT_TIMER, TARGET_GEAR,
    TRANSMISSION, TRANSMISSION_GEAR_COUNT, TRANSMISSION_GEARS, TRANSMISSION_TIRE_RADIUS,
    TRANSMISSION_VEHICLE, WHEEL_COUNT, driven_wheel_spin,
};
use super::shift_sound;
use crate::Dryverpunk;
use crate::log::info;

/// Maximum forward gears stored in `Transmission::gears[8]` (index `0` is reverse).
pub const MAX_FORWARD_GEARS: usize = MAX_GEARS - 1;

/// Bytes read from `Transmission` in a single snapshot (through `PREV_GEAR`).
const SNAPSHOT_SIZE: usize = PREV_GEAR + 4;
const MAX_PLAUSIBLE_SPEED_MPS: f32 = 500.0;
const MAX_PLAUSIBLE_RPM: f32 = 30_000.0;
const MAX_PLAUSIBLE_TORQUE_MUL: f32 = 100.0;
const MAX_PLAUSIBLE_TIRE_RADIUS_M: f32 = 5.0;

/// Snapshot of the player vehicle's native `Transmission` state for one tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransmissionState {
    forward_count: usize,
    min_speeds: [f32; MAX_FORWARD_GEARS],
    max_speeds: [f32; MAX_FORWARD_GEARS],
    min_rpms: [f32; MAX_FORWARD_GEARS],
    max_rpms: [f32; MAX_FORWARD_GEARS],
    torque_muls: [f32; MAX_FORWARD_GEARS],
    /// Target gear (`+0x1C4`): `-1` neutral, `0` reverse, `1..=forward_count`.
    pub target_gear: i32,
    /// Engaged gear (`+0x1C8`): `-1` neutral/shifting, `0` reverse, `1..=forward_count`.
    pub engaged_gear: i32,
    /// Previous engaged gear (`+0x1CC`).
    pub prev_gear: i32,
    /// Driven tire radius cached on the transmission (m, `+0x1A0`).
    pub driven_tire_radius: f32,
}

impl TransmissionState {
    /// Number of forward gears (`1..=MAX_FORWARD_GEARS`).
    pub fn forward_count(&self) -> i32 {
        self.forward_count as i32
    }

    /// Forward gears' `minSpeed` (m/s), 1st first.
    pub fn min_speeds(&self) -> &[f32] {
        &self.min_speeds[..self.forward_count]
    }

    /// Forward gears' `maxSpeed` (m/s), 1st first.
    pub fn max_speeds(&self) -> &[f32] {
        &self.max_speeds[..self.forward_count]
    }

    /// Forward gears' `minEngineRPM`, 1st first.
    pub fn min_rpms(&self) -> &[f32] {
        &self.min_rpms[..self.forward_count]
    }

    /// Forward gears' `maxEngineRPM`, 1st first.
    pub fn max_rpms(&self) -> &[f32] {
        &self.max_rpms[..self.forward_count]
    }

    /// Forward gears' `torqueMultiplier`, 1st first.
    #[allow(dead_code)]
    pub fn torque_muls(&self) -> &[f32] {
        &self.torque_muls[..self.forward_count]
    }

    /// Forward gear `gear`'s `maxEngineRPM` (1st is `1`), if in range.
    pub fn gear_max_rpm(&self, gear: i32) -> Option<f32> {
        let index = usize::try_from(gear).ok()?.checked_sub(1)?;
        self.max_rpms().get(index).copied()
    }

    /// The gear the transmission is in or going into: `engaged_gear`, or `target_gear` while
    /// the automatic is mid-shift (`engaged_gear == -1` with a target gear set).
    pub fn live_gear(&self) -> i32 {
        if self.engaged_gear == -1 && self.target_gear >= 0 {
            self.target_gear
        } else {
            self.engaged_gear
        }
    }

    /// Forward gear to adopt when switching manual gearbox on while moving: prefers
    /// `engaged_gear`, falling back to `target_gear` if the automatic is mid-shift.
    pub fn adopt_gear(&self) -> Option<u8> {
        let gear = if self.engaged_gear >= 1 {
            self.engaged_gear
        } else if self.target_gear >= 1 {
            self.target_gear
        } else {
            return None;
        };
        u8::try_from(gear).ok()
    }
}

fn le_usize(buf: &[u8; SNAPSHOT_SIZE], off: usize) -> usize {
    usize::from_le_bytes(buf[off..off + 8].try_into().unwrap())
}

fn le_i32(buf: &[u8; SNAPSHOT_SIZE], off: usize) -> i32 {
    i32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn le_f32(buf: &[u8; SNAPSHOT_SIZE], off: usize) -> f32 {
    f32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn parse_snapshot(buf: &[u8; SNAPSHOT_SIZE], vehicle: usize) -> Option<TransmissionState> {
    if vehicle == 0 || le_usize(buf, TRANSMISSION_VEHICLE) != vehicle {
        return None;
    }
    let gear_count = le_i32(buf, TRANSMISSION_GEAR_COUNT);
    if !(2..=(MAX_GEARS as i32)).contains(&gear_count) {
        return None;
    }
    let forward_count = (gear_count - 1) as usize;
    let max_gear = gear_count - 1;
    let target_gear = le_i32(buf, TARGET_GEAR);
    let engaged_gear = le_i32(buf, ENGAGED_GEAR);
    let prev_gear = le_i32(buf, PREV_GEAR);
    if !(-1..=max_gear).contains(&target_gear)
        || !(-1..=max_gear).contains(&engaged_gear)
        || !(-1..=max_gear).contains(&prev_gear)
    {
        return None;
    }
    let driven_tire_radius = le_f32(buf, TRANSMISSION_TIRE_RADIUS);
    if !(driven_tire_radius.is_finite()
        && (0.0..=MAX_PLAUSIBLE_TIRE_RADIUS_M).contains(&driven_tire_radius))
    {
        return None;
    }
    // Index 0 is reverse (`Transmission::PrecomputeGears` sets `gears[0].isReverse = true`).
    if buf[TRANSMISSION_GEARS + GEAR_IS_REVERSE] != 1 {
        return None;
    }

    let mut min_speeds = [0.0; MAX_FORWARD_GEARS];
    let mut max_speeds = [0.0; MAX_FORWARD_GEARS];
    let mut min_rpms = [0.0; MAX_FORWARD_GEARS];
    let mut max_rpms = [0.0; MAX_FORWARD_GEARS];
    let mut torque_muls = [0.0; MAX_FORWARD_GEARS];

    for i in 0..forward_count {
        let entry = TRANSMISSION_GEARS + (i + 1) * GEAR_DATA_SIZE;
        if buf[entry + GEAR_IS_REVERSE] != 0 {
            return None;
        }
        let min_s = le_f32(buf, entry + GEAR_MIN_SPEED);
        let max_s = le_f32(buf, entry + GEAR_MAX_SPEED);
        let min_r = le_f32(buf, entry + GEAR_MIN_RPM);
        let max_r = le_f32(buf, entry + GEAR_MAX_RPM);
        let tq = le_f32(buf, entry + GEAR_TORQUE_MUL);
        if !(min_s.is_finite()
            && max_s.is_finite()
            && min_s >= 0.0
            && max_s >= min_s
            && max_s <= MAX_PLAUSIBLE_SPEED_MPS)
        {
            return None;
        }
        if !(min_r.is_finite()
            && max_r.is_finite()
            && min_r >= 0.0
            && max_r >= min_r
            && max_r <= MAX_PLAUSIBLE_RPM)
        {
            return None;
        }
        if !(tq.is_finite() && (0.0..=MAX_PLAUSIBLE_TORQUE_MUL).contains(&tq)) {
            return None;
        }
        min_speeds[i] = min_s;
        max_speeds[i] = max_s;
        min_rpms[i] = min_r;
        max_rpms[i] = max_r;
        torque_muls[i] = tq;
    }
    if max_speeds[0] <= 0.0 {
        return None;
    }

    Some(TransmissionState {
        forward_count,
        min_speeds,
        max_speeds,
        min_rpms,
        max_rpms,
        torque_muls,
        target_gear,
        engaged_gear,
        prev_gear,
        driven_tire_radius,
    })
}

/// Read and validate `[vehicle + TRANSMISSION]` in a single snapshot. Returns `None` when not
/// driving or when the pointer, back-pointer, gear table or gear indices don't match the
/// expected layout.
pub fn read_state(vehicle: usize) -> Option<TransmissionState> {
    if vehicle == 0 {
        return None;
    }
    let base = ptr_at(vehicle + TRANSMISSION)?;
    let mut buf = [0u8; SNAPSHOT_SIZE];
    if !read(base, &mut buf) {
        return None;
    }
    parse_snapshot(&buf, vehicle)
}

/// `SHIFT_TIMER` with no gear change running.
const SHIFT_IDLE: f32 = f32::MIN;
/// Clutch slip: under this share the clutch is open, and with less than this long left on
/// the timer (s) it is closed (the game closes it itself when the timer runs out).
const SLIP_OPEN: f32 = 0.02;
const SLIP_MIN_TIMER: f32 = 0.05;
/// A closed clutch slips again only with this long on the timer (s), so a pedal resting at the
/// edge doesn't flip the gear in and out.
const SLIP_REOPEN_TIMER: f32 = 0.08;
/// The clutch pulls the engine up to the gear's speed for at most this long after a gear
/// engages (`gearbox::clutch_pull`): a wheel locked later by the brakes isn't a clutch matter.
const CLUTCH_PULL_TIME: Duration = Duration::from_millis(1000);

/// The engine speed from the game's own gear line ([`driven_rpm`]) is trusted within this share
/// of the engine's range of the gear table's ([`matched_rpm`]): further off, the wheels are
/// locked or spinning, or it isn't what we think it is.
const GAME_LINE_TRUST: f32 = 0.2;

/// Wheel speeds are in rad/s, the gear lines in wheel RPM.
const RPM_PER_RAD_S: f32 = 60.0 / std::f32::consts::TAU;

/// The throttle comes back over this long after a rev-matching cut ends.
const REV_MATCH_RAMP: Duration = Duration::from_millis(100);
/// After a gear engages, the engine speed it needs is written for this long: the game keeps
/// the last value written while the gear was out (free revving), whatever the road speed.
const REV_SEAT: Duration = Duration::from_millis(300);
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
    /// The engine, off after a stall until started again (`gearbox::Engine`); kept while
    /// nothing is written (alt-tab), started again by [`Gearbox::reset_engine`].
    engine: Engine,
    /// Stalling or stalled this tick (`gearbox::Engine`): no gear, no throttle, no engine FFB.
    pub stalled: bool,
    /// For recordings: the selected gear's stall speed (m/s, NaN in neutral or unknown), what
    /// stalled the engine, and whether hill start assist holds the car with the brake let go.
    pub stall_speed: f32,
    pub stall_cause: Option<StallCause>,
    pub hill_start: bool,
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
    /// Transmission base address written on the previous tick, so deactivating from neutral can
    /// leave the transmission in vanilla's idle-neutral state (`target = -1, engaged = -1`).
    written_at: Option<usize>,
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
    /// Since when a gear has been selected and out (`CLUTCH_CUT`).
    out_since: Option<Instant>,
    /// The last tick, for the seconds between ticks.
    tick_at: Option<Instant>,
    /// How fast the engine speed is rising, as a share of its range per second
    /// (`gearbox::blip_throttle`).
    rpm_rate: Rate,
    /// The gear was out last tick because of the clutch pedal: let out, it goes in at once.
    pedal_out: bool,
    /// Clutch slip (setting `gearbox.clutch_slip`): how far the clutch pedal engages the
    /// clutch, 0..1 (`gearbox::clutch_share`); `None` with the setting off. Set by the caller
    /// before [`Gearbox::update`].
    pub clutch_share: Option<f32>,
    /// The clutch is slipping this tick, engaged this share: in the engine tick
    /// (`clutch_hook.rs`), or where that isn't hooked, written as the game's gear-change timer.
    pub slipping: Option<f32>,
    /// The half-engaged clutch dragged the engine down to where it dies ([`Gearbox::choked`]).
    choked: bool,
    /// The clutch held it down for too long ([`Gearbox::dead`]).
    dead: bool,
    /// The engine tick runs the clutch this tick.
    hooked: bool,
    /// The gear in came in from the clutch pedal, so its slip is the driver's.
    from_pedal: bool,
    /// The car and gear the clutch model's numbers were logged for.
    clutch_logged: (usize, i32),
    /// The gear-change timer was written and is to be put back when the slip ends.
    slip_live: bool,
    /// The clutch pulls a slow engine up to the gear's speed (setting `gearbox.clutch_pull`,
    /// experimental; `gearbox::clutch_pull`); while it slips, also with this off. Set by the
    /// caller before [`Gearbox::update`].
    pub clutch_pull: bool,
    /// The engine speed is being pulled up this tick (for the status line).
    pulling: bool,
    /// Game shift (setting `gearbox.game_shift`, experimental): a change between forward
    /// gears on the move is handed to the game's own gear change. Set by the caller before
    /// [`Gearbox::update`].
    pub game_shift: bool,
    /// The game is making the change into this gear: nothing is written until it is done.
    shift_live: Option<i32>,
    /// The game's own gear change is running this tick.
    pub game_shifting: bool,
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
    /// How long the gear coming in waits for its engine speed (`gearbox::SeatWait`).
    seat: SeatWait,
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
    /// The car rolls freely with no gear in (setting `gearbox.free_roll`). Set by the caller.
    pub free_roll: bool,
    /// The car whose neutral brake is off ([`NEUTRAL_BRAKE`]), and its own value.
    rolling: Option<(usize, f32)>,
    /// The car's own gear-change sound as a gear goes in (setting `gearbox.shift_sound`). Set
    /// by the caller before [`Gearbox::update`].
    pub shift_sound: bool,
    cues: ShiftCues,
    /// The car and gears the cues are for.
    cues_for: usize,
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
            stall_speed: f32::NAN,
            stall_cause: None,
            hill_start: false,
            shudder: false,
            crank: false,
            auto_started: false,
            reverse: false,
            active: false,
            holding: false,
            written_at: None,
            cut_throttle: false,
            throttle_scale: 1.0,
            cut_at: None,
            blip: 0.0,
            out_since: None,
            tick_at: None,
            rpm_rate: Rate::default(),
            pedal_out: false,
            clutch_share: None,
            slipping: None,
            choked: false,
            dead: false,
            hooked: false,
            from_pedal: false,
            clutch_logged: (0, 0),
            slip_live: false,
            clutch_pull: false,
            pulling: false,
            game_shift: false,
            shift_live: None,
            game_shifting: false,
            brake_clutch: false,
            refused: None,
            lift: ShiftLift::default(),
            last_forward: 0,
            last_engaged: None,
            engaged_at: None,
            free: FreeRev::default(),
            free_rpm: None,
            seat: SeatWait::default(),
            seat_rpm: None,
            preseat: false,
            decision: None,
            shifter: None,
            game_gears: None,
            matched_rpm: None,
            lifted: false,
            free_roll: true,
            rolling: None,
            shift_sound: true,
            cues: ShiftCues::default(),
            cues_for: 0,
        }
    }
}

/// Where `vehicle`'s [`NEUTRAL_BRAKE`] is, if its physics point back at it (a car that is gone
/// doesn't).
fn neutral_brake(vehicle: usize) -> Option<usize> {
    let physics = ptr_at(vehicle + PHYSICS_DATA - PHYSICS_BEFORE_DATA)?;
    (ptr_at(physics + PHYS_OWNER_B) == Some(vehicle)).then_some(physics + NEUTRAL_BRAKE)
}

/// The f32 at `addr`, if readable.
fn read_f32(addr: usize) -> Option<f32> {
    let mut b = [0u8; 4];
    read(addr, &mut b).then(|| f32::from_le_bytes(b))
}

/// The object `vehicle` points at from `offset`.
fn object(vehicle: usize, offset: usize) -> Option<usize> {
    (vehicle != 0).then(|| ptr_at(vehicle + offset)).flatten()
}

/// The engine speed (RPM) at which forward gear `gear` neither drives nor brakes the driven
/// wheels as they turn now: the game's own gear line at the driven wheels' mean speed, as its
/// engine works it out (docs/internals/memory-layout.md#transmission). `None` when anything
/// doesn't read right.
fn driven_rpm(vehicle: usize, gear: i32) -> Option<f32> {
    let record = object(vehicle, TRANSMISSION)?
        + TRANSMISSION_GEARS
        + usize::try_from(gear).ok().filter(|g| *g >= 1)? * GEAR_DATA_SIZE;
    let zero = read_f32(record + GEAR_LINE_RPM)?;
    let slope = read_f32(record + GEAR_LINE_SLOPE).filter(|s| s.is_finite() && *s > 0.0)?;
    let physics = object(vehicle, PHYSICS_DATA - PHYSICS_BEFORE_DATA)?;
    let count = usize::try_from(i32_at(physics + WHEEL_COUNT)?)
        .ok()
        .filter(|n| (1..=4).contains(n))?;
    let spin = driven_wheel_spin(physics, count, u8_at, read_f32)?;
    let rpm = zero + slope * RPM_PER_RAD_S * spin;
    rpm.is_finite().then_some(rpm)
}

/// `gearbox::clutch_pull` on the game's engine speed, with the clutch engaged `share`:
/// `slipping` up to the driven wheels' own speed in `gear` (else `matched`). Only over a value
/// that reads like an engine speed inside the engine's own range. Returns whether it was
/// written.
fn pull_engine(
    vehicle: usize,
    gear: i32,
    matched: f32,
    share: f32,
    slipping: bool,
    dt: f32,
) -> bool {
    let Some(engine) = object(vehicle, ENGINE) else {
        return false;
    };
    let at = |offset: usize| read_f32(engine + offset);
    let (Some(rpm), Some(min), Some(max)) =
        (at(ENGINE_RPM), at(ENGINE_MIN_RPM), at(ENGINE_MAX_RPM))
    else {
        return false;
    };
    let plausible = min > 0.0 && max > min && max < 30_000.0;
    if !plausible || !(min * 0.9..=max * 1.1).contains(&rpm) {
        return false;
    }
    let exact = driven_rpm(vehicle, gear)
        .filter(|rpm| slipping && (rpm - matched).abs() <= GAME_LINE_TRUST * (max - min));
    let (goal, margin) = exact.map_or((matched, REV_MATCH_MARGIN), |rpm| (rpm, 0.0));
    clutch_pull(rpm, goal.min(max), margin, share, (min, max), dt)
        .is_some_and(|rpm| write(engine + ENGINE_RPM, &rpm.to_le_bytes()))
}

/// The game's own clutch (0 open, 1 closed) and gear-change timer, for the status line and the
/// recordings while a clutch experiment is on. Read only.
fn game_clutch_text(vehicle: usize) -> Option<String> {
    let clutch = read_f32(object(vehicle, ENGINE)? + ENGINE_CLUTCH)?;
    let transmission = object(vehicle, TRANSMISSION)?;
    let time = read_f32(transmission + SHIFT_TIME)?;
    let timer = match read_f32(transmission + SHIFT_TIMER)? {
        t if t >= 0.0 => format!("{t:.3}"),
        _ => "idle".to_string(),
    };
    Some(format!("  game clutch {clutch:.2} timer {timer}/{time:.2}"))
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

    pub fn engine_cause(&self) -> Option<StallCause> {
        self.engine.cause()
    }

    /// The engine is off after a stall, whether or not the gearbox wrote this tick.
    pub fn engine_off(&self) -> bool {
        self.engine.off()
    }

    /// Write the selected gear for the player's car (game thread). Returns the engaged gear
    /// written (−1 neutral), or `None` when nothing was written.
    ///
    /// When writing stops after an active tick (manual off, autodrive, alt-tab, out of the car):
    /// - If the transmission is in idle neutral (`engaged == -1` and `shiftTimer <= 0`, matching
    ///   `Transmission::IsNeutralIdle`), `targetGear` is reset to `-1`. Leaving `targetGear == 1`
    ///   with `engagedGear == -1` locks out `Transmission::ChangeGear(1)` because it checks
    ///   `requestedGear != targetGear`.
    /// - Otherwise, if `targetGear == -1`, `last_gear` is restored so `Engine::Update` cannot
    ///   index `gears[-1]`.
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
        let prev_written_at = self.written_at.take();
        // Before this tick's writes: what the game made of the last ones.
        let game_clutch = (enabled
            && (self.game_shift || self.clutch_pull || self.clutch_share.is_some()))
        .then(|| game_clutch_text(vehicle))
        .flatten();
        let written = self.write_gear(enabled, vehicle, start, input, revs);
        if let Some(text) = game_clutch.filter(|_| written.is_some()) {
            self.status += &text;
        }
        if !self.hooked || written.is_none() {
            clutch_hook::release();
        }
        let free = self.free_roll
            && written.is_some()
            && self.decision.as_ref().is_some_and(Decision::rolls_free);
        self.roll(free.then_some(vehicle));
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
            && let Some(base) = prev_written_at
            && ptr_at(base + TRANSMISSION_VEHICLE) == Some(self.vehicle)
            && let (Some(target), Some(engaged)) =
                (i32_at(base + TARGET_GEAR), i32_at(base + ENGAGED_GEAR))
            && let Some(next_target) =
                release_target_gear(target, engaged, f32_at(base + SHIFT_TIMER), self.last_gear)
        {
            write(base + TARGET_GEAR, &next_target.to_le_bytes());
        }
        self.sound(vehicle, written.is_some());
        written
    }

    /// The game's own neutral brake while it is off (m/s²), for recordings.
    pub fn neutral_brake(&self) -> Option<f32> {
        self.rolling.map(|(_, value)| value)
    }

    /// Whether the clutch pulls the engine toward the gear's speed this tick, for recordings.
    pub fn pulling(&self) -> bool {
        self.pulling
    }

    /// Take the game's neutral brake off `car`, and put it back on the last one: the car then has
    /// the plugin's rolling resistance (`clutch_hook::roll`), or with no hook what is left of the
    /// game's brake. Its value says what the car's own is, so it is only written over a sane one,
    /// and back over ours.
    fn roll(&mut self, car: Option<usize>) {
        let ours = if clutch_hook::installed() {
            0.0
        } else {
            ROLLING_RESISTANCE
        };
        if let Some((last, value)) = self.rolling
            && car != Some(last)
        {
            let is_ours = |at: &usize| [0.0, ROLLING_RESISTANCE].contains(&f32_at(*at));
            if let Some(at) = neutral_brake(last).filter(is_ours) {
                write(at, &value.to_le_bytes());
            }
            self.rolling = None;
        }
        let Some(car) = car else { return };
        if let Some(at) = neutral_brake(car) {
            let value = f32_at(at);
            if value > ROLLING_RESISTANCE && value < 50.0 && write(at, &ours.to_le_bytes()) {
                self.rolling = Some((car, value));
            }
        }
        if let Some((_, value)) = self.rolling {
            self.status += &format!(
                "  rolls free (game's brake {value:.2} m/s² off, tires {ROLLING_RESISTANCE:.2})"
            );
        }
    }

    /// The car's own sound as a gear goes in. `active`: the gears were written this tick.
    fn sound(&mut self, vehicle: usize, active: bool) {
        if std::mem::replace(&mut self.cues_for, vehicle) != vehicle {
            self.cues = ShiftCues::default();
        }
        let shown = self.shown_gear().filter(|_| active);
        let Some(cue) = self.cues.update(shown).filter(|_| self.shift_sound) else {
            return;
        };
        let result = shift_sound::play(vehicle, cue);
        self.status += &if result.starts_with("played") {
            format!("  shift sound {}", if cue.up { "up" } else { "down" })
        } else {
            format!("  no shift sound: {result}")
        };
        info!(
            Dryverpunk::env(),
            "gear-change sound {} into {}: {result}",
            if cue.up { "up" } else { "down" },
            cue.gear
        );
    }

    fn write_gear(
        &mut self,
        enabled: bool,
        vehicle: usize,
        start: bool,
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
        self.slipping = None;
        self.hooked = false;
        // The hook says so afresh on each tick it runs: the stall it causes is the engine's to
        // keep (`gearbox::Engine`).
        self.dead = false;
        self.pulling = false;
        self.game_shifting = false;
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
        self.stall_speed = f32::NAN;
        self.stall_cause = None;
        self.hill_start = false;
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
            self.status = "on, transmission gear table unreadable".into();
            return None;
        };
        let Some(shifter) = input.shifter else {
            self.status = "on, no wheel".into();
            return None;
        };

        // The transmission object, its back-pointer, and a sanity check that both fields hold
        // gears.
        let Some(base) = ptr_at(vehicle + TRANSMISSION) else {
            self.status = "on, transmission pointer not found (not written)".into();
            return None;
        };
        if ptr_at(base + TRANSMISSION_VEHICLE) != Some(vehicle) {
            self.status = "on, transmission back-pointer mismatch (not written)".into();
            return None;
        }
        let looks_like_gear = |v: Option<i32>| v.is_some_and(|g| (-1..=forward).contains(&g));
        let (target, engaged) = (i32_at(base + TARGET_GEAR), i32_at(base + ENGAGED_GEAR));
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
            self.engine.off() || self.engine.stalling(),
            input,
        );
        self.choked &= d.stalled;
        if d.stall.is_some() && self.last_engaged.is_some_and(|g| g >= 1) {
            self.log_stall(input, &d);
        }
        // The gear that is in, or goes in when the clutch comes out, and the engine speed it
        // needs at this road speed.
        let matched = revs.and_then(|r| {
            d.selected
                .filter(|g| *g >= 1 && input.speed >= REV_MATCH_SPEED && !d.stalled)
                .and_then(|g| matched_rpm(g, input.speed, &r.bands, r.range))
        });
        let rate = self.track_rpm(revs, dt);
        if self.game_shift_tick(base, &d, input, revs, matched, (target, engaged)) {
            self.pedal_out = false;
            self.preseat = false;
            self.seat.clear();
            self.selected_gear = d.selected;
            self.matched_rpm = matched;
            self.active = true;
            self.game_shifting = true;
            d.engaged = -1;
            self.decision = Some(d);
            self.status = format!(
                "on, gear {}  game shift",
                d.selected.map_or("N".to_string(), |g| g.to_string())
            );
            return Some(-1);
        }
        // A gear coming in from neutral or the automatic clutch, or a lower gear taken
        // straight from a higher one (the paddles): its engine speed first, with a blip when
        // the engine is under it (`gearbox::SeatWait`). Not from the clutch pedal: a clutch
        // let out connects at once, and a difference in engine speed is felt as a tug, as in a
        // real car (with the clutch down the engine is the driver's: it idles unless they rev
        // it). With strict clutch only the paddle downshift: a paddle has no clutch to blip
        // through, so the blip is the gearbox's, not a clutch assist.
        self.preseat = false;
        let from_out = self.last_engaged == Some(-1) && !self.pedal_out;
        let down = self.last_engaged.is_some_and(|g| g > d.engaged);
        let seats = down || (from_out && !input.strict_clutch);
        match (revs, matched) {
            (Some(r), Some(m)) if d.engaged >= 1 && seats => {
                let error = rev_error(r.rpm, m, r.range);
                let may_wait = self.seat.update(d.engaged, error, input.throttle, now);
                if may_wait && engine_off_the_gears_speed(error, rate) {
                    let span = r.range.1 - r.range.0;
                    self.seat_rpm = Some(((m - r.range.0) / span, (r.rpm - r.range.0) / span));
                    self.preseat = true;
                    d.engaged = -1;
                }
            }
            _ => self.seat.clear(),
        }
        // Clutch slip, forward gears only. With the engine tick hooked the gear goes in as soon
        // as the pedal starts to engage it, and the clutch model there limits what it passes.
        // Otherwise, between open and closed the gear stays out and the game's own gear-change
        // clutch is held part-way with its timer.
        let mut timer = None;
        let share = self.clutch_share.filter(|_| {
            d.selected.is_some_and(|g| g >= 1)
                && !d.stalled
                && !d.holding
                && !d.auto_clutch
                && !self.preseat
                && input.refused.is_none()
                && (d.engaged >= 1 || input.clutch_in)
        });
        let time = read_f32(base + SHIFT_TIME).filter(|t| (0.01..=5.0).contains(t));
        if let Some(c) = share.filter(|_| clutch_hook::installed()) {
            if self.slip_live {
                timer = Some(SHIFT_IDLE);
            }
            if c <= SLIP_OPEN {
                d.engaged = -1;
            } else {
                d.engaged = d.selected.unwrap_or(-1);
                if self.last_engaged != Some(d.engaged) {
                    self.from_pedal = self.pedal_out;
                }
                // A gear from the paddles is the game's own drive: there is no pedal to slip it
                // with. The H-shifter's stay on this clutch, also after the automatic clutch or a
                // shift without the pedal.
                self.from_pedal |= c < 1.0 || input.own_clutch;
                if self.from_pedal {
                    clutch_hook::engage(c);
                    self.hooked = true;
                    // A choked engine isn't slipping any more: the gear may stall.
                    self.choked = clutch_hook::take_choked();
                    self.dead = clutch_hook::dead();
                    self.slipping = (!self.choked && clutch_hook::slipping()).then_some(c);
                    self.log_clutch(vehicle, d.engaged);
                }
            }
        } else if let (Some(c), Some(time)) = (share, time) {
            let left = (1.0 - c) * time;
            if c <= SLIP_OPEN {
                d.engaged = -1;
                timer = Some(SHIFT_IDLE);
            } else if left
                < if self.last_engaged == d.selected {
                    SLIP_REOPEN_TIMER
                } else {
                    SLIP_MIN_TIMER
                }
            {
                d.engaged = d.selected.unwrap_or(-1);
                timer = Some(SHIFT_IDLE);
            } else {
                d.engaged = -1;
                timer = Some(left);
                self.slipping = Some(c);
            }
        } else if self.slip_live {
            timer = Some(SHIFT_IDLE);
        }
        // The automatic clutch open under the gear's stall speed with the engine revving: the gear
        // comes back in on a slipping clutch, like the pedal's. It stalled at 2,698 RPM and full
        // throttle as the handbrake was let go (G29, 2026-12-17).
        let revving = d.auto_clutch
            && input.revving
            && d.selected
                .and_then(|g| gear_value(g, input.stall_speeds))
                .is_some_and(|stall| input.speed < stall);
        self.pedal_out = ((input.clutch_in || revving) && d.engaged == -1)
            || (self.slipping.is_some() && !self.hooked);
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
        if let Some(t) = timer.filter(|_| ok) {
            if self.slipping.is_some() && !self.hooked {
                write(base + PREV_GEAR, &(-1i32).to_le_bytes());
            }
            write(base + SHIFT_TIMER, &t.to_le_bytes());
            self.slip_live = self.slipping.is_some() && !self.hooked;
        }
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
        if ok {
            self.written_at = Some(base);
        }
        self.reverse = ok && d.selected == Some(0);
        self.active = ok;
        self.refused = input.refused.filter(|_| ok && d.selected.is_some());
        if ok {
            self.rev_match(base, &d, input, revs, matched, (now, dt));
            let fresh = self.engaged_at.is_some_and(|t| {
                d.engaged >= 1 && now.saturating_duration_since(t) < CLUTCH_PULL_TIME
            });
            let share = self.slipping.or(fresh.then_some(1.0));
            // A slipping clutch always pulls: without it the engine stays at idle and the car
            // is braked down to it.
            let slipping = self.slipping.is_some();
            if let (true, Some(share), Some(m), Some(gear)) = (
                !self.hooked && (self.clutch_pull || slipping),
                share,
                matched,
                d.selected,
            ) {
                self.pulling = pull_engine(vehicle, gear, m, share, slipping, dt);
            }
        }
        self.decision = Some(d);
        self.stall_speed = d
            .selected
            .and_then(|g| gear_value(g, input.stall_speeds))
            .unwrap_or(f32::NAN);
        self.stall_cause = self.engine.cause().or(d.stall).filter(|_| self.stalled);
        self.hill_start = self.holding && input.hill_hold && input.brake <= 0.1;
        self.status = self.status_text(&d, ok, input);
        ok.then_some(d.engaged)
    }

    /// Game shift (`Gearbox::game_shift`): true while the game's own gear change makes this
    /// tick's change, and then nothing else is written.
    ///
    /// The start is what the game's gear change request (`FUN_14081db9c`, 2.5) leaves behind:
    /// engaged −1, the target gear, the previous gear, the timer at the car's gear-change time
    /// and the engine speed to reach. The game then opens its clutch, moves the engine to
    /// that speed and closes the clutch over the timer, and engages the target gear when it
    /// runs out. Only between forward gears, on the move, with the gear free to engage; not
    /// from the clutch pedal (it connects at once) and not with strict clutch.
    fn game_shift_tick(
        &mut self,
        base: usize,
        d: &Decision,
        input: &Inputs,
        revs: Option<&Revs>,
        matched: Option<f32>,
        (target, engaged): (Option<i32>, Option<i32>),
    ) -> bool {
        let timer = read_f32(base + SHIFT_TIMER);
        if let Some(g) = self.shift_live {
            let running = timer.is_some_and(|t| t > 0.0 && t <= 5.0) && target == Some(g);
            if self.game_shift && d.engaged == g && running {
                return true;
            }
            self.shift_live = None;
            if d.engaged == g && engaged == Some(g) {
                // Done: the gear is in, and nothing waits for the engine.
                self.last_engaged = Some(g);
                self.last_forward = g;
            } else if running {
                // Given up part-way (the clutch, another gear, the setting): the timer stops.
                write(base + SHIFT_TIMER, &SHIFT_IDLE.to_le_bytes());
            }
            return false;
        }
        let g = d.engaged;
        let prev = match self.last_engaged {
            Some(p) if p >= 1 => p,
            Some(-1) if !self.pedal_out => self.last_forward,
            _ => 0,
        };
        let free = !d.stalled && !d.holding && !d.auto_clutch && input.refused.is_none();
        if !self.game_shift
            || input.strict_clutch
            || !free
            || g < 1
            || prev < 1
            || prev == g
            || input.speed < REV_MATCH_SPEED
            || !timer.is_some_and(|t| t <= 0.0)
        {
            return false;
        }
        let (Some(revs), Some(rpm)) = (revs, matched) else {
            return false;
        };
        let Some(time) = read_f32(base + SHIFT_TIME).filter(|t| (0.01..=5.0).contains(t)) else {
            return false;
        };
        if !read_f32(base + SHIFT_RPM).is_some_and(|r| (0.0..=30_000.0).contains(&r)) {
            return false;
        }
        let rpm = rpm.clamp(revs.range.0, revs.range.1);
        let ok = write(base + SHIFT_RPM, &rpm.to_le_bytes())
            && write(base + PREV_GEAR, &prev.to_le_bytes())
            && write(base + ENGAGED_GEAR, &(-1i32).to_le_bytes())
            && write(base + TARGET_GEAR, &g.to_le_bytes())
            && write(base + SHIFT_TIMER, &time.to_le_bytes());
        if ok {
            self.shift_live = Some(g);
            self.slip_live = false;
        }
        ok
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
        self.cut_throttle = !free && self.slipping.is_none() && (over || lift);
        // A gear coming in with the engine under its speed (`preseat`): a throttle blip brings
        // it up, so the gear doesn't go in at idle and drag the driven wheels. Not while the
        // automatic clutch is open: the engine idles there, as a real one does, and a gear
        // that is refused gets none.
        if self.preseat && self.free_rpm.is_none() {
            self.blip = error.map_or(0.0, |e| blip_throttle(e, rate));
        }
    }

    /// The gear to show the driver: the selected one, but neutral while it is refused
    /// (`Gearbox::refused`): it isn't in, and won't go in when the clutch comes up.
    pub fn shown_gear(&self) -> Option<i32> {
        self.selected_gear
            .map(|g| if self.refused.is_some() { -1 } else { g })
    }

    /// Whether a gear let in now doesn't stall by road speed yet: the clutch slips, or the pedal
    /// has only just come up and the engine tick will tell.
    pub fn clutch_slips(&self) -> bool {
        let coming_in = self.clutch_share.is_some() && clutch_hook::installed() && self.pedal_out;
        !self.choked() && !self.dead() && (self.slipping.is_some() || coming_in)
    }

    /// Whether the half-engaged clutch killed the engine (under the gear's stall speed): until
    /// the pedal opens the clutch all the way.
    pub fn choked(&self) -> bool {
        self.choked && self.clutch_share.is_some_and(|c| c > SLIP_OPEN)
    }

    /// Whether the clutch held the engine down until it died (`Clutch::dead`), as of the last
    /// tick the hook ran: a stall cause, which `gearbox::Engine` keeps off until started.
    pub fn dead(&self) -> bool {
        self.dead
    }

    /// Whether the plugin's clutch can work a gear the H-shifter selects (`lever`).
    pub fn own_clutch(&self, lever: bool) -> bool {
        lever && self.clutch_share.is_some() && clutch_hook::installed()
    }

    /// Whether the throttle would only brake the car (`gearbox::throttle_brakes`).
    pub fn throttle_brakes(&self, speed: f32) -> bool {
        self.active
            && self
                .decision
                .as_ref()
                .is_some_and(|d| throttle_brakes(d.engaged == -1, self.reverse, speed))
    }

    /// Whether the engine turns clearly faster than the last gear does at its stall speed.
    pub fn revving(&self, stall_speeds: &[f32], bands: &GearBands, range: (f32, f32)) -> bool {
        self.engine_rpm()
            .is_some_and(|rpm| spins_past_stall(self.last_gear, rpm, stall_speeds, bands, range))
    }

    /// Whether the gear that is in is held up by its spinning wheels
    /// (`gearbox::spins_past_stall`), however it went in: a gear taken without the clutch pedal
    /// died in a burnout as the throttle closed (2nd, 7,964 RPM; G29, 2026-12-17).
    pub fn wheels_spin(&self, stall_speeds: &[f32], bands: &GearBands, range: (f32, f32)) -> bool {
        self.last_engaged.is_some_and(|gear| {
            self.engine_rpm()
                .is_some_and(|rpm| spins_past_stall(gear, rpm, stall_speeds, bands, range))
        })
    }

    /// The engine's own speed (RPM), as the game has it now.
    fn engine_rpm(&self) -> Option<f32> {
        read_f32(object(self.vehicle, ENGINE)? + ENGINE_RPM)
    }

    /// What the stall rule had to go on, once per stall, for reports. Call before the gears are
    /// written.
    fn log_stall(&self, input: &Inputs, d: &Decision) {
        let gear = d.selected.unwrap_or(-1);
        info!(
            Dryverpunk::env(),
            "stalled in gear {gear} at {:.1} m/s (stalls under {:.1}): engine {:.0} rpm, driven wheels at {:.0} rpm in this gear, throttle {:.2}, gear before {:?}, by the pedal {}, clutch {}",
            input.speed,
            gear_value(gear, input.stall_speeds).unwrap_or(f32::NAN),
            self.engine_rpm().unwrap_or(f32::NAN),
            driven_rpm(self.vehicle, gear).unwrap_or(f32::NAN),
            input.throttle,
            self.last_engaged,
            self.from_pedal,
            clutch_hook::status()
        );
    }

    /// What the clutch model works from, once per car and gear, for reports.
    fn log_clutch(&mut self, vehicle: usize, gear: i32) {
        if self.clutch_logged == (vehicle, gear) {
            return;
        }
        // The first physics step in the gear fills it.
        if clutch_hook::gear() != gear {
            return;
        }
        if let Some((d, dt)) = clutch_hook::last() {
            self.clutch_logged = (vehicle, gear);
            let [torque, a, b, c] = clutch_hook::torque_parts();
            info!(
                Dryverpunk::env(),
                "clutch in gear {gear}: step {dt:.4} s, engine torque up to {:.0} Nm ({torque:.1} x {a:.2} x {b:.2} x {c:.2}), flywheel {:.3}, gear torque ratio {:.2}, wheel ratio {:.2}, wheels' inertia {:.2}, line {:.0} rpm + {:.2} per wheel rpm, idle {:.0}, max {:.0}, wheels at {:.0} rpm, engine {:.0}",
                d.max_torque,
                d.flywheel,
                d.gear_ratio,
                d.wheel_ratio,
                d.wheel_inertia,
                d.line.0,
                d.line.1,
                d.idle,
                d.max,
                d.wheel_rpm,
                d.rpm
            );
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
            // A refused gear isn't the last gear, but it is the one asked for.
            name(
                d.selected
                    .filter(|_| self.refused.is_some())
                    .unwrap_or(self.last_gear)
            ),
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
            if input.hill_hold && input.brake <= 0.1 {
                status += " (hill start)";
            }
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
        if let Some(c) = self.slipping {
            status += &format!("  slip {:.0}%", c * 100.0);
        }
        if self.hooked {
            status += &format!("  clutch {}", clutch_hook::status());
        }
        if self.pulling {
            status += "  clutch pull";
        }
        if self.blip > 0.0 {
            status += "  blip";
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
            Some(Refused::RollingForward) => {
                status += "  rolling forward, R waits for a stop (not engaged)"
            }
            None => {}
        }
        if self.stalled {
            status += if self.engine.stalling() {
                "  STALLING"
            } else {
                "  STALLED"
            };
            status += match self.engine.cause() {
                Some(StallCause::Speed) => " (too slow for the gear)",
                Some(StallCause::StoppedInGear) => " (stopped without the clutch)",
                Some(StallCause::Clutch) => " (the clutch held it down)",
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

/// Target gear to write when the manual gearbox stops writing after an active tick.
///
/// In vanilla idle neutral (`engaged == -1 && shift_timer <= 0`, matching
/// `Transmission::IsNeutralIdle`), `Engine::Update` skips `gears[targetGear]`, while
/// `Transmission::ChangeGear` rejects any shift whose `requestedGear == targetGear`. Resetting
/// `targetGear` to `-1` lets the automatic shift into 1st (or the speed-matched gear) at once.
/// Outside idle neutral, never leave `targetGear == -1` where `Engine::Update` could index
/// `gears[-1]`.
fn release_target_gear(target: i32, engaged: i32, shift_timer: f32, last_gear: i32) -> Option<i32> {
    let neutral_idle = engaged == -1 && shift_timer.is_finite() && shift_timer <= 0.0;
    if neutral_idle {
        (target != -1).then_some(-1)
    } else if target == -1 {
        Some(last_gear)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put_usize(buf: &mut [u8; SNAPSHOT_SIZE], off: usize, v: usize) {
        buf[off..off + 8].copy_from_slice(&v.to_le_bytes());
    }

    fn put_i32(buf: &mut [u8; SNAPSHOT_SIZE], off: usize, v: i32) {
        buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn put_f32(buf: &mut [u8; SNAPSHOT_SIZE], off: usize, v: f32) {
        buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn valid_snapshot(vehicle: usize) -> [u8; SNAPSHOT_SIZE] {
        let mut buf = [0u8; SNAPSHOT_SIZE];
        put_usize(&mut buf, TRANSMISSION_VEHICLE, vehicle);
        // 1 reverse + 5 forward gears (gearCount = 6).
        put_i32(&mut buf, TRANSMISSION_GEAR_COUNT, 6);
        put_f32(&mut buf, TRANSMISSION_TIRE_RADIUS, 0.34);
        put_i32(&mut buf, TARGET_GEAR, 3);
        put_i32(&mut buf, ENGAGED_GEAR, 3);
        put_i32(&mut buf, PREV_GEAR, 2);
        // Reverse entry at index 0.
        buf[TRANSMISSION_GEARS + GEAR_IS_REVERSE] = 1;
        // 5 forward gears at indices 1..=5.
        let gears = [
            (0.0f32, 12.0f32, 800.0f32, 6500.0f32, 1.0f32),
            (8.0, 22.0, 2200.0, 6800.0, 0.85),
            (16.0, 34.0, 2800.0, 7000.0, 0.72),
            (26.0, 46.0, 3200.0, 7200.0, 0.62),
            (38.0, 60.0, 3600.0, 7500.0, 0.54),
        ];
        for (i, (min_s, max_s, min_r, max_r, tq)) in gears.into_iter().enumerate() {
            let entry = TRANSMISSION_GEARS + (i + 1) * GEAR_DATA_SIZE;
            put_f32(&mut buf, entry + GEAR_MIN_SPEED, min_s);
            put_f32(&mut buf, entry + GEAR_MAX_SPEED, max_s);
            put_f32(&mut buf, entry + GEAR_MIN_RPM, min_r);
            put_f32(&mut buf, entry + GEAR_MAX_RPM, max_r);
            put_f32(&mut buf, entry + GEAR_TORQUE_MUL, tq);
            buf[entry + GEAR_IS_REVERSE] = 0;
        }
        buf
    }

    #[test]
    fn parse_snapshot_reads_valid_table_and_gears() {
        let vehicle = 0x1234_5678_0000usize;
        let buf = valid_snapshot(vehicle);
        let state = parse_snapshot(&buf, vehicle).unwrap();
        assert_eq!(state.forward_count(), 5);
        assert_eq!(state.min_speeds(), &[0.0, 8.0, 16.0, 26.0, 38.0]);
        assert_eq!(state.max_speeds(), &[12.0, 22.0, 34.0, 46.0, 60.0]);
        assert_eq!(state.min_rpms(), &[800.0, 2200.0, 2800.0, 3200.0, 3600.0]);
        assert_eq!(state.max_rpms(), &[6500.0, 6800.0, 7000.0, 7200.0, 7500.0]);
        assert_eq!(state.torque_muls(), &[1.0, 0.85, 0.72, 0.62, 0.54]);
        assert_eq!(state.gear_max_rpm(0), None);
        assert_eq!(state.gear_max_rpm(1), Some(6500.0));
        assert_eq!(state.gear_max_rpm(5), Some(7500.0));
        assert_eq!(state.gear_max_rpm(6), None);
        assert_eq!(state.adopt_gear(), Some(3));
        assert_eq!(state.target_gear, 3);
        assert_eq!(state.engaged_gear, 3);
        assert_eq!(state.prev_gear, 2);
        assert_eq!(state.driven_tire_radius, 0.34);
    }

    #[test]
    fn live_gear_reports_target_mid_shift() {
        let vehicle = 0x1234_5678_0000usize;
        let mut buf = valid_snapshot(vehicle);
        put_i32(&mut buf, ENGAGED_GEAR, -1);
        put_i32(&mut buf, TARGET_GEAR, 3);
        assert_eq!(parse_snapshot(&buf, vehicle).unwrap().live_gear(), 3);

        put_i32(&mut buf, TARGET_GEAR, 0);
        assert_eq!(parse_snapshot(&buf, vehicle).unwrap().live_gear(), 0);

        put_i32(&mut buf, TARGET_GEAR, -1);
        assert_eq!(parse_snapshot(&buf, vehicle).unwrap().live_gear(), -1);

        put_i32(&mut buf, ENGAGED_GEAR, 2);
        put_i32(&mut buf, TARGET_GEAR, 3);
        assert_eq!(parse_snapshot(&buf, vehicle).unwrap().live_gear(), 2);
    }

    #[test]
    fn adopt_gear_falls_back_to_target_mid_shift() {
        let vehicle = 0x1234_5678_0000usize;
        let mut buf = valid_snapshot(vehicle);
        put_i32(&mut buf, ENGAGED_GEAR, -1);
        put_i32(&mut buf, TARGET_GEAR, 4);
        assert_eq!(parse_snapshot(&buf, vehicle).unwrap().adopt_gear(), Some(4));

        put_i32(&mut buf, TARGET_GEAR, 0);
        assert_eq!(parse_snapshot(&buf, vehicle).unwrap().adopt_gear(), None);
    }

    #[test]
    fn parse_snapshot_rejects_corrupt_or_mismatched_data() {
        let vehicle = 0x1234_5678_0000usize;
        // Back-pointer mismatch or null vehicle
        let buf = valid_snapshot(vehicle);
        assert!(parse_snapshot(&buf, 0).is_none());
        assert!(parse_snapshot(&buf, vehicle + 8).is_none());

        // Bad gear count (< 2 or > 8)
        for bad_count in [-1, 0, 1, 9, 100] {
            let mut b = valid_snapshot(vehicle);
            put_i32(&mut b, TRANSMISSION_GEAR_COUNT, bad_count);
            assert!(parse_snapshot(&b, vehicle).is_none());
        }

        // Gear index out of bounds
        let mut b = valid_snapshot(vehicle);
        put_i32(&mut b, ENGAGED_GEAR, 6);
        assert!(parse_snapshot(&b, vehicle).is_none());

        let mut b = valid_snapshot(vehicle);
        put_i32(&mut b, TARGET_GEAR, -2);
        assert!(parse_snapshot(&b, vehicle).is_none());

        // Missing reverse flag on entry 0, or reverse flag set on forward gear
        let mut b = valid_snapshot(vehicle);
        b[TRANSMISSION_GEARS + GEAR_IS_REVERSE] = 0;
        assert!(parse_snapshot(&b, vehicle).is_none());

        let mut b = valid_snapshot(vehicle);
        b[TRANSMISSION_GEARS + GEAR_DATA_SIZE + GEAR_IS_REVERSE] = 1;
        assert!(parse_snapshot(&b, vehicle).is_none());

        // Inverted speeds, NaN RPM, or all-zero 1st gear
        let mut b = valid_snapshot(vehicle);
        put_f32(
            &mut b,
            TRANSMISSION_GEARS + GEAR_DATA_SIZE + GEAR_MIN_SPEED,
            20.0,
        );
        assert!(parse_snapshot(&b, vehicle).is_none());

        let mut b = valid_snapshot(vehicle);
        put_f32(
            &mut b,
            TRANSMISSION_GEARS + 2 * GEAR_DATA_SIZE + GEAR_MAX_RPM,
            f32::NAN,
        );
        assert!(parse_snapshot(&b, vehicle).is_none());

        let mut b = valid_snapshot(vehicle);
        put_f32(
            &mut b,
            TRANSMISSION_GEARS + GEAR_DATA_SIZE + GEAR_MAX_SPEED,
            0.0,
        );
        assert!(parse_snapshot(&b, vehicle).is_none());
    }

    #[test]
    fn release_target_gear_clears_idle_neutral_and_guards_non_idle() {
        // Manual neutral (target=1, engaged=-1, idle shift timer) -> reset target to -1 so
        // Transmission::ChangeGear(1) isn't rejected.
        assert_eq!(release_target_gear(1, -1, -f32::MAX, 1), Some(-1));
        assert_eq!(release_target_gear(3, -1, 0.0, 3), Some(-1));
        // Standstill hold (already target=-1, engaged=-1, idle timer) -> keep -1.
        assert_eq!(release_target_gear(-1, -1, -f32::MAX, 1), None);
        // Active gear engaged -> leave untouched.
        assert_eq!(release_target_gear(3, 3, -f32::MAX, 3), None);
        // Never leave target=-1 if engaged != -1 or a shift timer is active / unreadable.
        assert_eq!(release_target_gear(-1, 1, -f32::MAX, 1), Some(1));
        assert_eq!(release_target_gear(-1, -1, 0.15, 2), Some(2));
        assert_eq!(release_target_gear(-1, -1, f32::NAN, 1), Some(1));
        // Active or unreadable timer with non-neutral target -> leave untouched.
        assert_eq!(release_target_gear(1, -1, 0.15, 1), None);
        assert_eq!(release_target_gear(1, -1, f32::NAN, 1), None);
    }
}
