//! cyber-dryver RED4ext plugin.
//!
//! Current scope (docs/tasks/02-plugin-language.md, docs/tasks/03-device-ffb-in-game.md):
//! - log on load and report the per-tick rate of the `Running` state once a second;
//! - open the G923 with the game's window and log its inputs once a second;
//! - push the wheel while F10 (left) or F11 (right) is held and the game has focus;
//! - publish a live status text for the CET overlay (`cet/cyber-dryver/init.lua`)
//!   through the global native function `CyberDryver_Status`;
//! - feed the wheel and pedals to the game in one of three modes, chosen from the CET
//!   telemetry window: off, XInput (Xbox controller 0, `xinput.rs`) or direct (written
//!   into the player vehicle's driving inputs, `vehicle_input.rs`; the default).
//!
//! Force is zero unless a test key is held with the game focused, and every effect is
//! released when `Running` exits or the plugin unloads.

mod vehicle_input;
mod xinput;

use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use cyber_dryver_core::wheel::{AXIS_MAX, State, Wheel};
use red4ext_rs::log::{error, info, warn};
use red4ext_rs::{
    Exportable, GameApp, GlobalExport, Plugin, PluginOps, SdkEnv, SemVer, StateHandlerResult,
    StateListener, StateType, U16CStr, export_plugin_symbols, exports, global, wcstr,
};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VIRTUAL_KEY, VK_F6, VK_F7, VK_F10, VK_F11};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowThreadProcessId,
    IsWindowVisible,
};
use windows::core::BOOL;

/// Test force while F10/F11 is held, as a fraction of full scale.
const TEST_FORCE: f32 = 0.25;
const REPORT_EVERY: Duration = Duration::from_secs(1);
const RETRY_OPEN_EVERY: Duration = Duration::from_secs(5);

pub struct CyberDryver;

impl Plugin for CyberDryver {
    const NAME: &'static U16CStr = wcstr!("cyber-dryver");
    const AUTHOR: &'static U16CStr = wcstr!("cyber-dryver");
    const VERSION: SemVer = SemVer::new(0, 1, 0);

    fn exports() -> impl Exportable {
        exports![
            GlobalExport(global!(c"CyberDryver_Status", status)),
            GlobalExport(global!(c"CyberDryver_Steer", steer)),
            GlobalExport(global!(c"CyberDryver_Pedal", pedal)),
            GlobalExport(global!(c"CyberDryver_RecordPresses", record_presses)),
            GlobalExport(global!(c"CyberDryver_DumpPresses", dump_presses)),
            GlobalExport(global!(c"CyberDryver_InputMode", get_input_mode)),
            GlobalExport(global!(c"CyberDryver_SetInputMode", set_input_mode)),
        ]
    }

    fn on_load(env: &SdkEnv) {
        info!(env, "loaded (version {})", env!("CARGO_PKG_VERSION"));
        set_status("loaded; waiting for the game loop".into());
        xinput::install(env);
        vehicle_input::install(env);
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

/// The overlay text, written every tick by the game loop and read by CET. It has its own
/// lock so a CET call never waits on (or re-enters) the game-loop state in `PROBE`.
static STATUS: Mutex<String> = Mutex::new(String::new());

fn set_status(text: String) {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = text;
}

/// `CyberDryver_Status() -> String`, called from the CET overlay.
fn status() -> String {
    STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The wheel position (-1 left .. 1 right) as f32 bits, NaN without a wheel. Read by the
/// CET telemetry window so recordings line up wheel input with vehicle response.
static STEER: AtomicU32 = AtomicU32::new(NO_STEER);
const NO_STEER: u32 = 0x7FC0_0000; // f32::NAN

fn set_steer(value: f32) {
    STEER.store(value.to_bits(), Ordering::Relaxed);
}

/// F6 / F7 presses (with the game focused) since load. The CET telemetry window polls
/// these counters and toggles CSV recording / dumps the vehicle methods when they grow.
/// CET can't give its own hotkeys default keys, so the plugin reads the keys instead.
static RECORD_PRESSES: AtomicI32 = AtomicI32::new(0);
static DUMP_PRESSES: AtomicI32 = AtomicI32::new(0);

/// `CyberDryver_RecordPresses() -> Int32`: F6 presses so far.
fn record_presses() -> i32 {
    RECORD_PRESSES.load(Ordering::Relaxed)
}

/// `CyberDryver_DumpPresses() -> Int32`: F7 presses so far.
fn dump_presses() -> i32 {
    DUMP_PRESSES.load(Ordering::Relaxed)
}

/// How wheel input reaches the game (docs/tasks/04-xinput-steering-linearity.md).
#[derive(Clone, Copy, PartialEq, Eq)]
enum InputMode {
    /// No injection; keyboard/pad only.
    Off = 0,
    /// Option A: the G923 as Xbox controller 0.
    XInput = 1,
    /// Option B: write the player vehicle's driving inputs directly.
    Direct = 2,
}

impl InputMode {
    fn from_i32(v: i32) -> Self {
        match v {
            1 => InputMode::XInput,
            2 => InputMode::Direct,
            _ => InputMode::Off,
        }
    }

    fn name(self) -> &'static str {
        match self {
            InputMode::Off => "off",
            InputMode::XInput => "xinput",
            InputMode::Direct => "direct",
        }
    }
}

static INPUT_MODE: AtomicI32 = AtomicI32::new(InputMode::Direct as i32);

fn input_mode() -> InputMode {
    InputMode::from_i32(INPUT_MODE.load(Ordering::Relaxed))
}

/// `CyberDryver_InputMode() -> Int32`: 0 off, 1 XInput, 2 direct.
fn get_input_mode() -> i32 {
    INPUT_MODE.load(Ordering::Relaxed)
}

/// `CyberDryver_SetInputMode(mode: Int32)`: 0 off, 1 XInput, 2 direct.
fn set_input_mode(mode: i32) {
    INPUT_MODE.store(InputMode::from_i32(mode) as i32, Ordering::Relaxed);
}

/// Response curve: direct mode sends wheel^(1/exp); 1.0 is linear. With steering.yaml the
/// game responds linearly; 1.65 felt twitchy, linear felt slow near center (task 4).
const STEER_CURVE_EXP: f32 = 1.4;

/// Wheel travel (fraction of 900°, each way) for full lock in direct mode: 0.6 = ±270°,
/// 540° lock to lock. ±180° ran out of lock in corners (task 4).
const DIRECT_STEER_RANGE: f32 = 0.6;

/// Direct-mode steering: ±`DIRECT_STEER_RANGE` of wheel, optional curve, no deadzone
/// compensation (there's no stick for the game to apply one to).
fn direct_steer(wheel: f32) -> f32 {
    let s = (wheel / DIRECT_STEER_RANGE).clamp(-1.0, 1.0);
    if s.abs() < CENTER_EPSILON {
        0.0
    } else {
        s.signum() * s.abs().powf(1.0 / STEER_CURVE_EXP)
    }
}

/// `CyberDryver_Steer() -> Float`, called from the CET telemetry window.
fn steer() -> f32 {
    f32::from_bits(STEER.load(Ordering::Relaxed))
}

/// Pedals as 0 (released) .. 1 (pressed), f32 bits: throttle, brake, clutch. NaN without a
/// wheel. Read by the CET export telemetry window.
static PEDALS: [AtomicU32; 3] = [const { AtomicU32::new(NO_STEER) }; 3];

fn set_pedals(values: [f32; 3]) {
    for (slot, value) in PEDALS.iter().zip(values) {
        slot.store(value.to_bits(), Ordering::Relaxed);
    }
}

/// `CyberDryver_Pedal(index: Int32) -> Float`: 0 throttle, 1 brake, 2 clutch.
fn pedal(index: i32) -> f32 {
    usize::try_from(index).ok().and_then(|i| PEDALS.get(i)).map_or(f32::NAN, |p| f32::from_bits(p.load(Ordering::Relaxed)))
}

/// Plugin state, touched from the game's state callbacks.
struct Probe {
    window: Option<HWND>,
    wheel: Option<Wheel>,
    last_open_attempt: Option<Instant>,
    last_error: Option<String>,
    ticks: u64,
    ticks_since_report: u32,
    last_report: Instant,
    rate: f32,
    f6_down: bool,
    f7_down: bool,
    /// Per pedal (throttle, brake, clutch): has its axis reported a real value yet?
    pedal_seen: [bool; 3],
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
    xinput::deactivate();
    vehicle_input::deactivate();
    set_steer(f32::NAN);
    set_pedals([f32::NAN; 3]);
    set_status("released (game loop stopped)".into());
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

/// Axis indices in `State::axes` (X, Y, Z, Rx, Ry, Rz, slider 0, slider 1). The pedal axes
/// are the usual Logitech layout and match the axes that rest at +1.00; not yet confirmed
/// per pedal (docs/hardware/g923.md).
const STEER_AXIS: usize = 0;
const THROTTLE_AXIS: usize = 1;
const BRAKE_AXIS: usize = 5;
const CLUTCH_AXIS: usize = 6;

/// XInput mode: wheel travel (fraction of the 900° G HUB range, each way) that gives full
/// stick: 0.6 = ±270°, 540° lock to lock. Becomes a config value in Phase 1.
const STEER_RANGE: f32 = 0.6;
/// The game's left-stick deadzone as a fraction of full stick. Task 4's first wheel drive
/// (2026-11-24) saw no front-wheel response at steady steer up to ~0.24, matching the
/// standard XInput left-thumb deadzone (7849 / 32767).
const GAME_STICK_DEADZONE: f32 = 0.24;
/// Wheel jitter around center that stays exactly at zero stick.
const CENTER_EPSILON: f32 = 0.002;

/// The stick value for a wheel position (-1..1 over the full wheel range): scaled so
/// ±`STEER_RANGE` is full stick, then shifted past the game's deadzone so the smallest
/// wheel movement already steers.
fn stick_from_wheel(wheel: f32) -> f32 {
    let s = (wheel / STEER_RANGE).clamp(-1.0, 1.0);
    if s.abs() < CENTER_EPSILON {
        return 0.0;
    }
    s.signum() * (GAME_STICK_DEADZONE + (1.0 - GAME_STICK_DEADZONE) * s.abs())
}

/// A pedal axis as 0 (released, axis at +max) .. 1 (fully pressed, axis at -max).
fn pedal_value(raw: i32) -> f32 {
    ((1.0 - raw as f32 / AXIS_MAX as f32) / 2.0).clamp(0.0, 1.0)
}

fn down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) as u16 & 0x8000 != 0 }
}

fn axes_text(state: &State) -> String {
    let axes: Vec<String> = state.axes.iter().map(|a| format!("{:+.2}", *a as f32 / AXIS_MAX as f32)).collect();
    axes.join(" ")
}

fn buttons_text(state: &State) -> String {
    let buttons: Vec<String> = state.pressed().map(|b| b.to_string()).collect();
    buttons.join(",")
}

impl Probe {
    fn new() -> Self {
        Probe {
            window: None,
            wheel: None,
            last_open_attempt: None,
            last_error: None,
            ticks: 0,
            ticks_since_report: 0,
            last_report: Instant::now(),
            rate: 0.0,
            f6_down: false,
            f7_down: false,
            pedal_seen: [false; 3],
        }
    }

    fn fail(&mut self, env: &SdkEnv, message: String) {
        error!(env, "{message}");
        self.last_error = Some(message);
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
                info!(env, "opened {} ({:04X}:{:04X}); hold F10/F11 with the game focused to push left/right", i.name, i.vid, i.pid);
                self.wheel = Some(wheel);
                self.last_error = None;
            }
            Err(e) => self.fail(env, format!("could not open the wheel: {e} (retrying every {}s)", RETRY_OPEN_EVERY.as_secs())),
        }
    }

    /// What to inject into controller 0: steering linear over the full wheel range, and the
    /// pedals as 0..1. A pedal counts as released until its axis has reported once, because
    /// every axis reads 0 (half pressed) before the device's first report.
    fn injected(&mut self, state: &State) -> xinput::Injected {
        let mut pedal = |slot: usize, axis: usize| {
            let raw = state.axes[axis];
            self.pedal_seen[slot] |= raw != 0;
            if self.pedal_seen[slot] { pedal_value(raw) } else { 0.0 }
        };
        let throttle = pedal(0, THROTTLE_AXIS);
        let brake = pedal(1, BRAKE_AXIS);
        let clutch = pedal(2, CLUTCH_AXIS);
        set_pedals([throttle, brake, clutch]);
        xinput::Injected { steer: stick_from_wheel(state.axes[STEER_AXIS] as f32 / AXIS_MAX as f32), throttle, brake }
    }

    fn update(&mut self, env: &SdkEnv) {
        self.ticks += 1;
        self.ticks_since_report += 1;
        if self.wheel.is_none() {
            self.try_open(env);
        }

        let focused = self.window.is_some_and(|w| unsafe { GetForegroundWindow() } == w);
        // Count F6 / F7 presses (rising edges) for the CET telemetry window.
        let (f6, f7) = (focused && down(VK_F6), focused && down(VK_F7));
        if f6 && !self.f6_down {
            RECORD_PRESSES.fetch_add(1, Ordering::Relaxed);
        }
        if f7 && !self.f7_down {
            DUMP_PRESSES.fetch_add(1, Ordering::Relaxed);
        }
        (self.f6_down, self.f7_down) = (f6, f7);
        let force = match (focused, down(VK_F10), down(VK_F11)) {
            (true, true, false) => -TEST_FORCE,
            (true, false, true) => TEST_FORCE,
            _ => 0.0,
        };

        let mut input = None;
        let mut failure = None;
        if let Some(wheel) = &mut self.wheel {
            if let Err(e) = wheel.set_force(force) {
                failure = Some(format!("set_force failed: {e}"));
            }
            match wheel.poll() {
                Ok(state) => input = Some(state),
                Err(e) => failure = Some(format!("poll failed: {e}")),
            }
        }
        if let Some(message) = failure {
            self.fail(env, message);
        }
        set_steer(input.as_ref().map_or(f32::NAN, |s| s.axes[0] as f32 / AXIS_MAX as f32));
        if input.is_none() {
            set_pedals([f32::NAN; 3]);
        }

        // Feed the game through the selected path while the wheel is readable.
        vehicle_input::track_player_vehicle();
        let injected = input.as_ref().map(|state| self.injected(state));
        let mode = input_mode();
        match (injected, mode) {
            (Some(values), InputMode::XInput) => {
                xinput::publish(values);
                vehicle_input::deactivate();
            }
            // Direct writes bypass the game's input contexts, so only while the game has
            // focus (an alt-tabbed pedal press mustn't move the car).
            (Some(values), InputMode::Direct) if focused => {
                let wheel = input.as_ref().map_or(0.0, |s| s.axes[STEER_AXIS] as f32 / AXIS_MAX as f32);
                vehicle_input::publish(direct_steer(wheel), values.throttle, values.brake);
                xinput::deactivate();
            }
            _ => {
                xinput::deactivate();
                vehicle_input::deactivate();
            }
        }

        let report = self.last_report.elapsed() >= REPORT_EVERY;
        if report {
            self.rate = self.ticks_since_report as f32 / self.last_report.elapsed().as_secs_f32();
            self.ticks_since_report = 0;
            self.last_report = Instant::now();
        }

        let device = match &self.wheel {
            Some(wheel) => format!("{} ({:04X}:{:04X})", wheel.info().name, wheel.info().vid, wheel.info().pid),
            None => "no wheel".into(),
        };
        let mut text = format!("{device}\ntick {}  {:.0}/s  focused={focused}\nforce {force:+.2}  (F10 left, F11 right)", self.ticks, self.rate);
        text += &format!("\ninput mode: {}  (switch in the telemetry window)", mode.name());
        if let Some(values) = injected {
            text += &format!("\ninject: stick {:+.3}  throttle {:.2}  brake {:.2}", values.steer, values.throttle, values.brake);
        }
        text += &format!("\n{}\n{}", xinput::status(), vehicle_input::status());
        if let Some(state) = &input {
            text += &format!(
                "\nsteer {:+.3}  gear {}  dpad {}\naxes [{}]\nbuttons [{}]",
                state.axes[0] as f32 / AXIS_MAX as f32,
                state.gear(),
                state.dpad(),
                axes_text(state),
                buttons_text(state)
            );
            if report {
                info!(env, "tick {} ({:.0}/s) focused={focused} force={force:+.2} gear={} dpad={} axes=[{}] buttons=[{}]", self.ticks, self.rate, state.gear(), state.dpad(), axes_text(state), buttons_text(state));
            }
        } else if report {
            info!(env, "tick {} ({:.0}/s) focused={focused}, no wheel", self.ticks, self.rate);
        }
        if let Some(message) = &self.last_error {
            text += &format!("\nlast error: {message}");
        }
        set_status(text);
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
