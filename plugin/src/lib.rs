//! cyber-dryver RED4ext plugin.
//!
//! Current scope (docs/tasks/02-plugin-language.md, docs/tasks/03-device-ffb-in-game.md):
//! - log on load and report the per-tick rate of the `Running` state once a second;
//! - open the G923 with the game's window and log its inputs once a second;
//! - push the wheel while F9 (left) or F10 (right) is held and the game has focus.
//!
//! Force is zero unless a test key is held with the game focused, and every effect is
//! released when `Running` exits or the plugin unloads.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use cyber_dryver_core::wheel::{AXIS_MAX, Wheel};
use red4ext_rs::log::{error, info, warn};
use red4ext_rs::{
    GameApp, Plugin, PluginOps, SdkEnv, SemVer, StateHandlerResult, StateListener, StateType,
    U16CStr, export_plugin_symbols, wcstr,
};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VIRTUAL_KEY, VK_F9, VK_F10};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowThreadProcessId,
    IsWindowVisible,
};
use windows::core::BOOL;

/// Test force while F9/F10 is held, as a fraction of full scale.
const TEST_FORCE: f32 = 0.25;
const REPORT_EVERY: Duration = Duration::from_secs(1);
const RETRY_OPEN_EVERY: Duration = Duration::from_secs(5);

pub struct CyberDryver;

impl Plugin for CyberDryver {
    const NAME: &'static U16CStr = wcstr!("cyber-dryver");
    const AUTHOR: &'static U16CStr = wcstr!("cyber-dryver");
    const VERSION: SemVer = SemVer::new(0, 1, 0);

    fn on_load(env: &SdkEnv) {
        info!(env, "loaded (version {})", env!("CARGO_PKG_VERSION"));
        let listener = StateListener::default()
            .with_on_update(on_running_update)
            .with_on_exit(on_running_exit);
        if !env.add_listener(StateType::Running, listener) {
            error!(env, "could not register the Running state listener");
        }
    }

    fn on_unload(env: &SdkEnv) {
        release();
        info!(env, "unloaded");
    }
}

export_plugin_symbols!(CyberDryver);

/// Plugin state, touched from the game's state callbacks.
struct Probe {
    window: Option<HWND>,
    wheel: Option<Wheel>,
    last_open_attempt: Option<Instant>,
    ticks: u64,
    ticks_since_report: u32,
    last_report: Instant,
}

// SAFETY: the state callbacks run on the game's main thread; `on_unload` only drops the
// wheel. The mutex serializes every access, and DirectInput tolerates use from the
// thread that didn't create it for these calls.
unsafe impl Send for Probe {}

static PROBE: Mutex<Option<Probe>> = Mutex::new(None);

fn release() {
    let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    // Dropping the wheel stops and unloads every effect.
    *probe = None;
}

/// The game's main window: the first visible, unowned top-level window of this process.
fn game_window() -> Option<HWND> {
    unsafe extern "system" fn visit(hwnd: HWND, found: LPARAM) -> BOOL {
        let found = unsafe { &mut *(found.0 as *mut Option<HWND>) };
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        let owned = unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok_and(|o| !o.is_invalid());
        if pid == unsafe { GetCurrentProcessId() } && unsafe { IsWindowVisible(hwnd) }.as_bool() && !owned {
            *found = Some(hwnd);
            return BOOL(0); // stop enumerating
        }
        BOOL(1)
    }
    let mut found: Option<HWND> = None;
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut found as *mut _ as isize)) };
    found
}

fn class_name(hwnd: HWND) -> String {
    let mut buffer = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..len])
}

fn down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) as u16 & 0x8000 != 0 }
}

impl Probe {
    fn new() -> Self {
        Probe { window: None, wheel: None, last_open_attempt: None, ticks: 0, ticks_since_report: 0, last_report: Instant::now() }
    }

    fn try_open(&mut self, env: &SdkEnv) {
        if self.last_open_attempt.is_some_and(|t| t.elapsed() < RETRY_OPEN_EVERY) {
            return;
        }
        self.last_open_attempt = Some(Instant::now());
        let Some(window) = game_window() else {
            warn!(env, "game window not found yet");
            return;
        };
        info!(env, "game window {:?} class \"{}\"", window.0, class_name(window));
        self.window = Some(window);
        match Wheel::open(window) {
            Ok(wheel) => {
                let i = wheel.info();
                info!(env, "opened {} ({:04X}:{:04X}); hold F9/F10 with the game focused to push left/right", i.name, i.vid, i.pid);
                self.wheel = Some(wheel);
            }
            Err(e) => error!(env, "could not open the wheel: {e} (retrying every {}s)", RETRY_OPEN_EVERY.as_secs()),
        }
    }

    fn update(&mut self, env: &SdkEnv) {
        self.ticks += 1;
        self.ticks_since_report += 1;
        if self.wheel.is_none() {
            self.try_open(env);
        }

        let focused = self.window.is_some_and(|w| unsafe { GetForegroundWindow() } == w);
        let force = match (focused, down(VK_F9), down(VK_F10)) {
            (true, true, false) => -TEST_FORCE,
            (true, false, true) => TEST_FORCE,
            _ => 0.0,
        };

        let mut input = None;
        if let Some(wheel) = &mut self.wheel {
            if let Err(e) = wheel.set_force(force) {
                error!(env, "set_force failed: {e}");
            }
            match wheel.poll() {
                Ok(state) => input = Some(state),
                Err(e) => error!(env, "poll failed: {e}"),
            }
        }

        if self.last_report.elapsed() >= REPORT_EVERY {
            let rate = self.ticks_since_report as f32 / self.last_report.elapsed().as_secs_f32();
            match input {
                Some(state) => {
                    let axes: Vec<String> = state.axes.iter().map(|a| format!("{:+.2}", *a as f32 / AXIS_MAX as f32)).collect();
                    let buttons: Vec<String> = state.pressed().map(|b| b.to_string()).collect();
                    info!(env, "tick {} ({rate:.0}/s) focused={focused} force={force:+.2} axes=[{}] buttons=[{}]", self.ticks, axes.join(" "), buttons.join(","));
                }
                None => info!(env, "tick {} ({rate:.0}/s) focused={focused}, no wheel", self.ticks),
            }
            self.ticks_since_report = 0;
            self.last_report = Instant::now();
        }
    }
}

unsafe extern "C" fn on_running_update(_app: &GameApp) -> StateHandlerResult {
    let env = CyberDryver::env();
    let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    probe.get_or_insert_with(Probe::new).update(env);
    StateHandlerResult::Running
}

unsafe extern "C" fn on_running_exit(_app: &GameApp) -> StateHandlerResult {
    release();
    info!(CyberDryver::env(), "Running state exited; force released");
    StateHandlerResult::Finished
}
