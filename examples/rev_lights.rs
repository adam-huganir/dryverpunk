//! Rev-light probe (docs/using/hardware/g923.md#rev-lights): sweeps the wheel's rev lights up and
//! down, then blinks them, through the Logitech driver: a DirectInput escape on the wheel
//! device (`Wheel::play_leds`, the path behind the Logitech SDK's `LogiPlayLedsDInput`).
//! Needs G HUB running. It opens the wheel the way the plugin does but plays no force.

use std::thread::sleep;
use std::time::Duration;

use dryverpunk::wheel::Wheel;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, RegisterClassW, WINDOW_EX_STYLE, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{Result, w};

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

fn hidden_window() -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: w!("dryverpunk_leds"),
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("dryverpunk_leds"),
            w!("Dryverpunk rev-light probe"),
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

/// The first light at 0.1, all lit from just below 0.9. Over the red line the driver keeps
/// them all lit (it doesn't flash them on the G923, 2026-12-01), so the probe blinks them the
/// way the plugin does: all lit, then dark, every 100 ms.
fn driver() -> Result<()> {
    let mut wheel = Wheel::open(hidden_window()?)?;
    println!("opened {} ({})", wheel.info().name, wheel.profile().name);
    let step = Duration::from_millis(100);
    let (first, red) = (0.1, 0.9);
    for _ in 0..2 {
        for i in (0..=10).chain((0..10).rev()) {
            let rpm = i as f32 / 10.0;
            println!("rpm {rpm:.1}");
            wheel.play_leds(rpm, first, red)?;
            sleep(step);
        }
    }
    println!("over the red line for 3 s, blinking as the plugin does");
    for i in 0..30 {
        wheel.play_leds(if i % 2 == 0 { 1.0 } else { 0.0 }, first, red)?;
        sleep(step);
    }
    println!("hold rpm 0.5 for 10 s (does it stay lit without refreshes?)");
    wheel.play_leds(0.5, first, red)?;
    sleep(Duration::from_secs(10));
    wheel.play_leds(0.0, first, red)?;
    println!("done");
    Ok(())
}

fn main() -> Result<()> {
    driver()
}
