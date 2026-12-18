//! The slipping clutch in the game's engine tick (setting `gearbox.clutch_slip`,
//! `dryverpunk_core::clutch`).
//!
//! Each physics step the game works out the engine's speed and the speed it sets the driven
//! wheels to, in one function. This detour lets it run, then puts the clutch model's values in
//! the place of those two while the player's clutch slips. Only with the player's own car, a
//! forward gear engaged and no gear change of the game's running; otherwise the game's result
//! stands. The gearbox says each tick how far the pedal engages the clutch ([`engage`],
//! [`release`]).
//!
//! Just before it, another function works out the engine's torque, at the engine speed the
//! wheels stand for. The two are the same while nothing slips; while the clutch does, the second
//! detour gives it the engine's own speed (seen as the wheel speed that stands for it).
//!
//! The second detour also revs the engine with no gear in while the game doesn't get the
//! throttle ([`rev`]).
//!
//! The functions' addresses are per game build and their first bytes are checked before either
//! is hooked
//! (`game::offsets::build`). Layout: docs/internals/memory-layout.md#the-engine-tick.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};

use dryverpunk_core::clutch::{Clutch, Drive, RPM_PER_RAD_S};
use dryverpunk_core::drag;
use red4ext_rs::{SdkEnv, hooks};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;

use super::mem::read;
use super::offsets::{
    DATA_TOTAL_MASS, DATA_VEHICLE, DATA_VELOCITY, ENGAGED_GEAR, ENGINE_CLUTCH, ENGINE_FLYWHEEL,
    ENGINE_MAX_RPM, ENGINE_MAX_TORQUE, ENGINE_MIN_RPM, ENGINE_ON, ENGINE_RPM, ENGINE_TORQUE,
    ENGINE_TORQUE_FACTORS, ENGINE_WHEEL_BRAKE, ENGINE_WHEEL_INERTIA, ENGINE_WHEEL_RATIO,
    ENGINE_WHEEL_REACTION, ENGINE_WHEEL_TARGET, GEAR_DATA_SIZE, GEAR_IS_REVERSE, GEAR_LINE_RPM,
    GEAR_LINE_SLOPE, GEAR_TORQUE_MUL, PHYSICS_BEFORE_DATA, PHYSICS_DATA, SHIFT_TIMER, TRANSMISSION,
    TRANSMISSION_GEAR_COUNT, TRANSMISSION_GEARS, VEH_THROTTLE, VEH_TORQUE_FACTOR, WHEEL_COUNT,
    build, driven_wheel_spin,
};
use super::player_vehicle::PLAYER_VEHICLE;
use crate::atomic::AtomicF32;
use crate::log::{error, info, warn};

hooks! {
    static ENGINE_TICK: fn(engine: *mut c_void, dt: f32) -> ();
    static TORQUE_TICK: fn(engine: *mut c_void, dt: f32) -> ();
}

static INSTALLED: AtomicBool = AtomicBool::new(false);
/// How far the clutch is engaged, NaN while the model is off.
static SHARE: AtomicF32 = AtomicF32::nan();
/// The throttle the engine gets with no gear in, NaN while it gets the game's ([`rev`]).
static THROTTLE: AtomicF32 = AtomicF32::nan();
/// The player's car gets a tire's rolling resistance ([`roll`]).
static ROLLING: AtomicBool = AtomicBool::new(false);
static SLIPPING: AtomicBool = AtomicBool::new(false);
static CHOKED: AtomicBool = AtomicBool::new(false);
static DEAD: AtomicBool = AtomicBool::new(false);
static TORQUE: AtomicF32 = AtomicF32::new(0.0);
static TICKS: AtomicU32 = AtomicU32::new(0);

/// The model and the gear it runs in, and what it last worked from.
static STATE: Mutex<State> = Mutex::new(State {
    clutch: Clutch::OUT,
    gear: -1,
    last: None,
    strongest: (0, 0.0),
    parts: [0.0; 4],
});

struct State {
    clutch: Clutch,
    gear: i32,
    last: Option<(Drive, f32)>,
    /// The car's engine and the greatest torque it was seen to have: the factors can dip, and the
    /// clutch doesn't get weaker with them.
    strongest: (usize, f32),
    /// [`greatest_torque`] in the last step, for the log.
    parts: [f32; 4],
}

/// Hook the engine and torque ticks. Call once from `on_load`, on a known build.
pub fn install(env: &SdkEnv) {
    let Some(build) = build::current() else {
        return;
    };
    let exe = unsafe { GetModuleHandleW(None) }.map_or(0, |m| m.0 as usize);
    for (rva, want) in [build.engine_tick, build.torque_tick] {
        let mut have = vec![0u8; want.len()];
        if exe == 0 || !read(exe + rva, &mut have) || have != want {
            warn!(
                env,
                "engine tick check failed at +{rva:#X} on game {}; clutch slip uses the game's own clutch",
                build.name
            );
            return;
        }
    }
    // SAFETY: the functions' first instructions were just verified byte for byte; both are
    // `void (engine*, float dt)` on each known build.
    let at = |rva: usize| unsafe {
        std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, f32)>(exe + rva)
    };
    // The torque tick first: by itself it changes nothing.
    if unsafe {
        env.attach_hook(TORQUE_TICK, at(build.torque_tick.0), torque_detour)
            && env.attach_hook(ENGINE_TICK, at(build.engine_tick.0), detour)
    } {
        INSTALLED.store(true, Ordering::Relaxed);
        info!(env, "hooked the engine tick (game {})", build.name);
    } else {
        error!(env, "could not hook the engine tick");
    }
}

/// Whether the model can run.
pub fn installed() -> bool {
    INSTALLED.load(Ordering::Relaxed)
}

/// A forward gear is in with the clutch engaged `share` (0..1).
pub fn engage(share: f32) {
    if SHARE.load().is_nan() {
        // Until the first physics step says otherwise: the pedal has only just come up.
        SLIPPING.store(true, Ordering::Relaxed);
        CHOKED.store(false, Ordering::Relaxed);
        DEAD.store(false, Ordering::Relaxed);
    }
    SHARE.store(share);
}

/// The gear is out, or the game drives by itself.
pub fn release() {
    SHARE.store(f32::NAN);
    SLIPPING.store(false, Ordering::Relaxed);
}

/// The pedal for the engine alone, with no gear in: the game takes a throttle against the direction
/// of travel as a brake (`gearbox::throttle_brakes`), so it doesn't get it. `None`: as the game
/// has it.
pub fn rev(throttle: Option<f32>) {
    THROTTLE.store(throttle.map_or(f32::NAN, |t| t.clamp(0.0, 1.0)));
}

/// Rolling resistance on the player's car each physics step (`drag::rolling_impulse`): the game
/// has next to none. Its own neutral brake won't do for it: left at 0.012 g it faded under about
/// 35 km/h on four vehicles, and a car in neutral on a 2% slope crept at 0.4 km/h for five
/// minutes (G29, 2026-12-18).
pub fn roll(on: bool) {
    ROLLING.store(on, Ordering::Relaxed);
}

/// Take a step's rolling resistance off `vehicle`'s momentum, as the game's neutral brake and air
/// drag do: into the rigid body's force sum, which holds force × the step's time.
/// SAFETY: `vehicle` is the car whose engine the game is ticking.
unsafe fn rolling(vehicle: usize, dt: f32) {
    unsafe {
        let data = ptr_in(vehicle + PHYSICS_DATA);
        if data == 0 || ptr_in(data + DATA_VEHICLE) != vehicle {
            return;
        }
        let velocity = [0, 4, 8].map(|o| f32_in(data + DATA_VELOCITY + o));
        let Some(impulse) = drag::rolling_impulse(velocity, f32_in(data + DATA_TOTAL_MASS), dt)
        else {
            return;
        };
        for (i, add) in impulse.into_iter().enumerate() {
            let at = (data + i * 4) as *mut f32;
            at.write_unaligned(at.read_unaligned() + add);
        }
    }
}

/// The clutch slips, as of the last physics step.
pub fn slipping() -> bool {
    SLIPPING.load(Ordering::Relaxed)
}

/// The clutch has pulled the engine down to where it dies, since the last call.
pub fn take_choked() -> bool {
    CHOKED.swap(false, Ordering::Relaxed)
}

/// The clutch has held the engine down there for too long, as of the last physics step.
pub fn dead() -> bool {
    DEAD.load(Ordering::Relaxed)
}

/// For the status line: the torque through the clutch, what the engine makes, and the physics
/// steps it ran.
pub fn status() -> String {
    let share = TORQUE.load();
    let (most, made) = last().map_or((0.0, 0.0), |(d, _)| {
        (d.max_torque, d.geared_torque / d.gear_ratio)
    });
    format!(
        "{:+.0}% torque ({:+.0} Nm, engine {made:+.0} Nm), step {}",
        share * 100.0,
        share * most,
        TICKS.load(Ordering::Relaxed)
    )
}

/// The model as of the last physics step, and the pedal's engagement given to it (NaN while it
/// isn't engaging), for recordings.
pub fn probe() -> (Clutch, f32) {
    let clutch = STATE.lock().unwrap_or_else(PoisonError::into_inner).clutch;
    (clutch, SHARE.load())
}

/// The gear the model runs in, −1 while it doesn't.
pub fn gear() -> i32 {
    STATE.lock().unwrap_or_else(PoisonError::into_inner).gear
}

/// What the model last worked from and the physics step (s), for the log.
pub fn last() -> Option<(Drive, f32)> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner).last
}

/// The engine's greatest torque (Nm) and the game's three factors on it, in the last physics step,
/// for the log.
pub fn torque_parts() -> [f32; 4] {
    STATE.lock().unwrap_or_else(PoisonError::into_inner).parts
}

/// The f32 at `at`. SAFETY: `at` must be readable.
unsafe fn f32_in(at: usize) -> f32 {
    unsafe { (at as *const f32).read_unaligned() }
}

/// The same for an i32 and a pointer.
unsafe fn i32_in(at: usize) -> i32 {
    unsafe { (at as *const i32).read_unaligned() }
}

unsafe fn ptr_in(at: usize) -> usize {
    unsafe { (at as *const usize).read_unaligned() }
}

/// What makes up the engine's greatest torque: the torque itself (Nm), then the game's factors.
/// SAFETY: as [`drive`].
unsafe fn greatest_torque(engine: usize, vehicle: usize) -> [f32; 4] {
    let [a, b] = ENGINE_TORQUE_FACTORS;
    unsafe {
        [
            f32_in(engine + ENGINE_MAX_TORQUE),
            f32_in(engine + a),
            f32_in(engine + b),
            f32_in(vehicle + VEH_TORQUE_FACTOR),
        ]
    }
}

/// What the engine works from in this step, and its gear; `None` when the model doesn't apply.
/// SAFETY: `engine` is the engine the game is ticking: every object followed here is one the
/// game's own function follows in the same step.
unsafe fn drive(engine: usize, vehicle: usize) -> Option<(Drive, i32)> {
    unsafe {
        let transmission = ptr_in(vehicle + TRANSMISSION);
        let physics = ptr_in(vehicle + PHYSICS_DATA - PHYSICS_BEFORE_DATA);
        if transmission == 0 || physics == 0 {
            return None;
        }
        let gear = i32_in(transmission + ENGAGED_GEAR);
        let whole = f32_in(engine + ENGINE_CLUTCH) == 1.0;
        let changing = f32_in(transmission + SHIFT_TIMER) > 0.0;
        if gear < 1 || gear >= i32_in(transmission + TRANSMISSION_GEAR_COUNT) || !whole || changing
        {
            return None;
        }
        let record = transmission + TRANSMISSION_GEARS + gear as usize * GEAR_DATA_SIZE;
        if (record as *const u8).add(GEAR_IS_REVERSE).read() != 0 {
            return None;
        }
        let count = i32_in(physics + WHEEL_COUNT);
        if !(1..=4).contains(&count) {
            return None;
        }
        let spin = driven_wheel_spin(
            physics,
            count as usize,
            |at| Some((at as *const u8).read()),
            |at| Some(f32_in(at)),
        )?;
        let at = |offset: usize| f32_in(engine + offset);
        let wheel_ratio = at(ENGINE_WHEEL_RATIO);
        Some((
            Drive {
                rpm: at(ENGINE_RPM),
                geared_torque: at(ENGINE_TORQUE),
                gear_ratio: f32_in(record + GEAR_TORQUE_MUL),
                max_torque: greatest_torque(engine, vehicle).iter().product(),
                flywheel: at(ENGINE_FLYWHEEL),
                wheel_ratio,
                wheel_inertia: at(ENGINE_WHEEL_INERTIA),
                reaction: at(ENGINE_WHEEL_REACTION) / wheel_ratio + at(ENGINE_WHEEL_BRAKE),
                line: (
                    f32_in(record + GEAR_LINE_RPM),
                    f32_in(record + GEAR_LINE_SLOPE),
                ),
                wheel_rpm: spin * RPM_PER_RAD_S,
                idle: at(ENGINE_MIN_RPM),
                max: at(ENGINE_MAX_RPM),
            },
            gear,
        ))
    }
}

/// The torque tick with `throttle` in place of the game's, which is put back after it.
/// SAFETY: as [`drive`].
unsafe fn revved(throttle: f32, vehicle: usize, tick: impl FnOnce()) {
    let pedal = (vehicle + VEH_THROTTLE) as *mut f32;
    unsafe {
        let transmission = ptr_in(vehicle + TRANSMISSION);
        let was = pedal.read_unaligned();
        let out = transmission != 0 && i32_in(transmission + ENGAGED_GEAR) == -1;
        // Only over a value that reads like a pedal.
        if !out || !(0.0..=1.0).contains(&was) || throttle.is_nan() || throttle <= was {
            return tick();
        }
        pedal.write_unaligned(throttle);
        tick();
        pedal.write_unaligned(was);
    }
}

unsafe extern "C" fn torque_detour(
    engine: *mut c_void,
    dt: f32,
    original: unsafe extern "C" fn(*mut c_void, f32),
) {
    let base = engine as usize;
    let player = PLAYER_VEHICLE.load(Ordering::Acquire);
    let throttle = THROTTLE.load();
    if ROLLING.load(Ordering::Relaxed)
        && base != 0
        && player != 0
        && unsafe { ptr_in(base) } == player
    {
        unsafe { rolling(player, dt) };
    }
    if !throttle.is_nan() && base != 0 && player != 0 && unsafe { ptr_in(base) } == player {
        // No gear in, so nothing slips.
        return unsafe { revved(throttle, player, || original(engine, dt)) };
    }
    if SHARE.load().is_nan() || base == 0 || player == 0 || unsafe { ptr_in(base) } != player {
        return unsafe { original(engine, dt) };
    }
    let target = (base + ENGINE_WHEEL_TARGET) as *mut f32;
    // Last step's gear line will do: a new gear's shaft isn't known yet either.
    let seen = {
        let state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
        state
            .last
            .filter(|_| state.gear >= 1 && state.clutch.slipping())
            .and_then(|(d, _)| d.seen_as(unsafe { f32_in(base + ENGINE_RPM) }))
    };
    let was = unsafe { target.read_unaligned() };
    if let Some(seen) = seen {
        unsafe { target.write_unaligned(seen) };
    }
    unsafe { original(engine, dt) };
    if let Some(seen) = seen {
        // Put back, unless the game cleared it (the engine just went off).
        if unsafe { target.read_unaligned() }.to_bits() == seen.to_bits() {
            unsafe { target.write_unaligned(was) };
        }
    }
    if unsafe { ((base + ENGINE_ON) as *const u8).read() } == 0 {
        // The engine tick won't run to say so.
        let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
        state.clutch.clear();
        SLIPPING.store(false, Ordering::Relaxed);
    }
}

unsafe extern "C" fn detour(
    engine: *mut c_void,
    dt: f32,
    original: unsafe extern "C" fn(*mut c_void, f32),
) {
    let share = SHARE.load();
    let base = engine as usize;
    let player = PLAYER_VEHICLE.load(Ordering::Acquire);
    if base == 0 || player == 0 || unsafe { ptr_in(base) } != player {
        return unsafe { original(engine, dt) };
    }
    let before = if share.is_nan() {
        None
    } else {
        unsafe { drive(base, player).map(|(d, gear)| (d, gear, greatest_torque(base, player))) }
    };
    unsafe { original(engine, dt) };

    let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    let Some((mut drive, gear, parts)) = before else {
        state.clutch.clear();
        state.gear = -1;
        // With a gear in, the game's own clutch is at work, not this one. Without, the gearbox
        // may be about to put it in (`engage`).
        let transmission = unsafe { ptr_in(player + TRANSMISSION) };
        if !share.is_nan()
            && transmission != 0
            && unsafe { i32_in(transmission + ENGAGED_GEAR) } >= 1
        {
            SLIPPING.store(false, Ordering::Relaxed);
        }
        return;
    };
    // Another gear's shaft turns at another speed.
    if std::mem::replace(&mut state.gear, gear) != gear {
        state.clutch.clear();
    }
    if state.strongest.0 != base {
        state.strongest = (base, 0.0);
    }
    // `max` passes over a NaN.
    state.strongest.1 = state.strongest.1.max(drive.max_torque);
    drive.max_torque = state.strongest.1;
    state.last = Some((drive, dt));
    state.parts = parts;
    match state.clutch.tick(&drive, share, dt) {
        Some(slip) => unsafe {
            ((base + ENGINE_RPM) as *mut f32).write_unaligned(slip.rpm);
            ((base + ENGINE_WHEEL_TARGET) as *mut f32).write_unaligned(slip.wheel_rpm);
        },
        None => state.clutch.follow(unsafe { f32_in(base + ENGINE_RPM) }),
    }
    SLIPPING.store(state.clutch.slipping(), Ordering::Relaxed);
    if state.clutch.choked {
        CHOKED.store(true, Ordering::Relaxed);
    }
    DEAD.store(state.clutch.dead(), Ordering::Relaxed);
    TORQUE.store(state.clutch.torque);
    TICKS.fetch_add(1, Ordering::Relaxed);
}
