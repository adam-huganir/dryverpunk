//! Debug values for the CET mod's CSV and window: the FFB's last tick, the car physics read
//! from memory, and the memory scan's requests, status and pokes.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use dryverpunk_core::ffb;
use red4ext_rs::types::RedString;

use super::hud::Hud;
use crate::atomic::AtomicF32;
use crate::game;

/// `Dryverpunk_Ffb` indices, the last FFB tick's values. Read by the CET mod for the CSV; its
/// copy is `plugin_bridge.lua`'s `Plugin.FFB`, which a test checks.
#[derive(Clone, Copy)]
enum FfbValue {
    Requested,
    Output,
    /// 0 open, else the `ffb::Gate` number.
    Gate,
    Fade,
    /// 0/1.
    Clipped,
    SoftLock,
    Spring,
    Damper,
    Friction,
    /// Degrees.
    SlipAngle,
    Aligning,
    /// Degrees per second.
    YawRate,
    GripUse,
    /// g.
    GripLimit,
    /// Degrees.
    RearSlip,
    RearSlide,
    Vibration,
    VibrationHz,
    /// The impact jolt.
    Impact,
    Thump,
    /// 0/1.
    InAir,
    WheelSlip,
    Wheelspin,
    Road,
    Surface,
    EngineBuzz,
    ShiftKick,
    RevLimiter,
    /// The vibration cue playing (`ffb::Cue` number).
    Cue,
    /// High-speed centering.
    Centering,
    /// High-speed damper.
    SpeedDamper,
    /// Degrees per second.
    RimSpeed,
    /// The wheel effects (`ffb/tires.rs`): the steering weight from the front load, the
    /// front load now and at rest (N), and the downforce's share (1 = none).
    LoadFactor,
    FrontLoad,
    RestLoad,
    Downforce,
    /// Pulls, as forces: counter-steer, torque steer, flat tire and wall.
    Counter,
    TorqueSteer,
    Pull,
    /// Road thump level.
    Bump,
    /// The throttle sent to the game, after the stall and rev-matching cuts (NaN without a
    /// wheel), and whether rev matching cuts it (0/1).
    ThrottleOut,
    RevCut,
}

impl FfbValue {
    const COUNT: usize = FfbValue::RevCut as usize + 1;

    fn set(self, value: f32) {
        FFB_VALUES[self as usize].store(value);
    }
}

static FFB_VALUES: [AtomicF32; FfbValue::COUNT] = [const { AtomicF32::new(0.0) }; FfbValue::COUNT];

pub fn set_ffb_values(out: &ffb::Output) {
    use FfbValue as F;
    let flag = |b: bool| b as i32 as f32;
    Hud::Cue.set(out.cue as i32 as f32);
    F::Requested.set(out.requested);
    F::Output.set(out.force);
    F::Gate.set(out.gate as i32 as f32);
    F::Fade.set(out.fade);
    F::Clipped.set(flag(out.clipped));
    F::SoftLock.set(out.soft_lock);
    F::Spring.set(out.spring);
    F::Damper.set(out.damper);
    F::Friction.set(out.friction);
    F::SlipAngle.set(out.slip_angle);
    F::Aligning.set(out.aligning);
    F::YawRate.set(out.yaw_rate);
    F::GripUse.set(out.grip_use);
    F::GripLimit.set(out.grip_limit);
    F::RearSlip.set(out.rear_slip);
    F::RearSlide.set(out.oversteer);
    F::Vibration.set(out.vibration);
    F::VibrationHz.set(out.vibration_hz);
    F::Impact.set(out.impact);
    F::Thump.set(out.thump);
    F::InAir.set(flag(out.in_air));
    F::WheelSlip.set(out.wheel_slip);
    F::Wheelspin.set(out.wheelspin);
    F::Road.set(out.road);
    F::Surface.set(out.surface);
    F::EngineBuzz.set(out.engine);
    F::ShiftKick.set(out.shift);
    F::RevLimiter.set(out.limiter);
    F::Cue.set(out.cue as i32 as f32);
    F::Centering.set(out.centering);
    F::SpeedDamper.set(out.speed_damper);
    F::RimSpeed.set(out.rim_speed);
    F::LoadFactor.set(out.tires.load_factor);
    F::FrontLoad.set(out.tires.front_load);
    F::RestLoad.set(out.tires.rest_load);
    F::Downforce.set(out.tires.aero_load);
    F::Counter.set(out.counter);
    F::TorqueSteer.set(out.tires.torque_steer);
    F::Pull.set(out.tires.pull);
    F::Bump.set(out.tires.bump);
}

/// The throttle sent to the game this tick (NaN without a wheel) and whether rev matching
/// cuts it, for the CSV.
pub fn set_throttle(throttle_out: f32, rev_cut: bool) {
    FfbValue::ThrottleOut.set(throttle_out);
    FfbValue::RevCut.set(rev_cut as i32 as f32);
}

/// `Dryverpunk_Ffb(index: Int32) -> Float`: one value of the last FFB tick ([`FfbValue`]), NaN if
/// out of range.
pub fn ffb_value(index: i32) -> f32 {
    usize::try_from(index)
        .ok()
        .and_then(|i| FFB_VALUES.get(i))
        .map_or(f32::NAN, AtomicF32::load)
}

/// `Dryverpunk_PhysNames() -> String`: the CSV column names of the physics readout
/// (`game/wheel_phys.rs`), comma-separated, in `Dryverpunk_Phys` index order.
pub fn phys_names() -> RedString {
    RedString::from(game::wheel_phys::names().as_str())
}

/// `Dryverpunk_Phys(index: Int32) -> Float`: one physics readout value (NaN if unreadable).
pub fn phys_value(index: i32) -> f32 {
    usize::try_from(index).map_or(f32::NAN, game::wheel_phys::value)
}

/// `Dryverpunk_PhysSurface(wheel: Int32) -> String`: the surface under a wheel (its
/// physics material name), or "" when unknown.
pub fn phys_surface(wheel: i32) -> RedString {
    let name =
        usize::try_from(wheel).map_or_else(|_| String::new(), game::wheel_phys::surface_name);
    RedString::from(name.as_str())
}

/// Memory scan (`game/memscan.rs`) requests from CET, handled on the next plugin tick: a toggle,
/// a wanted state (-1 none, 0 stopped, 1 recording), and parsed poke commands.
static MEMSCAN_TOGGLE: AtomicBool = AtomicBool::new(false);
static MEMSCAN_SET: AtomicI32 = AtomicI32::new(-1);
static MEMSCAN_POKE: Mutex<Vec<game::memscan::PokeCommand>> = Mutex::new(Vec::new());
/// The memscan status line, and the current pokes as pasteable text, for CET.
static MEMSCAN_STATUS: Mutex<String> = Mutex::new(String::new());
static MEMSCAN_POKE_TEXT: Mutex<String> = Mutex::new(String::new());

/// The memory scan requests since the last tick, taken: a toggle, the wanted state
/// (`None`, or recording or not), and the poke commands.
pub fn take_memscan_requests() -> (bool, Option<bool>, Vec<game::memscan::PokeCommand>) {
    let toggle = MEMSCAN_TOGGLE.swap(false, Ordering::Relaxed);
    let set = MEMSCAN_SET.swap(-1, Ordering::Relaxed);
    let commands = std::mem::take(&mut *MEMSCAN_POKE.lock().unwrap_or_else(|e| e.into_inner()));
    (toggle, (set >= 0).then_some(set == 1), commands)
}

pub fn set_memscan_status(text: String) {
    *MEMSCAN_STATUS.lock().unwrap_or_else(|e| e.into_inner()) = text;
}

pub fn set_memscan_poke_text(text: String) {
    *MEMSCAN_POKE_TEXT.lock().unwrap_or_else(|e| e.into_inner()) = text;
}

/// `Dryverpunk_MemscanToggle()`: start or stop a memory scan recording (next tick).
pub fn memscan_toggle() {
    MEMSCAN_TOGGLE.store(true, Ordering::Relaxed);
}

/// `Dryverpunk_MemscanSet(on: Bool)`: start or stop a memory scan recording (next tick) unless
/// it's already in that state. F6 uses it to keep the scan in step with the CSV.
pub fn memscan_set(on: bool) {
    MEMSCAN_SET.store(i32::from(on), Ordering::Relaxed);
}

/// `Dryverpunk_MemscanPoke(text: String) -> String`: pasted poke lines, `path;kind[;value]`
/// (`game::memscan::parse_pokes`), for example "0xbc8 0x1c4;i32;1". A line with a value holds
/// it, one without watches it, `clear` drops all; the same path replaces. Returns an error text
/// (nothing applied), or "" when accepted.
pub fn memscan_poke(text: RedString) -> RedString {
    match game::memscan::parse_pokes(&text.to_string()) {
        Ok(commands) => {
            MEMSCAN_POKE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .extend(commands);
            RedString::from("")
        }
        Err(e) => RedString::from(e.as_str()),
    }
}

/// `Dryverpunk_MemscanPokeText() -> String`: the current pokes as pasteable lines.
pub fn memscan_poke_text() -> RedString {
    RedString::from(
        MEMSCAN_POKE_TEXT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_str(),
    )
}

/// `Dryverpunk_MemscanStatus() -> String`.
pub fn memscan_status() -> RedString {
    RedString::from(
        MEMSCAN_STATUS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_str(),
    )
}
