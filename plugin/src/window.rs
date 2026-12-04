//! The game's window and keyboard: finding the main window (the wheel is opened with it, and
//! the keys and focus checks use it) and reading allowlisted key states.

use dryverpunk_core::telemetry_export::dump_format::driving_key;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VIRTUAL_KEY};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetClassNameW, GetWindow, GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::BOOL;

/// The game's main window: the first visible, unowned top-level window of this process.
pub fn game_window() -> Option<HWND> {
    unsafe extern "system" fn visit(hwnd: HWND, found: LPARAM) -> BOOL {
        let found = unsafe { &mut *(found.0 as *mut Option<HWND>) };
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        let owned = unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok_and(|o| !o.is_invalid());
        if pid == unsafe { GetCurrentProcessId() }
            && unsafe { IsWindowVisible(hwnd) }.as_bool()
            && !owned
        {
            *found = Some(hwnd);
            return BOOL(0); // stop enumerating
        }
        BOOL(1)
    }
    let mut found: Option<HWND> = None;
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut found as *mut _ as isize)) };
    found
}

/// The window class name, for the log.
pub fn class_name(hwnd: HWND) -> String {
    let mut buffer = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..len])
}

/// Whether `key` is held now.
pub fn down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) as u16 & 0x8000 != 0 }
}

/// Fixed allowlist of driving, menu and default CET overlay virtual keys mapped to
/// [`driving_key`] bits. Arbitrary typing keys (general letters, digits, punctuation, Enter,
/// Backspace, Esc) are never polled.
const ALLOWLIST: &[(u16, u64)] = &[
    (0x57, driving_key::W),
    (0x41, driving_key::A),
    (0x53, driving_key::S),
    (0x44, driving_key::D),
    (0x26, driving_key::UP),
    (0x28, driving_key::DOWN),
    (0x25, driving_key::LEFT),
    (0x27, driving_key::RIGHT),
    (0x20, driving_key::SPACE),
    (0xA0, driving_key::LSHIFT),
    (0xA2, driving_key::LCTRL),
    (0xA4, driving_key::LALT),
    (0x46, driving_key::F),
    (0x51, driving_key::Q),
    (0x45, driving_key::E),
    (0x56, driving_key::V),
    (0x52, driving_key::R),
    (0x48, driving_key::H),
    (0x42, driving_key::B),
    (0x43, driving_key::C),
    (0x09, driving_key::TAB),
    (0x49, driving_key::I),
    (0x4A, driving_key::J),
    (0x4B, driving_key::K),
    (0x50, driving_key::P),
    (0xC0, driving_key::CET_TILDE),
];

/// Poll only the 29-bit driving/menu/CET/Dryverpunk allowlist. Callers must enforce all
/// privacy gates (debug dump on, active driving, focused desktop window, no menu/overlay,
/// and settle cooldown) before invoking this.
pub fn driving_keys_mask(ffb_kill_vk: i32, gearbox_toggle_vk: i32, record_vk: i32) -> u64 {
    let mut mask = 0u64;
    for &(vk, bit) in ALLOWLIST {
        if down(VIRTUAL_KEY(vk)) {
            mask |= bit;
        }
    }
    let check_bound = |code: i32, bit: u64, mask: &mut u64| {
        if (1..=254).contains(&code) && down(VIRTUAL_KEY(code as u16)) {
            *mask |= bit;
        }
    };
    check_bound(ffb_kill_vk, driving_key::DRYVERPUNK_FFB_KILL, &mut mask);
    check_bound(
        gearbox_toggle_vk,
        driving_key::DRYVERPUNK_GEARBOX_TOGGLE,
        &mut mask,
    );
    check_bound(record_vk, driving_key::DRYVERPUNK_RECORD, &mut mask);
    mask
}
