//! Input injection, Option A (docs/design/architecture.md, docs/tasks/04-xinput-steering-linearity.md):
//! detour `XInputGetState` so the game sees the G923 as Xbox controller 0.
//!
//! - wheel → left stick X, throttle pedal → right trigger, brake pedal → left trigger;
//! - a real pad on index 0 still works: its other inputs pass through, and the triggers
//!   use whichever of pad and pedal is pressed further;
//! - with no real pad, controller 0 reports as connected while injection is active.
//!
//! Buttons are separate from the axes ([`publish_buttons`]), so they work in every input mode:
//! the wheel's buttons are ORed onto controller 0's (docs/using/input-mappings.md). With only
//! buttons on, the sticks and triggers are the real pad's (or zero).
//!
//! The game loop publishes values with [`publish`]; the detour only reads atomics, so it
//! never blocks whichever thread the game polls input on.
//!
//! Rumble: `XInputSetState` for controller 0 is detoured too. The game's two motor levels are
//! recorded ([`rumble`]) and, unless the setting `input.game_rumble` is on, dropped (the call
//! reports success). On the G923 Xbox edition the rim moved with no hands and against our
//! force while driving, and only in the game (docs/tasks/08-ffb/08.2-centering.md); the
//! game's rumble reaching the wheel is the suspect.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};

use dryverpunk_core::profile::pad;
use red4ext_rs::log::{error, info};
use red4ext_rs::{SdkEnv, hooks};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::core::{PCWSTR, s, w};

/// `XINPUT_GAMEPAD`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XInputGamepad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

/// `XINPUT_STATE`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XInputState {
    pub packet_number: u32,
    pub gamepad: XInputGamepad,
}

const ERROR_SUCCESS: u32 = 0;

/// Modules that may provide the game's `XInputGetState`, most likely first. The game
/// imports it from XINPUT9_1_0.dll (checked with dumpbin on game 2.5).
const MODULES: [PCWSTR; 3] = [
    w!("XINPUT9_1_0.dll"),
    w!("xinput1_4.dll"),
    w!("xinput1_3.dll"),
];

hooks! {
    static XINPUT_GET_STATE: fn(index: u32, state: *mut XInputState) -> u32;
}

hooks! {
    static XINPUT_SET_STATE: fn(index: u32, vibration: *mut XInputVibration) -> u32;
}

/// `XINPUT_VIBRATION`: left (low-frequency) and right (high-frequency) motor, 0..65535.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XInputVibration {
    pub left: u16,
    pub right: u16,
}

/// The game's last rumble request for controller 0 (left << 16 | right), how many it sent,
/// and whether it's passed on.
static RUMBLE: AtomicU32 = AtomicU32::new(0);
static RUMBLE_CALLS: AtomicU32 = AtomicU32::new(0);
static PASS_RUMBLE: AtomicBool = AtomicBool::new(false);

static ACTIVE: AtomicBool = AtomicBool::new(false);
static STEER: AtomicI32 = AtomicI32::new(0);
static THROTTLE: AtomicU32 = AtomicU32::new(0);
static BRAKE: AtomicU32 = AtomicU32::new(0);
static BUTTONS_ACTIVE: AtomicBool = AtomicBool::new(false);
static BUTTONS: AtomicU32 = AtomicU32::new(0);
/// Bumped whenever the published values change, so the packet number changes too.
static PACKET: AtomicU32 = AtomicU32::new(0);

static CALLS: AtomicU32 = AtomicU32::new(0);
static REAL_PAD: AtomicBool = AtomicBool::new(false);
static INSTALLED: AtomicBool = AtomicBool::new(false);

/// Values injected into controller 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Injected {
    /// -1 (full left) .. 1 (full right).
    pub steer: f32,
    /// 0 .. 1.
    pub throttle: f32,
    /// 0 .. 1.
    pub brake: f32,
}

impl Injected {
    fn stick(&self) -> i32 {
        (self.steer.clamp(-1.0, 1.0) * 32767.0).round() as i32
    }

    fn trigger(value: f32) -> u32 {
        (value.clamp(0.0, 1.0) * 255.0).round() as u32
    }
}

/// Attach the `XInputGetState` detour. Call once from `on_load`.
pub fn install(env: &SdkEnv) {
    for module_name in MODULES {
        let Ok(module) = (unsafe { GetModuleHandleW(module_name) }) else {
            continue;
        };
        let Some(proc) = (unsafe { GetProcAddress(module, s!("XInputGetState")) }) else {
            continue;
        };
        let name = unsafe { module_name.to_string() }.unwrap_or_default();
        // SAFETY: XInputGetState is `DWORD WINAPI (DWORD, XINPUT_STATE*)`; on x64 the
        // Windows and C calling conventions are the same.
        let target: unsafe extern "C" fn(u32, *mut XInputState) -> u32 =
            unsafe { std::mem::transmute(proc) };
        if unsafe { env.attach_hook(XINPUT_GET_STATE, target, detour) } {
            INSTALLED.store(true, Ordering::Relaxed);
            info!(
                env,
                "hooked XInputGetState in {name} at {:p}", proc as *const ()
            );
        } else {
            error!(env, "could not hook XInputGetState in {name}");
        }
        match unsafe { GetProcAddress(module, s!("XInputSetState")) } {
            Some(proc) => {
                // SAFETY: XInputSetState is `DWORD WINAPI (DWORD, XINPUT_VIBRATION*)`.
                let target: unsafe extern "C" fn(u32, *mut XInputVibration) -> u32 =
                    unsafe { std::mem::transmute(proc) };
                if unsafe { env.attach_hook(XINPUT_SET_STATE, target, set_state_detour) } {
                    info!(
                        env,
                        "hooked XInputSetState in {name} at {:p}", proc as *const ()
                    );
                } else {
                    error!(env, "could not hook XInputSetState in {name}");
                }
            }
            None => error!(env, "no XInputSetState in {name}"),
        }
        return;
    }
    error!(env, "no XInput module loaded; wheel input injection is off");
}

/// Publish the values for controller 0 and turn injection on.
pub fn publish(values: Injected) {
    let stick = values.stick();
    let throttle = Injected::trigger(values.throttle);
    let brake = Injected::trigger(values.brake);
    let changed = (STEER.swap(stick, Ordering::Relaxed) != stick)
        | (THROTTLE.swap(throttle, Ordering::Relaxed) != throttle)
        | (BRAKE.swap(brake, Ordering::Relaxed) != brake);
    if changed {
        PACKET.fetch_add(1, Ordering::Relaxed);
    }
    ACTIVE.store(true, Ordering::Release);
}

/// Stop injecting the axes; controller 0's sticks and triggers are the real pad's again.
pub fn deactivate() {
    ACTIVE.store(false, Ordering::Release);
    PACKET.fetch_add(1, Ordering::Relaxed);
}

/// Publish the held pad buttons (`XINPUT_GAMEPAD_*` bits) and turn button injection on.
/// Keep it on (with 0) rather than turning it off and on, so a controller 0 that exists
/// only through us doesn't disconnect and reconnect.
pub fn publish_buttons(buttons: u16) {
    if BUTTONS.swap(u32::from(buttons), Ordering::Relaxed) != u32::from(buttons) {
        PACKET.fetch_add(1, Ordering::Relaxed);
    }
    BUTTONS_ACTIVE.store(true, Ordering::Release);
}

/// Stop injecting buttons.
pub fn deactivate_buttons() {
    BUTTONS.store(0, Ordering::Relaxed);
    BUTTONS_ACTIVE.store(false, Ordering::Release);
    PACKET.fetch_add(1, Ordering::Relaxed);
}

/// Pass the game's rumble on to controller 0 (setting `input.game_rumble`).
pub fn set_pass_rumble(pass: bool) {
    PASS_RUMBLE.store(pass, Ordering::Relaxed);
}

/// The game's last rumble request for controller 0, left and right motor as 0..1, and how
/// many requests it has made.
pub fn rumble() -> (f32, f32, u32) {
    let v = RUMBLE.load(Ordering::Relaxed);
    (
        (v >> 16) as f32 / 65535.0,
        (v & 0xFFFF) as f32 / 65535.0,
        RUMBLE_CALLS.load(Ordering::Relaxed),
    )
}

unsafe extern "C" fn set_state_detour(
    index: u32,
    vibration: *mut XInputVibration,
    original: unsafe extern "C" fn(u32, *mut XInputVibration) -> u32,
) -> u32 {
    if index != 0 || vibration.is_null() {
        return unsafe { original(index, vibration) };
    }
    let v = unsafe { *vibration };
    RUMBLE.store(
        u32::from(v.left) << 16 | u32::from(v.right),
        Ordering::Relaxed,
    );
    RUMBLE_CALLS.fetch_add(1, Ordering::Relaxed);
    if PASS_RUMBLE.load(Ordering::Relaxed) {
        return unsafe { original(index, vibration) };
    }
    // Dropped: make sure the motors are off (a level sent before this one may still run),
    // then report success as the real call would.
    let mut off = XInputVibration::default();
    let _ = unsafe { original(index, &mut off) };
    ERROR_SUCCESS
}

/// One status line for the overlay.
pub fn status() -> String {
    format!(
        "hook {}  calls {}  real pad {}  buttons {}",
        if INSTALLED.load(Ordering::Relaxed) {
            "on"
        } else {
            "OFF"
        },
        CALLS.load(Ordering::Relaxed),
        REAL_PAD.load(Ordering::Relaxed),
        if BUTTONS_ACTIVE.load(Ordering::Relaxed) {
            pad::text(BUTTONS.load(Ordering::Relaxed) as u16)
        } else {
            "off".into()
        },
    )
}

unsafe extern "C" fn detour(
    index: u32,
    state: *mut XInputState,
    original: unsafe extern "C" fn(u32, *mut XInputState) -> u32,
) -> u32 {
    let result = unsafe { original(index, state) };
    if index != 0 {
        return result;
    }
    CALLS.fetch_add(1, Ordering::Relaxed);
    REAL_PAD.store(result == ERROR_SUCCESS, Ordering::Relaxed);
    let axes = ACTIVE.load(Ordering::Acquire);
    let buttons = BUTTONS_ACTIVE.load(Ordering::Acquire);
    if !(axes || buttons) || state.is_null() {
        return result;
    }
    let state = unsafe { &mut *state };
    if result != ERROR_SUCCESS {
        *state = XInputState::default();
    }
    let pad = &mut state.gamepad;
    if axes {
        pad.thumb_lx = STEER.load(Ordering::Relaxed) as i16;
        pad.right_trigger = pad
            .right_trigger
            .max(THROTTLE.load(Ordering::Relaxed) as u8);
        pad.left_trigger = pad.left_trigger.max(BRAKE.load(Ordering::Relaxed) as u8);
    }
    if buttons {
        pad.buttons |= BUTTONS.load(Ordering::Relaxed) as u16;
    }
    // The game treats an unchanged packet number as unchanged input.
    state.packet_number = state
        .packet_number
        .wrapping_add(PACKET.load(Ordering::Relaxed));
    ERROR_SUCCESS
}
