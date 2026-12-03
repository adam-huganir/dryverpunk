//! Separate pedals (docs/using/hardware/wheels.md#separate-pedals): a USB pedal set on its own
//! device, such as Moza or Fanatec pedals next to a Logitech wheel. When it's enabled and
//! found, throttle, brake and clutch come from its axes instead of the wheel's; the wheel
//! group's axis settings then pick the pedal device's axes. Read on the game tick, opened
//! non-exclusively (`InputDevice`), like the external handbrake (`handbrake.rs`).
//!
//! Off by default (`pedals.enabled`): finding it enumerates every game controller, retried
//! every few seconds until one is found. Until then the wheel's own pedal axes are used.

use std::time::{Duration, Instant};

use dryverpunk_core::directinput::{DeviceInfo, InputDevice};
use dryverpunk_core::input::State;
use red4ext_rs::SdkEnv;
use red4ext_rs::log::{info, warn};
use windows::Win32::Foundation::HWND;

use crate::settings::Settings;

const RETRY_OPEN_EVERY: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct Pedals {
    device: Option<InputDevice>,
    last_attempt: Option<Instant>,
    /// The attached devices were logged (once per load, at the first search).
    listed: bool,
    /// The pedal device's state this tick; None when disabled, not found or unplugged.
    pub state: Option<State>,
}

/// Whether the settings pick `d`: its VID (and PID, if set), else a controller without
/// force feedback whose name has "pedal" in it.
fn picks(d: &DeviceInfo, s: &Settings) -> bool {
    if s.pedals_vid > 0 {
        i32::from(d.vid) == s.pedals_vid && (s.pedals_pid <= 0 || i32::from(d.pid) == s.pedals_pid)
    } else {
        !d.force_feedback && d.name.to_lowercase().contains("pedal")
    }
}

impl Pedals {
    /// Read the pedal device; opens (and re-opens) it as needed. Sets `state`.
    pub fn update(&mut self, env: &SdkEnv, window: Option<HWND>, s: &Settings) {
        if !s.pedals_enabled {
            *self = Pedals {
                listed: self.listed,
                ..Default::default()
            };
            return;
        }
        if self.device.is_none() {
            self.try_open(env, window, s);
        }
        self.state = match self.device.as_mut().map(InputDevice::poll) {
            Some(Ok(state)) => Some(state),
            Some(Err(e)) => {
                // Unplugged: back to the wheel's pedals, and look for it again.
                warn!(env, "pedal device poll failed: {e}; reopening");
                *self = Pedals {
                    listed: self.listed,
                    last_attempt: Some(Instant::now()),
                    ..Default::default()
                };
                None
            }
            None => None,
        };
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
            crate::handbrake::log_controllers(env);
        }
        // A failure is quiet: it retries every few seconds until the pedals are plugged in.
        if let Ok(device) = InputDevice::open(window, |d| picks(d, s)) {
            let i = device.info();
            info!(
                env,
                "opened pedals {} ({:04X}:{:04X})", i.name, i.vid, i.pid
            );
            self.device = Some(device);
        }
    }

    /// One line for the overlay.
    pub fn text(&self, s: &Settings) -> String {
        match (&self.device, s.pedals_enabled) {
            (_, false) => "on the wheel".into(),
            (None, true) => "searching (using the wheel's)".into(),
            (Some(d), true) => d.info().name.clone(),
        }
    }
}
