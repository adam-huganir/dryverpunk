//! External handbrake (docs/using/hardware/handbrake.md): a standalone USB lever, read as its own
//! DirectInput device next to the wheel. The game's handbrake is on or off, so an analog
//! lever counts as pulled past `handbrake.on_at`, with hysteresis. `pad_buttons.rs` turns it
//! into the pad's handbrake button, ORed with the wheel's handbrake button.
//!
//! Off by default (`handbrake.enabled`): looking for a device means enumerating every game
//! controller, which isn't free, and it retries every few seconds until one is found.

use std::time::{Duration, Instant};

use dryverpunk_core::directinput::{DeviceInfo, InputDevice, list_devices};
use dryverpunk_core::input::{AXIS_MAX, AXIS_MIN};
use dryverpunk_core::profile::AXIS_NAMES;
use red4ext_rs::SdkEnv;
use red4ext_rs::log::{info, warn};
use windows::Win32::Foundation::HWND;

use crate::settings::Settings;

const RETRY_OPEN_EVERY: Duration = Duration::from_secs(5);
/// The lever turns off this far below `handbrake.on_at`.
const HYSTERESIS: f32 = 0.1;

#[derive(Default)]
pub struct Handbrake {
    device: Option<InputDevice>,
    last_attempt: Option<Instant>,
    /// The attached devices were logged (once per load, at the first search).
    listed: bool,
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

/// Log every attached game controller with its VID and PID, for the device settings.
pub fn log_controllers(env: &SdkEnv) {
    match list_devices() {
        Ok(devices) => {
            for d in devices {
                info!(
                    env,
                    "game controller: {} ({:04X}:{:04X} = VID {} PID {}){}",
                    d.name,
                    d.vid,
                    d.pid,
                    d.vid,
                    d.pid,
                    if d.force_feedback {
                        ", force feedback"
                    } else {
                        ""
                    }
                );
            }
        }
        Err(e) => warn!(env, "could not list game controllers: {e}"),
    }
}

impl Handbrake {
    /// Read the lever; true while pulled. Opens (and re-opens) the device as needed.
    pub fn update(&mut self, env: &SdkEnv, window: Option<HWND>, s: &Settings) -> bool {
        if !s.lever_enabled {
            *self = Handbrake {
                listed: self.listed,
                ..Default::default()
            };
            self.value = f32::NAN;
            return false;
        }
        if self.device.is_none() {
            self.try_open(env, window, s);
        }
        let Some(device) = &mut self.device else {
            self.value = f32::NAN;
            return false;
        };
        let state = match device.poll() {
            Ok(state) => state,
            Err(e) => {
                // Unplugged: not pulled, and look for it again.
                warn!(env, "handbrake poll failed: {e}; reopening");
                *self = Handbrake {
                    listed: self.listed,
                    last_attempt: Some(Instant::now()),
                    ..Default::default()
                };
                self.value = f32::NAN;
                return false;
            }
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

    fn try_open(&mut self, env: &SdkEnv, window: Option<HWND>, s: &Settings) {
        if self
            .last_attempt
            .is_some_and(|t| t.elapsed() < RETRY_OPEN_EVERY)
        {
            return;
        }
        self.last_attempt = Some(Instant::now());
        let Some(window) = window else { return };
        if !self.listed {
            self.listed = true;
            log_controllers(env);
        }
        // A failure is quiet: it retries every few seconds until the lever is plugged in.
        if let Ok(device) = InputDevice::open(window, |d| picks(d, s)) {
            let i = device.info();
            let mode = match usize::try_from(s.lever_axis) {
                Ok(a) => format!("axis {}", AXIS_NAMES[a.min(7)]),
                Err(_) => format!("button {}", s.lever_button),
            };
            info!(
                env,
                "opened handbrake {} ({:04X}:{:04X}), {mode}", i.name, i.vid, i.pid
            );
            self.device = Some(device);
        }
    }

    /// One line for the overlay.
    pub fn text(&self, s: &Settings) -> String {
        if !s.lever_enabled {
            return "off".into();
        }
        match &self.device {
            None => "searching".into(),
            Some(d) if self.value.is_nan() => {
                format!("{}: {}", d.info().name, if self.on { "ON" } else { "off" })
            }
            Some(d) => format!(
                "{}: {:.2} (on at {:.2}) {}",
                d.info().name,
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
