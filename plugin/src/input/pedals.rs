//! Separate pedals (docs/using/hardware/wheels.md#separate-pedals): a USB pedal set on its own
//! device, such as Moza or Fanatec pedals next to a Logitech wheel. When it's enabled and
//! found, throttle, brake and clutch come from its axes instead of the wheel's; the wheel
//! group's axis settings then pick the pedal device's axes. Read on the game tick, opened
//! non-exclusively (`external_device.rs`), like the external handbrake (`handbrake.rs`).
//!
//! Off by default (`pedals.enabled`): finding it enumerates every game controller, retried
//! every few seconds until one is found. Until then the wheel's own pedal axes are used.

use dryverpunk_core::directinput::DeviceInfo;
use dryverpunk_core::input::State;
use red4ext_rs::SdkEnv;
use windows::Win32::Foundation::HWND;

use super::external_device::ExternalDevice;
use crate::settings::Settings;

#[derive(Default)]
pub struct Pedals {
    device: ExternalDevice,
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
            self.device.close();
            self.state = None;
            return;
        }
        // Missing or unplugged: the wheel's pedals.
        self.state = self
            .device
            .poll(env, window, "pedals", |d| picks(d, s), String::new);
    }

    /// The connected separate pedal device, if open.
    pub fn device_info(&self) -> Option<&DeviceInfo> {
        self.device.info()
    }

    /// One line for the overlay.
    pub fn text(&self, s: &Settings) -> String {
        match (self.device.info(), s.pedals_enabled) {
            (_, false) => "on the wheel".into(),
            (None, true) => "searching (using the wheel's)".into(),
            (Some(d), true) => d.name.clone(),
        }
    }
}
