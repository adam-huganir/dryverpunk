//! Logitech rev lights through the wheel's own DirectInput device.

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::null_mut;

use windows::Win32::Devices::HumanInterfaceDevice::DIEFFESCAPE;
use windows::core::Result;

use super::Wheel;

impl Wheel {
    /// Show `rpm` on the wheel's rev lights through the Logitech driver (G HUB or LGS), as
    /// a DirectInput escape on this same device: the first light comes on at
    /// `first_led_on`, all are lit from just below `red_line` (above it they stay lit: the
    /// driver doesn't flash them on the G923, so a caller that wants a blink does it itself).
    /// Any units work as long as the three agree (0..1 here). This is the path behind
    /// the Logitech SDK's `LogiPlayLedsDInput`; the escape's layout (command 0, then size,
    /// version 1 and the three floats) is from ikt32's GTAVManualTransmission
    /// (docs/references/credits.md). It goes through this device, so nothing else opens the
    /// wheel (a second handle breaks the force feedback). Other wheels and drivers reject it or
    /// ignore it.
    pub fn play_leds(&mut self, rpm: f32, first_led_on: f32, red_line: f32) -> Result<()> {
        /// The escape's input, as the driver reads it.
        #[repr(C)]
        struct LedData {
            size: u32,
            version: u32,
            rpm: f32,
            first_led_on: f32,
            red_line: f32,
        }
        const COMMAND_LEDS: u32 = 0;
        const VERSION: u32 = 1;
        let mut data = LedData {
            size: size_of::<LedData>() as u32,
            version: VERSION,
            rpm,
            first_led_on,
            red_line,
        };
        let mut escape = DIEFFESCAPE {
            dwSize: size_of::<DIEFFESCAPE>() as u32,
            dwCommand: COMMAND_LEDS,
            lpvInBuffer: &mut data as *mut _ as *mut c_void,
            cbInBuffer: size_of::<LedData>() as u32,
            lpvOutBuffer: null_mut(),
            cbOutBuffer: 0,
        };
        unsafe { self.device.Escape(&mut escape) }
    }
}
