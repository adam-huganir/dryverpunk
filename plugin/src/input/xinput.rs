//! The `XInputGetState` detour: the wheel's buttons and D-pad as Xbox controller 0's buttons
//! ([`publish_buttons`], whether or not `general.enabled` injects the wheel; docs/using/input-mappings.md). They're ORed
//! onto a real pad's; the sticks and triggers stay the real pad's (or zero). With no real pad,
//! controller 0 reports as connected while buttons are on.
//!
//! The game loop publishes values with [`publish_buttons`]; the detour only reads atomics, so
//! it never blocks whichever thread the game polls input on.
//!
//! Rumble: `XInputSetState` for controller 0 is detoured too. The game's two motor levels are
//! recorded ([`rumble`]) and, unless the setting `input.game_rumble` is on, dropped (the call
//! reports success): on wheels that appear as an Xbox controller (the G923 Xbox edition) the
//! game's rumble can reach the wheel's motor and turn the rim.

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::log::{error, info};
use dryverpunk_core::pad;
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
/// imports it from XINPUT9_1_0.dll (checked with dumpbin on game 2.50).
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

static BUTTONS_ACTIVE: AtomicBool = AtomicBool::new(false);
static BUTTONS: AtomicU32 = AtomicU32::new(0);
/// Bumped whenever the published values change, so the packet number changes too.
static PACKET: AtomicU32 = AtomicU32::new(0);

static CALLS: AtomicU32 = AtomicU32::new(0);
static REAL_PAD: AtomicBool = AtomicBool::new(false);
static INSTALLED: AtomicBool = AtomicBool::new(false);
/// Real controller 0 gamepad snapshot (before Dryverpunk ORs injected buttons), packed into
/// three lock-free atomics: `(buttons | lt<<16 | rt<<24)`, `(lx | ly<<16)`, `(rx | ry<<16)`.
static REAL_BTN_TRIG: AtomicU32 = AtomicU32::new(0);
static REAL_STICK_L: AtomicU32 = AtomicU32::new(0);
static REAL_STICK_R: AtomicU32 = AtomicU32::new(0);

/// What the game last read from controllers 0 to 3, as [`Returned`].
static RETURNED: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];

/// A controller as the game reads it, packed: connected, the buttons, and which triggers and
/// stick directions are past XInput's own dead zones. For the log.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Returned(u32);

const CONNECTED: u32 = 1 << 31;
/// The bits after the 16 buttons, in order.
const AXES: [&str; 10] = [
    "LT",
    "RT",
    "left stick left",
    "left stick right",
    "left stick down",
    "left stick up",
    "right stick left",
    "right stick right",
    "right stick down",
    "right stick up",
];
/// XInput's own dead zones (`XINPUT_GAMEPAD_TRIGGER_THRESHOLD`, `_LEFT_THUMB_DEADZONE`,
/// `_RIGHT_THUMB_DEADZONE`).
const TRIGGER_DEAD: u8 = 30;
const LEFT_DEAD: i16 = 7849;
const RIGHT_DEAD: i16 = 8689;

impl Returned {
    fn new(g: &XInputGamepad) -> Returned {
        let axes = [
            g.left_trigger > TRIGGER_DEAD,
            g.right_trigger > TRIGGER_DEAD,
            g.thumb_lx < -LEFT_DEAD,
            g.thumb_lx > LEFT_DEAD,
            g.thumb_ly < -LEFT_DEAD,
            g.thumb_ly > LEFT_DEAD,
            g.thumb_rx < -RIGHT_DEAD,
            g.thumb_rx > RIGHT_DEAD,
            g.thumb_ry < -RIGHT_DEAD,
            g.thumb_ry > RIGHT_DEAD,
        ];
        let bits = axes
            .iter()
            .enumerate()
            .filter(|(_, on)| **on)
            .fold(0, |bits, (i, _)| bits | 1 << (16 + i));
        Returned(CONNECTED | u32::from(g.buttons) | bits)
    }
}

impl fmt::Display for Returned {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.0 & CONNECTED == 0 {
            return f.write_str("not connected");
        }
        write!(f, "buttons {}", pad::text((self.0 & 0xFFFF) as u16))?;
        for (i, name) in AXES.iter().enumerate() {
            if self.0 & (1 << (16 + i)) != 0 {
                write!(f, ", {name}")?;
            }
        }
        Ok(())
    }
}

/// What the game last read from controller `index` (0 to 3), Dryverpunk's buttons included.
pub fn returned(index: usize) -> Returned {
    Returned(RETURNED.get(index).map_or(0, |r| r.load(Ordering::Relaxed)))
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
    error!(
        env,
        "no XInput module loaded; wheel buttons as pad buttons are off"
    );
}

/// Publish the held pad buttons (`XINPUT_GAMEPAD_*` bits) and turn button injection on.
/// Keep it on (with 0) rather than turning it off and on, so a controller 0 that exists
/// only through us doesn't disconnect and reconnect.
pub fn publish_buttons(buttons: u16) {
    if BUTTONS.swap(u32::from(buttons), Ordering::AcqRel) != u32::from(buttons) {
        PACKET.fetch_add(1, Ordering::Release);
    }
    BUTTONS_ACTIVE.store(true, Ordering::Release);
}

/// Stop injecting buttons.
pub fn deactivate_buttons() {
    BUTTONS.store(0, Ordering::Relaxed);
    BUTTONS_ACTIVE.store(false, Ordering::Release);
    PACKET.fetch_add(1, Ordering::Release);
}

/// Pass the game's rumble on to controller 0 (setting `input.game_rumble`).
pub fn set_pass_rumble(pass: bool) {
    PASS_RUMBLE.store(pass, Ordering::Relaxed);
}

/// Raw controller 0 rumble request (`left`, `right`, `0..65535`).
pub fn rumble_raw() -> (u16, u16) {
    let v = RUMBLE.load(Ordering::Relaxed);
    ((v >> 16) as u16, (v & 0xFFFF) as u16)
}

/// Whether the XInput hooks were installed.
pub fn is_installed() -> bool {
    INSTALLED.load(Ordering::Relaxed)
}

/// Real controller 0 state (connected flag + physical gamepad snapshot before Dryverpunk ORs
/// injected wheel buttons).
pub fn real_state() -> (bool, XInputGamepad) {
    // Acquire pairs with the detour's Release: a connected flag comes with its payload.
    let connected = REAL_PAD.load(Ordering::Acquire);
    if !connected {
        return (false, XInputGamepad::default());
    }
    let bt = REAL_BTN_TRIG.load(Ordering::Relaxed);
    let sl = REAL_STICK_L.load(Ordering::Relaxed);
    let sr = REAL_STICK_R.load(Ordering::Relaxed);
    (
        true,
        XInputGamepad {
            buttons: (bt & 0xFFFF) as u16,
            left_trigger: ((bt >> 16) & 0xFF) as u8,
            right_trigger: ((bt >> 24) & 0xFF) as u8,
            thumb_lx: (sl & 0xFFFF) as i16,
            thumb_ly: ((sl >> 16) & 0xFFFF) as i16,
            thumb_rx: (sr & 0xFFFF) as i16,
            thumb_ry: ((sr >> 16) & 0xFFFF) as i16,
        },
    )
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
    let result = unsafe { get_state(index, state, original) };
    if let Some(slot) = RETURNED.get(index as usize) {
        let read = if result == ERROR_SUCCESS && !state.is_null() {
            Returned::new(unsafe { &(*state).gamepad })
        } else {
            Returned::default()
        };
        slot.store(read.0, Ordering::Relaxed);
    }
    result
}

/// The call itself: the real state, with Dryverpunk's buttons added to controller 0's.
unsafe fn get_state(
    index: u32,
    state: *mut XInputState,
    original: unsafe extern "C" fn(u32, *mut XInputState) -> u32,
) -> u32 {
    let result = unsafe { original(index, state) };
    if index != 0 {
        return result;
    }
    CALLS.fetch_add(1, Ordering::Relaxed);
    let connected = result == ERROR_SUCCESS && !state.is_null();
    if connected {
        let g = unsafe { (*state).gamepad };
        REAL_BTN_TRIG.store(
            u32::from(g.buttons)
                | (u32::from(g.left_trigger) << 16)
                | (u32::from(g.right_trigger) << 24),
            Ordering::Relaxed,
        );
        REAL_STICK_L.store(
            u32::from(g.thumb_lx as u16) | (u32::from(g.thumb_ly as u16) << 16),
            Ordering::Relaxed,
        );
        REAL_STICK_R.store(
            u32::from(g.thumb_rx as u16) | (u32::from(g.thumb_ry as u16) << 16),
            Ordering::Relaxed,
        );
    } else {
        REAL_BTN_TRIG.store(0, Ordering::Relaxed);
        REAL_STICK_L.store(0, Ordering::Relaxed);
        REAL_STICK_R.store(0, Ordering::Relaxed);
    }
    // Published after the payload so `real_state` never sees a connected pad with stale values.
    REAL_PAD.store(connected, Ordering::Release);
    if !BUTTONS_ACTIVE.load(Ordering::Acquire) || state.is_null() {
        return result;
    }
    let state = unsafe { &mut *state };
    if result != ERROR_SUCCESS {
        *state = XInputState::default();
    }
    // The game treats an unchanged packet number as unchanged input, so the number is read
    // before the buttons and bumped after them: a change in between then shows up again under
    // the next number. The other way round the game could take the new number with the old
    // buttons and never see one let go (a menu that keeps moving).
    let packet = PACKET.load(Ordering::Acquire);
    state.gamepad.buttons |= BUTTONS.load(Ordering::Acquire) as u16;
    state.packet_number = state.packet_number.wrapping_add(packet);
    ERROR_SUCCESS
}

#[cfg(test)]
mod tests {
    use super::{Returned, XInputGamepad};

    #[test]
    fn a_controller_reads_as_text() {
        let pad = XInputGamepad {
            buttons: dryverpunk_core::pad::A,
            right_trigger: 255,
            thumb_lx: 32767,
            thumb_ly: -5000,
            ..XInputGamepad::default()
        };
        assert_eq!(
            Returned::new(&pad).to_string(),
            "buttons A, RT, left stick right"
        );
        assert_eq!(
            Returned::new(&XInputGamepad::default()).to_string(),
            "buttons -"
        );
        assert_eq!(Returned::default().to_string(), "not connected");
    }
}
