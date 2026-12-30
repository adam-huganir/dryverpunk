//! Helpers shared by the bench probes: a hidden window to open the wheel with (DirectInput's
//! exclusive mode needs one), and stopping on Esc or Ctrl+C.

// Each probe uses only some of these.
#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VIRTUAL_KEY, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, RegisterClassW, WINDOW_EX_STYLE, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{BOOL, HSTRING, PCWSTR, Result, w};

static QUIT: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn on_ctrl(_: u32) -> BOOL {
    QUIT.store(true, Ordering::SeqCst);
    BOOL(1)
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

/// A hidden top-level window of this process, titled `title`, to open the wheel with.
pub fn hidden_window(title: &str) -> Result<HWND> {
    let title = HSTRING::from(title);
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: w!("dryverpunk_probe"),
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("dryverpunk_probe"),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    }
}

/// Catch Ctrl+C, so the probe stops through [`quit`] and releases the force.
pub fn stop_on_ctrl_c() -> Result<()> {
    unsafe { SetConsoleCtrlHandler(Some(on_ctrl), true) }
}

/// Ctrl+C was pressed, or Esc is held.
pub fn quit() -> bool {
    QUIT.load(Ordering::SeqCst) || down(VK_ESCAPE)
}

/// Whether `key` is held now.
pub fn down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) as u16 & 0x8000 != 0 }
}
