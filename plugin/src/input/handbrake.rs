//! External handbrake (docs/using/hardware/handbrake.md): a standalone USB lever, read as its own
//! DirectInput device next to the wheel. The game's handbrake is on or off, so an analog
//! lever counts as pulled past `handbrake.on_at`, with hysteresis. `pad_buttons.rs` turns it
//! into the pad's handbrake button, ORed with the wheel's handbrake button.
//!
//! Off by default (`handbrake.enabled`): looking for a device means enumerating every game
//! controller, which isn't free, and it retries every few seconds until one is found.

use dryverpunk_core::directinput::DeviceInfo;
use dryverpunk_core::input::{AXIS_MAX, AXIS_MIN};
use dryverpunk_core::profile::AXIS_NAMES;
use red4ext_rs::SdkEnv;
use windows::Win32::Foundation::HWND;

use super::external_device::ExternalDevice;
use crate::settings::Settings;

/// The lever turns off this far below `handbrake.on_at`.
const HYSTERESIS: f32 = 0.1;

#[derive(Default)]
pub struct Handbrake {
    device: ExternalDevice,
    /// The axis has reported a real value: until then it reads 0, half pulled.
    seen: bool,
    on: bool,
    /// The lever 0 (released) .. 1 (pulled), or NaN in button mode or without a device.
    pub value: f32,
}

/// Whether the settings pick `d`: its VID (and PID, if set), else a name with "handbrake".
fn picks(d: &DeviceInfo, s: &Settings) -> bool {
    if s.lever_vid > 0 {
        i32::from(d.vid) == s.lever_vid && (s.lever_pid <= 0 || i32::from(d.pid) == s.lever_pid)
    } else {
        !d.force_feedback && d.name.to_lowercase().contains("handbrake")
    }
}

/// An axis as 0..1 over its range, flipped if `invert`.
fn lever_value(raw: i32, invert: bool) -> f32 {
    let v = ((raw - AXIS_MIN) as f32 / (AXIS_MAX - AXIS_MIN) as f32).clamp(0.0, 1.0);
    if invert { 1.0 - v } else { v }
}

/// On past `on_at`; once on, off only below `on_at - HYSTERESIS`.
fn pulled(was_on: bool, value: f32, on_at: f32) -> bool {
    if was_on {
        value >= (on_at - HYSTERESIS).max(0.0)
    } else {
        value > on_at
    }
}

impl Handbrake {
    /// Read the lever; true while pulled. Opens (and re-opens) the device as needed.
    pub fn update(&mut self, env: &SdkEnv, window: Option<HWND>, s: &Settings) -> bool {
        let state = if s.lever_enabled {
            let mode = || match usize::try_from(s.lever_axis) {
                Ok(a) => format!(", axis {}", AXIS_NAMES[a.min(7)]),
                Err(_) => format!(", button {}", s.lever_button),
            };
            self.device
                .poll(env, window, "handbrake", |d| picks(d, s), mode)
        } else {
            self.device.close();
            None
        };
        let Some(state) = state else {
            // Off, missing or unplugged: not pulled, and the axis unseen until it reports.
            self.seen = false;
            self.on = false;
            self.value = f32::NAN;
            return false;
        };
        self.on = match usize::try_from(s.lever_axis) {
            Ok(axis) => {
                let raw = state.axes[axis.min(7)];
                self.seen |= raw != 0;
                self.value = if self.seen {
                    lever_value(raw, s.lever_invert)
                } else {
                    0.0
                };
                pulled(self.on, self.value, s.lever_on_at)
            }
            Err(_) => {
                self.value = f32::NAN;
                let button = usize::try_from(s.lever_button).unwrap_or(0);
                state.buttons.get(button).is_some_and(|&b| b)
            }
        };
        self.on
    }

    /// The connected external handbrake device, if open.
    pub fn device_info(&self) -> Option<&DeviceInfo> {
        self.device.info()
    }

    /// Whether the external handbrake lever/button is currently triggering the handbrake.
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// One line for the overlay.
    pub fn text(&self, s: &Settings) -> String {
        if !s.lever_enabled {
            return "off".into();
        }
        match self.device.info() {
            None => "searching".into(),
            Some(d) if self.value.is_nan() => {
                format!("{}: {}", d.name, if self.on { "ON" } else { "off" })
            }
            Some(d) => format!(
                "{}: {:.2} (on at {:.2}) {}",
                d.name,
                self.value,
                s.lever_on_at,
                if self.on { "ON" } else { "off" }
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lever_scales_and_inverts() {
        assert_eq!(lever_value(AXIS_MIN, false), 0.0);
        assert_eq!(lever_value(AXIS_MAX, false), 1.0);
        assert_eq!(lever_value(AXIS_MAX, true), 0.0);
    }

    #[test]
    fn pulled_has_hysteresis() {
        assert!(!pulled(false, 0.3, 0.3));
        assert!(pulled(false, 0.31, 0.3));
        // On: stays on until under 0.2.
        assert!(pulled(true, 0.25, 0.3));
        assert!(!pulled(true, 0.19, 0.3));
    }
}
