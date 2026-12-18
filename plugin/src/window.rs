//! The game's window and keyboard: finding the main window (the wheel is opened with it, and
//! the keys and focus checks use it) and whether one of Dryverpunk's own hotkeys is held.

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

/// The keys that move a game menu and are held now, such as `Right, D`; empty with none. Only
/// these few are ever looked at.
pub fn held_menu_keys() -> String {
    const KEYS: [(&str, u16); 8] = [
        ("Left", 0x25),
        ("Up", 0x26),
        ("Right", 0x27),
        ("Down", 0x28),
        ("A", 0x41),
        ("D", 0x44),
        ("S", 0x53),
        ("W", 0x57),
    ];
    KEYS.iter()
        .filter(|(_, key)| down(VIRTUAL_KEY(*key)))
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(", ")
}
