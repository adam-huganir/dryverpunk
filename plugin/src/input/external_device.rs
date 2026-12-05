//! A game controller next to the wheel, such as separate pedals or a handbrake lever: opened
//! non-exclusively (`InputDevice`, so SimHub and others can still read it) once the settings
//! pick it, polled on the game tick, and looked for again every few seconds while it's missing
//! or after it's unplugged.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use dryverpunk_core::directinput::{DeviceInfo, InputDevice, list_devices};
use dryverpunk_core::input::State;
use red4ext_rs::SdkEnv;
use red4ext_rs::log::{info, warn};
use windows::Win32::Foundation::HWND;

const RETRY_OPEN_EVERY: Duration = Duration::from_secs(5);

/// Log every attached game controller with its VID and PID, for the device settings.
pub fn log_controllers(env: &SdkEnv) {
    match list_devices() {
        Ok(devices) => {
            for d in devices {
                info!(
                    env,
                    "game controller: {} ({:04X}:{:04X} = VID {} PID {}), type 0x{:02X}{}",
                    d.name,
                    d.vid,
                    d.pid,
                    d.vid,
                    d.pid,
                    d.dev_type,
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

/// The attached controllers are logged once per load, at the first search by any device.
static LISTED: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
pub struct ExternalDevice {
    device: Option<InputDevice>,
    last_attempt: Option<Instant>,
}

impl ExternalDevice {
    /// Close it (disabled in the settings); the next poll looks for it at once.
    pub fn close(&mut self) {
        *self = ExternalDevice::default();
    }

    /// Poll the device, opening it as needed with the first controller `picks` accepts. `what`
    /// names it in the log; `detail` adds to the "opened" line. `None` while it's missing, and
    /// on the tick it's unplugged.
    pub fn poll(
        &mut self,
        env: &SdkEnv,
        window: Option<HWND>,
        what: &str,
        picks: impl Fn(&DeviceInfo) -> bool,
        detail: impl FnOnce() -> String,
    ) -> Option<State> {
        if self.device.is_none() {
            self.try_open(env, window, what, picks, detail);
        }
        match self.device.as_mut()?.poll() {
            Ok(state) => Some(state),
            Err(e) => {
                warn!(env, "{what} poll failed: {e}; reopening");
                *self = ExternalDevice {
                    device: None,
                    last_attempt: Some(Instant::now()),
                };
                None
            }
        }
    }

    fn try_open(
        &mut self,
        env: &SdkEnv,
        window: Option<HWND>,
        what: &str,
        picks: impl Fn(&DeviceInfo) -> bool,
        detail: impl FnOnce() -> String,
    ) {
        if self
            .last_attempt
            .is_some_and(|t| t.elapsed() < RETRY_OPEN_EVERY)
        {
            return;
        }
        self.last_attempt = Some(Instant::now());
        let Some(window) = window else { return };
        if !LISTED.swap(true, Ordering::Relaxed) {
            log_controllers(env);
        }
        // A failure is quiet: it retries every few seconds until the device is plugged in.
        if let Ok(device) = InputDevice::open(window, picks) {
            let i = device.info();
            info!(
                env,
                "opened {what} {} ({:04X}:{:04X}){}",
                i.name,
                i.vid,
                i.pid,
                detail()
            );
            self.device = Some(device);
        }
    }

    /// The open device's name and IDs.
    pub fn info(&self) -> Option<&DeviceInfo> {
        self.device.as_ref().map(InputDevice::info)
    }
}
