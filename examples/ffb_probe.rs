//! Wheel probe: open the wheel outside the game, show its axes and buttons, and play a
//! constant force on a key press.
//!
//!     cargo run --example ffb_probe            # interactive probe
//!     cargo run --example ffb_probe -- --list  # only list attached game controllers
//!
//! Keys (read globally, so they work while another window has focus):
//!   Left / Right  hold to push the wheel left / right at the current level
//!   Up / Down     raise / lower the level in 5% steps (capped at 50%)
//!   Esc           quit (Ctrl+C also quits; force is released either way)
//!
//! Force is zero unless an arrow key is held, so letting go always stops the wheel.

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use dryverpunk::directinput::{self, Wheel};
use dryverpunk::input::AXIS_MAX;
use dryverpunk::profile;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RIGHT, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, RegisterClassW, WINDOW_EX_STYLE, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{BOOL, Result, w};

const MAX_LEVEL: f32 = 0.5;
const STEP: f32 = 0.05;

static QUIT: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn on_ctrl(_: u32) -> BOOL {
    QUIT.store(true, Ordering::SeqCst);
    BOOL(1)
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

/// An invisible top-level window: DirectInput needs one for exclusive (FFB) access.
fn hidden_window() -> Result<HWND> {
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
            w!("Dryverpunk probe"),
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

fn down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) as u16 & 0x8000 != 0 }
}

/// Like `down`, but true only on the poll where the key was first pressed.
fn pressed(key: VIRTUAL_KEY, was: &mut bool) -> bool {
    let now = down(key);
    let edge = now && !*was;
    *was = now;
    edge
}

fn list() -> Result<()> {
    let devices = directinput::list_devices()?;
    if devices.is_empty() {
        println!("no game controllers attached");
    }
    for d in devices {
        let profile = match profile::known(d.vid, d.pid) {
            Some(p) => p.name,
            None if d.force_feedback && d.driving => profile::GENERIC.name,
            None if d.force_feedback => "not a wheel type: not opened",
            None => "no force feedback: not opened",
        };
        println!(
            "{:04X}:{:04X}  ffb={:<5}  {}  [{}]",
            d.vid, d.pid, d.force_feedback, d.name, profile
        );
    }
    Ok(())
}

fn main() -> Result<()> {
    if std::env::args().any(|a| a == "--list") {
        return list();
    }
    unsafe { SetConsoleCtrlHandler(Some(on_ctrl), true)? };

    let mut wheel = Wheel::open(hidden_window()?)?;
    let info = wheel.info();
    println!(
        "opened {} ({:04X}:{:04X}), profile {}",
        info.name,
        info.vid,
        info.pid,
        wheel.profile().name
    );
    let reverse = wheel.profile().shifter_reverse_button;
    println!("Left/Right: push   Up/Down: level   Esc: quit\n");

    let mut level = 0.2_f32;
    let (mut up, mut dn) = (false, false);
    let mut last_print = Instant::now();
    let mut seen = [false; 128];
    while !QUIT.load(Ordering::SeqCst) && !down(VK_ESCAPE) {
        if pressed(VK_UP, &mut up) {
            level = (level + STEP).min(MAX_LEVEL);
        }
        if pressed(VK_DOWN, &mut dn) {
            level = (level - STEP).max(0.0);
        }
        let force = match (down(VK_LEFT), down(VK_RIGHT)) {
            (true, false) => -level,
            (false, true) => level,
            _ => 0.0,
        };
        wheel.set_force(force)?;
        let state = wheel.poll()?;
        // Latch every button seen since the last print, so a press shorter than the print
        // interval (a dial click is a brief pulse) still shows.
        for b in state.pressed() {
            seen[b] = true;
        }

        if last_print.elapsed() >= Duration::from_millis(50) {
            last_print = Instant::now();
            let mut state = state;
            state.buttons = std::mem::replace(&mut seen, [false; 128]);
            let axes: Vec<String> = state
                .axes
                .iter()
                .map(|a| format!("{:+.2}", *a as f32 / AXIS_MAX as f32))
                .collect();
            let buttons: Vec<String> = state.pressed().map(|b| b.to_string()).collect();
            print!(
                "\rX Y Z Rx Ry Rz S0 S1 = [{}]  dpad={:<10}  gear={}  buttons=[{}]  level={:.0}%  force={:+.2}   \x1b[K",
                axes.join(" "),
                state.dpad(),
                reverse.map_or("-".to_string(), |r| state.gear(r).to_string()),
                buttons.join(","),
                level * 100.0,
                force,
            );
            let _ = std::io::stdout().flush();
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    wheel.set_force(0.0)?;
    println!("\nreleased force, exiting");
    Ok(())
}
