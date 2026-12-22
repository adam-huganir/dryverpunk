//! The game loop: each tick of the game's `Running` state, on the game thread, [`Probe::update`]
//! reads the wheel and the car, computes the frame's force feedback, writes the gear and the
//! inputs, and publishes values for the scripts. Each phase is its own method, run in order on
//! the values of one [`Tick`].

mod blinker;
mod mapping;
mod prnd;
mod recording;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::log::{info, warn};
use dryverpunk_core::directinput::DeviceInfo;
use dryverpunk_core::input::{Gear, State};
use dryverpunk_core::{ffb, gearbox, pad, profile, steering, telemetry_export};
use red4ext_rs::{GameApp, PluginOps, SdkEnv, StateHandlerResult};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::natives::hud::{self, Hud};
use crate::natives::status::{pedal, set_pedals, set_status, set_steer};
use crate::natives::{car, status, telemetry};
use crate::settings::{self, Settings};
use crate::{
    Dryverpunk, device, env_scan, game, input, natives, paths, rev_lights, triage, version, vr,
    window,
};
use input::bind::{
    Accepts, Axis, Bind, DeviceId, Input, Inputs, ShifterBind, Source, Trigger, WORDS,
};
use mapping::{Mapping, effective_steer_range_deg, steer_command};

const REPORT_EVERY: Duration = Duration::from_secs(1);
const RETRY_OPEN_EVERY: Duration = Duration::from_secs(5);
/// Time dilation below this (radial menu, scanner, slow-mo) closes the FFB gate.
const SLOWED_TIME: f32 = 0.95;
/// Settle delay after the focus, menu, overlay and active-driving gates open before the
/// game's input is captured in `.drvp` dumps.
const INPUT_SETTLE: Duration = Duration::from_millis(500);
/// Switching the manual gearbox on above this speed (m/s) keeps the game's gear.
const ADOPT_GEAR_SPEED: f32 = 1.0;
/// Strict clutch is on with the H-shifter but no clutch pedal is mapped ([`strict_without_clutch`]).
static STRICT_WITHOUT_CLUTCH: AtomicBool = AtomicBool::new(false);

/// A warning for the Dryverpunk window when strict clutch is on with the H-shifter and no clutch
/// pedal is mapped: every gear the H-shifter picks then stalls the engine.
pub fn strict_without_clutch() -> Option<&'static str> {
    STRICT_WITHOUT_CLUTCH.load(Ordering::Relaxed).then_some(
        "Strict clutch is on, but no clutch pedal is mapped (Dryverpunk: Advanced, Custom wheel overrides, Clutch axis), so every H-shifter gear stalls the engine. Map the clutch pedal, or turn Strict clutch off.",
    )
}

/// The engine start bind held this long while the engine runs switches it off (the ignition).
/// Long enough that a stray thumb at speed doesn't.
const SWITCH_OFF_HOLD: Duration = Duration::from_millis(700);
/// With the engine start bind unset and strict clutch, the throttle past this starts the engine.
const START_THROTTLE: f32 = 0.5;
/// The cruise bind held this long sets the speed and switches cruise on; shorter is a tap.
const CRUISE_HOLD: Duration = Duration::from_millis(500);
/// Delete: clears the bind row that listens.
const DELETE_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0x2E);
/// The FFB kill switch's key, which no setting can unbind (docs/design/ffb/safety.md).
const KILL_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0x13);
/// The middle mouse button: a middle click on a bind's row puts back its default.
const MIDDLE_BUTTON: VIRTUAL_KEY = VIRTUAL_KEY(0x04);

#[derive(Default)]
struct InputGate {
    opened_at: Option<Instant>,
}

impl InputGate {
    fn allow(&mut self, all_gates_open: bool, now: Instant) -> bool {
        if !all_gates_open {
            self.opened_at = None;
            return false;
        }
        let since = *self.opened_at.get_or_insert(now);
        now.saturating_duration_since(since) >= INPUT_SETTLE
    }
}

/// How wheel input reaches the game (follows `general.enabled`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum InputMode {
    /// No injection; keyboard/pad only.
    Off = 0,
    /// Write the player vehicle's driving inputs directly (`game/input_hook.rs`).
    Direct = 1,
}

impl InputMode {
    fn from_enabled(enabled: bool) -> Self {
        if enabled {
            InputMode::Direct
        } else {
            InputMode::Off
        }
    }

    fn name(self) -> &'static str {
        match self {
            InputMode::Off => "off",
            InputMode::Direct => "direct",
        }
    }
}

/// The pedals to inject this tick, 0..1.
#[derive(Clone, Copy, Debug, Default)]
struct Pedals {
    throttle: f32,
    brake: f32,
}

/// Plugin state, touched from the game's state callbacks.
struct Probe {
    window: Option<HWND>,
    /// The last search for the game window (the device thread starts once it is found).
    last_open_attempt: Option<Instant>,
    last_error: Option<String>,
    ticks: u64,
    ticks_since_report: u32,
    last_report: Instant,
    rate: f32,
    /// The device thread's wheel and latest state, taken each frame (device.rs).
    device: device::Snapshot,
    /// The actions held last tick (they act on a press): [`Action`].
    actions_held: [bool; ACTIONS],
    /// `ffb.enabled` last tick, to see it switched on (it clears the kill switch).
    ffb_on_was: Option<bool>,
    /// The Vehicle binds held last tick (`mapping::VEHICLE_ACTIONS`).
    vehicle_held: [bool; mapping::VEHICLE_ACTIONS.len()],
    /// How each action's input acts: tap, hold, double tap and the modifier's layer
    /// (`input/gesture.rs`).
    gestures: input::gesture::Gestures,
    /// A row that binds gestures, reading the gesture made (`input/gesture.rs`).
    capture: input::gesture::Capture,
    /// The blinker a Vehicle bind turned on, cancelled when the wheel comes back
    /// (`blinker.rs`).
    blinker: blinker::BlinkerCancel,
    ffb: ffb::Ffb,
    /// The game's handbrake is held through the pad (its bind, the lever or the H-shifter's
    /// handbrake gate), while focused and driving.
    handbrake: bool,
    /// The external handbrake lever (`input/handbrake.rs`).
    lever: input::handbrake::Handbrake,
    /// A Mod Settings bind row listening for its input (`input/bind.rs`).
    listener: input::bind::Listener,
    /// The middle mouse button was down last tick (a middle click on a bind's row resets it).
    middle_held: bool,
    /// The input just bound on a row, as its binds read it, until it's let go: a button
    /// pressed to bind a row is still down once the row stops listening, and mustn't then
    /// act (B going back a screen and closing the page before Apply).
    just_bound: Option<Bind>,
    /// The devices binds read besides the wheel (`input/devices.rs`).
    devices: input::devices::Devices,
    /// The paddles' sequential gear.
    paddles: gearbox::Sequential,
    /// The H-shifter's positions past six forward gears.
    high_gears: gearbox::HighGears,
    /// The last forward gear that stayed engaged (the "last gear" for `high_gears`).
    high_last: gearbox::SettledGear,
    /// The H-shifter's settled position, the clutch pedal as pressed or not, and clutch to
    /// shift (setting `gearbox.clutch_to_shift`), with the car its lever state belongs to.
    h_lever: gearbox::Lever,
    clutch_pedal: gearbox::ClutchPedal,
    clutch_shift: gearbox::ClutchToShift,
    over_rev_hold: gearbox::OverRevHold,
    hill: gearbox::HillHold,
    /// 1st or R held still with the clutch up, for strict clutch's stall (`gearbox::Blocked`).
    blocked: gearbox::Blocked,
    /// The latching parking brake (`handbrake.park`), and whether the driver pulled away last
    /// tick, which lets it go.
    park: gearbox::ParkBrake,
    pulls_away: bool,
    /// A stamp of the gear table last written to the log.
    gear_table_logged: u64,
    /// The down paddle was held back last tick (the gear below would over-rev), for one log
    /// line per press.
    down_waited: bool,
    clutch_shift_for: usize,
    /// The car, manual gearbox and paddle-shift state the gearbox start belongs to; when any
    /// changes the paddles start again from neutral (or the game's gear while driving), and
    /// the H-shifter is ignored until it moves (`gearbox::LeverStart`), so a new car doesn't
    /// get the last car's gear or the lever's resting gate.
    paddles_for: (usize, bool, bool),
    lever_start: gearbox::LeverStart,
    /// The gear while the H-shifter is ignored and the paddles don't shift: neutral, or the
    /// game's gear when the manual gearbox came on while driving.
    start_gear: dryverpunk_core::input::Gear,
    /// Memory scan recorder and poke (`game/memscan.rs`).
    memscan: game::memscan::Memscan,
    /// Manual gearbox (`game/transmission.rs`).
    gearbox: game::transmission::Gearbox,
    /// The other driving mods already warned about this session ([`Self::other_mods`]).
    mods_warned: Vec<&'static str>,
    /// Cruise control, and its three binds' last state.
    cruise: dryverpunk_core::cruise::Cruise,
    cruise_held: [bool; 3],
    /// The cruise bind: held since, and its hold already set the speed.
    cruise_since: Option<Instant>,
    cruise_set: bool,
    /// What slows the car: the neutral brake, rolling resistance and air drag.
    resistance: game::resistance::Resistance,
    /// Last vehicle for which a missing/invalid native `Engine` struct was logged.
    engine_warned_for: usize,
    /// Last vehicle for which a missing/invalid native `Transmission` struct was logged.
    transmission_warned_for: usize,
    /// The PRND automatic (`prnd.rs`).
    prnd: prnd::PrndBox,
    /// The last [`Self::inject`]'s throttle decision, for recordings: the throttle would only
    /// brake, and what revved the engine instead in the torque tick.
    throttle_brakes: bool,
    rev_throttle: Option<f32>,
    /// The gear the manual gearbox wrote last tick (−1 neutral), for the shift kick.
    gear_written: Option<i32>,
    /// The engine's state last tick, to log its changes.
    engine_state: gearbox::EngineState,
    /// The engine start bind was held last tick (it acts on a press).
    start_held: bool,
    /// When the engine start bind was pressed with the engine running: held for
    /// `SWITCH_OFF_HOLD` from then, it switches the engine off.
    start_running_since: Option<Instant>,
    /// The game's Engine on/off bind (`vehicle.engine`) is held while the manual gearbox writes:
    /// it is the ignition too, like the engine start bind, and isn't sent to the game
    /// ([`Probe::vehicle_actions`]). On one button with the engine start bind (the G29's dial
    /// press, 2026-12-20) the two used to switch the engine off and crank it in one press.
    engine_bind_held: bool,
    /// The game's engine is off because the manual gearbox's is ([`Probe::follow_engine`]).
    game_engine_off: bool,
    /// Per pedal (throttle, brake, clutch): has its axis reported a real value yet?
    pedal_seen: [bool; 3],
    /// What the game last read from each XInput controller, as logged (`Probe::log_pads`).
    pads_logged: [input::xinput::Returned; 4],
    /// The menu keys held, as last logged.
    keys_logged: String,
    /// The pause signals last logged (time system, photo mode, menu, slowed, VR menu): logged
    /// when they change, not every report.
    pause_logged: (Option<bool>, Option<bool>, Option<bool>, bool, bool),
    /// Runtime compatibility bridge for CyberpunkVR Port (vr.rs).
    vr: vr::VrBridge,
    /// Outbound UDP telemetry stream (Forza Data Out).
    exporter: telemetry_export::Exporter,
    /// Per-drive `.drvp` recording (`debug.telemetry_dump`, or the record key).
    recorder: recording::Recording,
    /// The record key started a recording of this drive.
    manual_record: bool,
    /// Settle gate for capturing the game's input in `.drvp` dumps.
    input_gate: InputGate,
    /// Game actions seen since the recorder last took a frame, so a tap shorter than the frame
    /// interval still lands in one.
    actions_latch: u16,
    /// Derived local-space acceleration for outbound telemetry.
    accel: telemetry_export::AccelTracker,
    last_export_tick: Instant,
    /// When this game tick started, the time since the last one started, and how long the
    /// last one took, for recordings.
    tick_started: Option<Instant>,
    tick_gap: Option<Duration>,
    tick_cost: Option<Duration>,
    export_distance_m: f32,
    export_vehicle: usize,
    /// The last `player_updates` count seen by the export and when it changed: the pause menu
    /// and loading screens stop it, and `conditions.paused` doesn't cover them.
    export_player_updates: u32,
    export_player_update_at: Option<Instant>,
}

// SAFETY: the state callbacks run on the game's main thread, and `on_unload` only drops the
// state; the mutex serializes every access. The wheel itself lives on the device thread
// (device.rs), which alone touches it.
unsafe impl Send for Probe {}

static PROBE: Mutex<Option<Probe>> = Mutex::new(None);

/// Release everything: the VR bridge's and the steering taper's writes, the rev lights, the
/// wheel (with every effect), the pad's buttons and the input injection.
pub fn release() {
    let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = probe.as_mut() {
        p.vr.restore();
        p.exporter.reset();
        if let Some(done) = p.recorder.stop() {
            log_dump(Dryverpunk::env(), &done);
        }
        p.accel.reset();
    }
    game::steer_taper::restore();
    game::clutch_hook::release();
    game::clutch_hook::rev(None);
    // Dark rev lights, sent by the device thread if it ticks again before it stops.
    rev_lights::off();
    // Stop the device thread, which drops the wheel (stopping and unloading every effect), and
    // the bind devices' thread, and let go of the pad's buttons.
    device::stop();
    input::devices::stop();
    *probe = None;
    crate::natives::vr::VR_ACTIVE.store(false, Ordering::Relaxed);
    input::xinput::deactivate_buttons();
    game::input_hook::deactivate();
    game::gear_hook::deactivate();
    set_steer(f32::NAN);
    set_pedals([f32::NAN; 3]);
    set_status("released (game loop stopped)".into());
}

pub unsafe extern "C" fn on_running_update(_app: &GameApp) -> StateHandlerResult {
    let env = Dryverpunk::env();
    let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    probe.get_or_insert_with(Probe::new).update(env);
    StateHandlerResult::Running
}

pub unsafe extern "C" fn on_running_exit(_app: &GameApp) -> StateHandlerResult {
    release();
    info!(Dryverpunk::env(), "Running state exited; force released");
    StateHandlerResult::Finished
}

/// One tick's inputs, read at its start and shared by the phases.
struct Tick {
    settings: Settings,
    /// The game's own window is in front (the keys need it).
    window_focused: bool,
    /// Counted as focused because the VR headset session is running.
    vr_focused: bool,
    focused: bool,
    vr: vr::VrState,
    map: Mapping,
    /// Rim degrees lock to lock for the car's full lock, after the VR cabin lock.
    steer_range_deg: f32,
    /// The wheel's latest state, read by the device thread.
    input: Option<State>,
    /// The wheel's IDs, while it's open.
    wheel_id: Option<DeviceId>,
    /// The other devices binds read, with their states (`input/devices.rs`).
    devices: Vec<(DeviceId, State)>,
    /// What a listening bind row takes, if one listens.
    listening: Option<Accepts>,
    /// The input just bound on a row and not yet let go (`Probe::just_bound`).
    just_bound: Option<Bind>,
    mode: InputMode,
    /// Riding a motorcycle.
    bike: bool,
    /// The player car's forward speed, m/s (0 when not driving).
    speed: f32,
    /// The player car's object address (0 when not driving).
    vehicle: usize,
    /// Live engine RPM and RPM range read directly from `[vehicle + 0xBD0]`.
    engine: Option<game::engine::EngineState>,
    /// Live gear table and gear state read directly from `[vehicle + 0xBC8]`.
    transmission: Option<game::transmission::TransmissionState>,
    /// The blackboard gear and RPM from CET, when fresh (fallback when native transmission
    /// or engine state is unreadable).
    refs: Option<(f32, f32)>,
    manual: bool,
    /// The PRND automatic applies: `gearbox.prnd` on, the manual gearbox setting off.
    prnd: bool,
    /// The paddles shift gears or step the PRND selector (the manual gearbox or the PRND
    /// automatic is on and not set to the H-shifter only).
    paddle_shift: bool,
    /// `gearbox.shift_mode` for this vehicle: 0 shifter, 1 paddles, 2 both. Always paddles on
    /// a motorcycle (a sequential gearbox) and with the H-shifter as a handbrake.
    shift_mode: i32,
    /// A menu, photo mode, slowed time or a VR menu (`pause_signals`): the FFB gate closes.
    paused: bool,
    /// A menu, photo mode or a VR menu, not slowed time: the paddles are the pad's bumpers
    /// there, not gears.
    menu: bool,
    /// The pedals from the wheel or the pedal device, before the gearbox routes them; `None`
    /// without a wheel.
    pedals: Option<Pedals>,
}

/// The actions bound on the Controls group and the debug tools, in `Probe::actions_held`.
#[derive(Clone, Copy)]
enum Action {
    Kill,
    Record,
    Mark,
    FfbToggle,
    GearboxToggle,
    HudToggle,
    StrictClutchToggle,
}

/// How many [`Action`]s there are.
const ACTIONS: usize = 7;

/// A button bind's button number, for recordings (its device aside).
fn button_index(bind: Bind) -> Option<usize> {
    match bind {
        Bind::Button(_, Input::Button(b)) => Some(b),
        _ => None,
    }
}

/// The devices of `sources` besides the wheel.
fn device_ids(sources: impl IntoIterator<Item = Source>) -> Vec<DeviceId> {
    sources
        .into_iter()
        .filter_map(|s| match s {
            Source::Device(id) => Some(id),
            Source::Primary => None,
        })
        .collect()
}

/// A key is down, read only while the game's own window is in front, so keys typed in another
/// app never reach Dryverpunk.
fn key_down(window_focused: bool) -> impl Fn(u16) -> bool {
    move |k| window_focused && window::down(VIRTUAL_KEY(k))
}

impl Tick {
    /// The inputs, read whether or not the game is focused (axes, the lever, the H-shifter).
    fn inputs<'a>(&'a self, key: &'a dyn Fn(u16) -> bool) -> Inputs<'a> {
        Inputs {
            primary: self.input.as_ref(),
            devices: &self.devices,
            key,
        }
    }

    /// Whether an action's bind is held: only while focused, and never while a bind's row
    /// listens (its input is being bound, not used) or for the input just bound until it's
    /// let go.
    fn held(&self, bind: Bind) -> bool {
        if !self.focused || self.listening.is_some() || self.just_bound == Some(bind) {
            return false;
        }
        let key = key_down(self.window_focused);
        bind.held(&self.inputs(&key))
    }

    /// The settings' times for holds and double taps.
    fn timing(&self) -> input::gesture::Timing {
        let ms = |v: i32| Duration::from_millis(u64::try_from(v).unwrap_or(0));
        input::gesture::Timing {
            hold: ms(self.settings.hold_ms),
            double_tap: ms(self.settings.double_tap_ms),
        }
    }

    /// The H-shifter's gear; `None` while its device isn't read.
    fn gear(&self) -> Option<Gear> {
        let none = |_: u16| false;
        self.map.gear(&self.inputs(&none))
    }

    /// A bind's raw axis value on its device (not its direction), for recordings.
    fn raw_axis(&self, axis: Option<Axis>) -> Option<i32> {
        let a = axis?;
        let none = |_: u16| false;
        self.inputs(&none)
            .state(a.source)
            .and_then(|s| s.axes.get(a.index).copied())
    }

    /// Live engine RPM from `[vehicle + 0xBD0]`, falling back to the CET blackboard when the
    /// engine struct cannot be validated.
    fn rpm(&self) -> Option<f32> {
        self.engine
            .map(game::engine::EngineState::live_rpm)
            .or_else(|| self.refs.map(|(_, rpm)| rpm))
    }

    /// Engine `(idle, max)` RPM from `[vehicle + 0xBD0]`, falling back to defaults when
    /// unreadable.
    fn rpm_range(&self) -> (f32, f32) {
        self.engine.map_or(
            (
                game::engine::RPM_IDLE_DEFAULT,
                game::engine::RPM_MAX_DEFAULT,
            ),
            game::engine::EngineState::range,
        )
    }

    /// Engine RPM as a 0..1 share of its idle..max range (`None` when off or unknown).
    fn engine_fraction(&self) -> Option<f32> {
        let (idle, max) = self.rpm_range();
        self.rpm()
            .and_then(|rpm| game::engine::rpm_fraction(rpm, idle, max))
    }

    /// Engine RPM as a 0..1 share of idle..shift point (`gear_max`, else engine max).
    fn engine_shift_fraction(&self, gear_max: Option<f32>) -> Option<f32> {
        let (idle, max) = self.rpm_range();
        self.rpm()
            .and_then(|rpm| game::engine::shift_fraction(rpm, idle, max, gear_max))
    }

    /// Live gear from `[vehicle + 0xBC8]` (the target gear while the automatic shifts),
    /// falling back to the CET blackboard when the transmission struct cannot be validated.
    fn live_gear(&self) -> Option<i32> {
        self.transmission.map(|tr| tr.live_gear()).or_else(|| {
            self.refs
                .map(|(gear, _)| gear)
                .filter(|g| g.is_finite())
                .map(|g| g as i32)
        })
    }

    /// Forward gear to adopt when switching manual gearbox on while moving: prefers
    /// `Transmission` (`engagedGear`, then `targetGear`), falling back to the CET blackboard.
    fn adopt_gear(&self) -> Option<u8> {
        self.transmission
            .and_then(|tr| tr.adopt_gear())
            .or_else(|| {
                self.refs
                    .map(|(gear, _)| gear)
                    .filter(|g| (1.0..=32.0).contains(g))
                    .map(|g| g as u8)
            })
    }

    /// Number of forward gears from `[vehicle + 0xBC8]` (0 when unreadable).
    fn forward_gear_count(&self) -> i32 {
        self.transmission.map_or(0, |tr| tr.forward_count())
    }

    /// Forward gear `gear`'s `maxEngineRPM` (1st is `1`) from `[vehicle + 0xBC8]`.
    fn gear_max_rpm(&self, gear: i32) -> Option<f32> {
        self.transmission.and_then(|tr| tr.gear_max_rpm(gear))
    }
}

impl Probe {
    fn new() -> Self {
        Probe {
            window: None,
            last_open_attempt: None,
            last_error: None,
            ticks: 0,
            ticks_since_report: 0,
            last_report: Instant::now(),
            rate: 0.0,
            device: device::snapshot(),
            actions_held: [false; ACTIONS],
            ffb_on_was: None,
            vehicle_held: [false; mapping::VEHICLE_ACTIONS.len()],
            gestures: input::gesture::Gestures::default(),
            capture: input::gesture::Capture::default(),
            blinker: blinker::BlinkerCancel::default(),
            ffb: ffb::Ffb::new(),
            handbrake: false,
            lever: input::handbrake::Handbrake::default(),
            listener: input::bind::Listener::default(),
            middle_held: false,
            just_bound: None,
            devices: input::devices::Devices::default(),
            paddles: gearbox::Sequential::default(),
            high_gears: gearbox::HighGears::default(),
            high_last: gearbox::SettledGear::default(),
            h_lever: gearbox::Lever::default(),
            clutch_pedal: gearbox::ClutchPedal::default(),
            clutch_shift: gearbox::ClutchToShift::default(),
            over_rev_hold: gearbox::OverRevHold::default(),
            hill: gearbox::HillHold::default(),
            blocked: gearbox::Blocked::default(),
            park: gearbox::ParkBrake::default(),
            pulls_away: false,
            gear_table_logged: 0,
            down_waited: false,
            clutch_shift_for: 0,
            paddles_for: (0, false, false),
            lever_start: gearbox::LeverStart::default(),
            start_gear: dryverpunk_core::input::Gear::Neutral,
            memscan: game::memscan::Memscan::default(),
            gearbox: game::transmission::Gearbox::default(),
            mods_warned: Vec::new(),
            cruise: Default::default(),
            cruise_held: [false; 3],
            cruise_since: None,
            cruise_set: false,
            resistance: game::resistance::Resistance::default(),
            engine_warned_for: 0,
            transmission_warned_for: 0,
            prnd: prnd::PrndBox::default(),
            throttle_brakes: false,
            rev_throttle: None,
            gear_written: None,
            engine_state: gearbox::EngineState::Running,
            start_held: false,
            start_running_since: None,
            engine_bind_held: false,
            game_engine_off: false,
            pedal_seen: [false; 3],
            pads_logged: Default::default(),
            keys_logged: String::new(),
            pause_logged: (None, None, None, false, false),
            vr: vr::VrBridge::default(),
            exporter: telemetry_export::Exporter::new(),
            recorder: recording::Recording::default(),
            manual_record: false,
            input_gate: InputGate::default(),
            actions_latch: 0,
            accel: telemetry_export::AccelTracker::default(),
            last_export_tick: Instant::now(),
            tick_started: None,
            tick_gap: None,
            tick_cost: None,
            export_distance_m: 0.0,
            export_vehicle: 0,
            export_player_updates: 0,
            export_player_update_at: None,
        }
    }

    fn try_open(&mut self, env: &SdkEnv) {
        if self
            .last_open_attempt
            .is_some_and(|t| t.elapsed() < RETRY_OPEN_EVERY)
        {
            return;
        }
        self.last_open_attempt = Some(Instant::now());
        let Some(window) = window::game_window() else {
            warn!(env, "game window not found yet");
            return;
        };
        info!(
            env,
            "game window {:?} class \"{}\"",
            window.0,
            window::class_name(window)
        );
        self.window = Some(window);
        device::start(window);
    }

    /// The throttle and brake to inject, 0..1. A pedal counts as released until its axis has
    /// reported once, because every axis reads 0 (half pressed) before the device's first
    /// report.
    fn injected(&mut self, i: &Inputs, map: &Mapping) -> Pedals {
        let mut pedal = |slot: usize, axis: Option<Axis>| {
            let Some(axis) = axis else { return 0.0 };
            let Some(raw) = axis.raw(i) else {
                // Its device is missing: it reports afresh once found.
                self.pedal_seen[slot] = false;
                return 0.0;
            };
            self.pedal_seen[slot] |= raw != 0;
            if self.pedal_seen[slot] {
                axis.pressed(i).unwrap_or(0.0)
            } else {
                0.0
            }
        };
        let [throttle, brake, clutch] = map.pedals();
        let throttle = pedal(0, throttle);
        let brake = pedal(1, brake);
        let clutch = pedal(2, clutch);
        // Clutch as brake: the harder-pressed pedal brakes, and there's no clutch.
        let (brake, clutch) = if map.clutch_as_brake {
            (brake.max(clutch), 0.0)
        } else {
            (brake, clutch)
        };
        set_pedals([throttle, brake, clutch]);
        Pedals { throttle, brake }
    }

    /// One game tick, timed for recordings.
    fn update(&mut self, env: &SdkEnv) {
        let started = Instant::now();
        self.tick_gap = self.tick_started.replace(started).map(|t| started - t);
        self.tick_body(env);
        self.tick_cost = Some(started.elapsed());
    }

    fn tick_body(&mut self, env: &SdkEnv) {
        let settings = settings::get();
        self.ticks += 1;
        self.ticks_since_report += 1;
        if self.window.is_none() {
            self.try_open(env);
        }
        self.device = device::snapshot();
        self.last_error.clone_from(&self.device.error);

        let vr = self.vr.poll(env, settings.vr_enabled);
        crate::natives::vr::VR_ACTIVE.store(vr.stereo_active, Ordering::Relaxed);
        let window_focused = self
            .window
            .is_some_and(|w| unsafe { GetForegroundWindow() } == w);
        let vr_focused = settings.vr_enabled && settings.vr_allow_unfocused && vr.session_active;
        let focused = window_focused || vr_focused;
        #[cfg(debug_assertions)]
        crate::vr_mounts::editor::poll(
            window_focused,
            [
                settings.vr_hud_right,
                settings.vr_hud_up,
                settings.vr_hud_forward,
            ],
        );

        game::player_vehicle::track_player_vehicle();
        car::track_vehicle(game::player_vehicle::player_vehicle_ptr());
        let bike = game::player_vehicle::bike();
        let steer_range_deg = effective_steer_range_deg(&settings, vr.stereo_active, bike);
        let wheel_id = self.device.device.as_ref().map(|(d, _)| d.id());
        let map = self.mapping(&settings, steer_range_deg, wheel_id);
        let listening = natives::input::listening();
        // With Dryverpunk off no device is read, and none opened.
        let wanted = if settings.enabled {
            map.devices()
        } else {
            Vec::new()
        };
        self.devices.update(
            self.window,
            &wanted,
            settings.enabled && listening.is_some(),
            wheel_id,
        );
        let input = self.device.input.clone();
        let devices = self.devices.states().to_vec();
        let pedals = input.as_ref().map(|state| {
            let none = |_: u16| false;
            let i = Inputs {
                primary: Some(state),
                devices: &devices,
                key: &none,
            };
            self.injected(&i, &map)
        });

        let autodrive = hud::autodrive() == Some(true);
        let manual = settings.enabled
            && settings.gearbox_manual
            && game::gear_hook::installed()
            && !autodrive;
        let prnd =
            settings.enabled && settings.gearbox_prnd && !settings.gearbox_manual && !autodrive;
        // With the handbrake gate on an H-shifter gate the H-shifter chooses no gears, so only
        // the paddles shift.
        let gate_takes_shifter = map.gate.takes_shifter(map.shifter);
        let shift_mode = if bike || gate_takes_shifter {
            1
        } else {
            settings.shift_mode
        };
        status::set_shift_mode(shift_mode);
        let vehicle = game::player_vehicle::player_vehicle_ptr();
        let engine = game::engine::read(vehicle);
        if vehicle == 0 || engine.is_some() {
            self.engine_warned_for = 0;
        } else if self.engine_warned_for != vehicle {
            self.engine_warned_for = vehicle;
            warn!(
                env,
                "engine state at [vehicle+0xBD0] unreadable; falling back to CET blackboard RPM and default RPM range"
            );
        }
        let transmission = game::transmission::read_state(vehicle);
        if vehicle == 0 || transmission.is_some() {
            self.transmission_warned_for = 0;
        } else if self.transmission_warned_for != vehicle {
            self.transmission_warned_for = vehicle;
            warn!(
                env,
                "transmission state at [vehicle+0xBC8] unreadable; falling back to CET blackboard gear"
            );
        }
        let mut t = Tick {
            mode: InputMode::from_enabled(settings.enabled),
            paddle_shift: (manual || prnd) && shift_mode != 0,
            shift_mode,
            manual,
            prnd,
            settings,
            window_focused,
            vr_focused,
            focused,
            vr,
            map,
            steer_range_deg,
            input,
            wheel_id,
            devices,
            listening,
            just_bound: self.just_bound,
            bike,
            speed: game::player_vehicle::speed(),
            vehicle,
            engine,
            transmission,
            refs: car::fresh_refs(),
            pedals,
            paused: false,
            menu: false,
        };
        let (paused, menu) = self.pause_signals(env, &t.vr);
        (t.paused, t.menu) = (paused, menu);
        self.gestures.update(
            t.map.triggers(),
            t.map.modifier,
            |b| t.held(b),
            Instant::now(),
            t.timing(),
        );
        self.actions(env, &t);
        self.vehicle_actions(env, &t);
        self.listen(env, &t);
        self.car_physics(env, &mut t);
        self.cruise(env, &mut t);
        let (ffb_out, conditions, target) = self.ffb(&t, paused);

        set_steer(t.input.as_ref().map_or(f32::NAN, |s| t.map.steer(s)));
        if t.input.is_none() {
            set_pedals([f32::NAN; 3]);
        }
        self.prnd(&t);
        let pad = self.pad_buttons(&t);
        self.gearbox(&t);
        self.other_mods(env, &t);
        self.hud(&t, &conditions);
        self.rev_lights(&t, &conditions);
        self.export_telemetry(env, &t, &ffb_out, &conditions, &target, pad);
        self.memscan(&t);
        self.inject(&t);
        self.report(&t, &ffb_out, pad);
    }

    /// The actions, on each press: the kill switch (its fixed key, game window in front), the
    /// debug tools' record (a `.drvp` recording of this drive, with the memory scan) and mark,
    /// and while Dryverpunk is on, force feedback on/off (the kill switch too) and the manual
    /// gearbox on/off (the gearbox.manual setting). Each leaves a
    /// marker in the open recording.
    fn actions(&mut self, env: &SdkEnv, t: &Tick) {
        let (settings, map) = (&t.settings, &t.map);
        let held = [
            t.window_focused && window::down(KILL_KEY),
            settings.debug && self.gestures.held(map.record),
            settings.debug && self.gestures.held(map.mark),
            settings.enabled && self.gestures.held(map.ffb_toggle),
            settings.enabled && self.gestures.held(map.gearbox_toggle),
            settings.enabled && self.gestures.held(map.hud_toggle),
            settings.enabled
                && settings.gearbox_manual
                && self.gestures.held(map.strict_clutch_toggle),
        ];
        let pressed: [bool; ACTIONS] = std::array::from_fn(|i| held[i] && !self.actions_held[i]);
        self.actions_held = held;
        let on = |a: Action| pressed[a as usize];
        for (action, label) in [
            (Action::Record, "record_key"),
            (Action::Kill, "ffb_kill_key"),
            (Action::FfbToggle, "ffb_button"),
            (Action::GearboxToggle, "gearbox_key"),
            (Action::HudToggle, "hud_key"),
            (Action::StrictClutchToggle, "strict_clutch_key"),
            (Action::Mark, "mark_key"),
        ] {
            if on(action) {
                natives::recording::marker(label);
            }
        }
        if on(Action::Record) {
            natives::recording::request_record_toggle();
        }
        if on(Action::Kill) || on(Action::FfbToggle) {
            let killed = device::toggle_kill();
            let by = if on(Action::Kill) {
                "Pause".to_owned()
            } else {
                map.ffb_toggle.text(&WORDS)
            };
            let text = if killed {
                "Force feedback off (Pause turns it back on)"
            } else {
                "Force feedback on"
            };
            info!(
                env,
                "force feedback {} (kill switch: {by})",
                if killed { "off" } else { "on" }
            );
            if let Err(e) = natives::car::notify(text, 4.0) {
                warn!(env, "kill switch: message not shown ({e})");
            }
        }
        // Switching `ffb.enabled` on in the menu clears the kill switch: with its bind unset the
        // menu showed force feedback on while it stayed dead (G29, 2026-12-20).
        if settings.ffb_on && self.ffb_on_was == Some(false) && device::clear_kill() {
            info!(
                env,
                "force feedback on (kill switch cleared by ffb.enabled)"
            );
        }
        self.ffb_on_was = Some(settings.ffb_on);
        if on(Action::GearboxToggle) {
            let manual = !settings.gearbox_manual;
            settings::apply(&format!("gearbox.manual={}", u8::from(manual)));
            info!(
                env,
                "manual gearbox {} ({})",
                if manual { "on" } else { "off" },
                map.gearbox_toggle.text(&WORDS)
            );
        }
        if on(Action::HudToggle) {
            settings::apply(&format!("hud.wheel={}", u8::from(!settings.hud_wheel)));
        }
        if on(Action::StrictClutchToggle) {
            let strict = !settings.strict_clutch;
            settings::apply(&format!("gearbox.strict_clutch={}", u8::from(strict)));
            info!(
                env,
                "strict clutch {} ({})",
                if strict { "on" } else { "off" },
                map.strict_clutch_toggle.text(&WORDS)
            );
        }
    }

    /// Cruise control (`dryverpunk_core::cruise`): the throttle it gives
    /// replaces the pedal's in `t.pedals` and the shared pedal values, so the gearbox, clutch and
    /// injection all see it. A HUD line for each change, and the reason when cruise cancels.
    fn cruise(&mut self, env: &SdkEnv, t: &mut Tick) {
        use dryverpunk_core::cruise::{Buttons, Car, Event, KMH, Mode, Settings};
        let (settings, map) = (&t.settings, &t.map);
        let driving = settings.enabled && !t.menu && !t.paused && game::player_vehicle::driving();
        let held: [bool; 3] =
            [map.cruise, map.cruise_up, map.cruise_down].map(|b| driving && self.gestures.held(b));
        let down: [bool; 3] = std::array::from_fn(|i| held[i] && !self.cruise_held[i]);
        self.cruise_held = held;
        // One button (owner of the G29, 2026-12-20): held, it sets the speed and switches cruise
        // on; tapped, it resumes the last speed, or switches cruise off when it is on.
        let now = Instant::now();
        let (mut set, mut tap) = (false, false);
        if held[0] {
            let since = *self.cruise_since.get_or_insert(now);
            if !self.cruise_set && now.saturating_duration_since(since) >= CRUISE_HOLD {
                self.cruise_set = true;
                set = true;
            }
        } else if self.cruise_since.take().is_some() {
            tap = !self.cruise_set;
            self.cruise_set = false;
        }
        let on = self.cruise.mode() == Some(Mode::Cruise);
        let buttons = Buttons {
            set,
            cruise: tap && on,
            resume: tap && !on,
            up: down[1],
            down: down[2],
            up_held: held[1],
            down_held: held[2],
        };
        let Some(mut pedals) = t.pedals else {
            return;
        };
        let manual = t.manual;
        let clutch_in = manual && pedal(2) >= settings.clutch_bite;
        let engaged = self.gearbox.decision.map_or(-1, |d| d.engaged);
        let (idle, _) = t.rpm_range();
        let lugging = manual
            && engaged >= 1
            && !clutch_in
            && t.rpm().is_some_and(|rpm| rpm > 0.0 && rpm < idle + 200.0);
        let car = Car {
            driving,
            speed: t.speed,
            throttle: pedals.throttle,
            brake: pedals.brake,
            clutch_in,
            handbrake: self.handbrake,
            neutral: manual && self.gearbox.shifter == Some(-1),
            stalled: self.gearbox.stalled,
            lugging,
        };
        let s = Settings {
            min_kmh: settings.cruise_min_kmh,
            step_kmh: settings.cruise_step_kmh,
        };
        let dt = self.tick_gap.unwrap_or(Duration::from_millis(16));
        let (throttle, event) = self.cruise.update(&buttons, &car, &s, dt);
        if self.cruise.mode().is_some() || event.is_some() {
            pedals.throttle = throttle;
            t.pedals = Some(pedals);
            set_pedals([throttle, pedal(1), pedal(2)]);
        }
        let Some(event) = event else {
            return;
        };
        let kmh = |v: f32| (v * KMH).round();
        let name = |m: Mode| match m {
            Mode::Cruise => "Cruise",
        };
        let text = match event {
            Event::On(m, v) | Event::Set(m, v) => format!("{} {} km/h", name(m), kmh(v)),
            Event::Off(m) => format!("{} off", name(m)),
            Event::Cancelled(c) => format!("Cruise off: {}", c.reason()),
            Event::Refused(why) => format!("Cruise: {why}"),
        };
        info!(env, "cruise: {text}");
        if let Err(e) = natives::car::notify(&text, 3.0) {
            warn!(env, "cruise: message not shown ({e})");
        }
    }

    /// Other driving mods on the player's car, from the record names the CET mod pushes once per
    /// car (`dryverpunk_core::other_mods`): a log line for each, and once a session per mod a HUD
    /// message saying what overlaps (setting `physics.other_mods_warning`).
    fn other_mods(&mut self, env: &SdkEnv, t: &Tick) {
        let Some(records) = natives::car::take_car_records() else {
            return;
        };
        let car = records
            .lines()
            .find(|l| l.starts_with("Vehicle."))
            .unwrap_or("this car");
        for found in dryverpunk_core::other_mods::detect(records.lines()) {
            info!(
                env,
                "other mod: {} on {car}: {}{}",
                found.name,
                found.overlap,
                if t.settings.uphill_assist {
                    ""
                } else {
                    " (switched off by Dryverpunk)"
                }
            );
            if !t.settings.other_mods_warning || self.mods_warned.contains(&found.name) {
                continue;
            }
            let uphill = if t.settings.uphill_assist {
                ""
            } else {
                " Dryverpunk turns the uphill assist off."
            };
            let text = format!(
                "Dryverpunk: {} changes this car: {}.{uphill} See Mod Settings > Dryverpunk.",
                found.name, found.overlap
            );
            match natives::car::notify(&text, 12.0) {
                Ok(true) => self.mods_warned.push(found.name),
                Ok(false) => {}
                Err(e) => warn!(env, "other mod: warning not shown ({e})"),
            }
        }
    }

    /// The Vehicle binds: each press and release goes to the car the player drives (horn,
    /// lights, engine, radio; `redscript/dryverpunk/vehicle_actions.reds`), while driving, out
    /// of menus and with Dryverpunk on. A bind held when that ends is released, so the horn
    /// stops. A left or right blinker cancels itself once the wheel has turned its way and come
    /// back (`vehicle.blinker_cancel`).
    fn vehicle_actions(&mut self, env: &SdkEnv, t: &Tick) {
        let settings = &t.settings;
        let active = settings.enabled && !t.menu && game::player_vehicle::driving();
        for (i, trigger) in t.map.vehicle.iter().enumerate() {
            let held = active && self.gestures.held(*trigger);
            if held != self.vehicle_held[i] {
                self.vehicle_held[i] = held;
                let action = mapping::VEHICLE_ACTIONS[i];
                // With the manual gearbox the engine is its own: the game's Engine bind starts
                // a stalled or switched-off engine and switches a running one off through the
                // gearbox, which the game's engine then follows (`follow_engine`), instead of
                // going on or off behind its back (the G29's was bound to it, 2026-12-18).
                if action == "engine"
                    && (self.engine_bind_held || (held && self.gear_written.is_some()))
                {
                    self.engine_bind_held = held;
                    continue;
                }
                let done = natives::input::vehicle_action(env, action, held);
                if let Some(b) = done.as_deref().and_then(blinker::BlinkerCancel::reported) {
                    self.blinker.set(b);
                }
                if held {
                    natives::recording::marker(&format!("vehicle_{action}"));
                }
            }
        }
        if !active || !settings.blinker_cancel {
            // The script stops the blinker on leaving the car; with cancelling off, a blinker
            // on now stays on.
            self.blinker.set(0);
            return;
        }
        let Some(state) = t.input.as_ref() else {
            return;
        };
        let wheel_deg = t.map.steer(state) * t.map.rotation_deg / 2.0;
        if self.blinker.update(
            wheel_deg,
            settings.blinker_cancel_deg,
            settings.blinker_center_deg,
        ) {
            let done = natives::input::vehicle_action(env, "blinker_cancel", true);
            self.blinker.set(
                done.as_deref()
                    .and_then(blinker::BlinkerCancel::reported)
                    .unwrap_or(0),
            );
        }
    }

    /// A bind's row listening on the Mod Settings page: the input pressed or moved goes into the
    /// row, and a middle click on a row puts back its default. Driving out of menus the page is
    /// gone, so a row left listening or under the pointer is forgotten.
    fn listen(&mut self, env: &SdkEnv, t: &Tick) {
        if !t.menu && game::player_vehicle::driving() {
            natives::input::end_bind_row();
        }
        let key = key_down(t.window_focused);
        if self.just_bound.is_some_and(|b| !b.held(&t.inputs(&key))) {
            self.just_bound = None;
        }
        let inputs = t.inputs(&key);
        let pressed = self
            .listener
            .update(&inputs, t.listening, t.wheel_id)
            // The handbrake gate takes only one of the H-shifter's gates.
            .filter(|b| {
                !t.listening
                    .is_some_and(|a| a.has(input::bind::accepts::GATE))
                    || b.resolve(None, t.wheel_id).takes_shifter(t.map.shifter)
            });
        // A row that binds gestures waits for the gesture to end; the others take the input as
        // it goes down.
        let captured = match t.listening {
            Some(a) if a.has(input::bind::accepts::GESTURE) => self.capture.update(
                pressed,
                |b| b.resolve(None, t.wheel_id),
                |b| b.held(&inputs),
                t.map.modifier,
                Instant::now(),
                t.timing(),
            ),
            _ => {
                self.capture.reset();
                pressed.map(Trigger::press)
            }
        };
        natives::input::end_timed_out_listen(env);
        let middle = t.window_focused && window::down(MIDDLE_BUTTON);
        if t.listening.is_some() && t.window_focused && window::down(DELETE_KEY) {
            // Delete while a row listens clears it: the default can be the profile's button.
            self.capture.reset();
            natives::input::set_bind(env, input::bind::UNSET);
        } else if middle && !self.middle_held && natives::input::bind_hovered() {
            natives::input::reset_hovered_bind(env);
        } else if let Some(trigger) = captured {
            let name = match trigger.input.source() {
                Some(Source::Device(id)) if Some(id) == t.wheel_id => {
                    self.device.device.as_ref().map(|(d, _)| d.name.clone())
                }
                Some(Source::Device(id)) => self.devices.name(id),
                _ => None,
            };
            natives::input::set_bind(env, &trigger.text_named(name.as_deref(), &WORDS));
            self.just_bound = Some(trigger.input.resolve(None, t.wheel_id));
        }
        self.middle_held = middle;
    }

    /// The wheel's mapping: its profile with the settings' overrides, and the steering range
    /// in effect (with the VR cabin-wheel lock match when VR stereo is active on a car).
    fn mapping(
        &self,
        settings: &Settings,
        steer_range_deg: f32,
        wheel: Option<DeviceId>,
    ) -> Mapping {
        let mut map = Mapping::resolve(
            self.device
                .device
                .as_ref()
                .map_or(&profile::GENERIC, |(_, p)| p),
            settings,
            wheel,
        );
        map.known_lever(crate::env_scan::devices().iter().map(|d| (d.vid, d.pid)));
        map.steer_range = (steer_range_deg / map.rotation_deg).clamp(0.05, 1.0);
        let text = match &self.device.device {
            Some((i, _)) => format!("{} ({:04X}:{:04X}), {}", i.name, i.vid, i.pid, map.text()),
            None => "no wheel".into(),
        };
        status::set_wheel(text, map.rotation_deg);
        map
    }

    /// Whether the game is paused for the FFB gate: photo mode, a hub menu, slowed time or a VR
    /// menu; and whether a menu, photo mode or VR menu is open (slowed time aside). Logs the
    /// pause signals when they change. The time system's state is logged but doesn't close
    /// the gate (it reads true while driving).
    fn pause_signals(&mut self, env: &SdkEnv, vr: &vr::VrState) -> (bool, bool) {
        let (paused, photo_mode, menu) = (
            game::systems::paused(),
            game::systems::photo_mode(),
            car::in_menu(),
        );
        let dilation = game::systems::time_dilation();
        let slowed = dilation.is_some_and(|d| d < SLOWED_TIME);
        let pause = (paused, photo_mode, menu, slowed, vr.menu_open);
        if pause != self.pause_logged {
            self.pause_logged = pause;
            info!(
                env,
                "pause signals: time system {paused:?}, photo mode {photo_mode:?}, menu {menu:?}, time dilation {dilation:?}, vr menu {}",
                vr.menu_open
            );
        }
        // Not the time system's paused state: it reads true while driving. The pause menu
        // still closes the gate through the watchdog (the car's input update stops).
        let menu = photo_mode == Some(true) || menu == Some(true) || vr.menu_open;
        (menu || slowed, menu)
    }

    /// The car's physics from memory (`game/wheel_phys.rs`): the recorded values and the chassis
    /// state the FFB uses this tick, and the linear branch's `c0(speed)` taper cancellation.
    /// First, whether VR Port's road curve is held off.
    fn car_physics(&mut self, env: &SdkEnv, t: &mut Tick) {
        let s = &t.settings;
        // Suppress CyberpunkVR Port's live steering-curve physics override while our physical
        // wheel is active so its maxWheelTurnDeg / ALT writes cannot fight Dryverpunk.
        let want_suppress_vr_curve = s.enabled
            && s.vr_enabled
            && s.vr_suppress_hand_steering
            && t.vr.stereo_active
            && self.device.device.is_some()
            && t.mode != InputMode::Off;
        t.vr.road_curve_suppressed = self.vr.set_suppress_road_curve(env, want_suppress_vr_curve);
        game::wheel_phys::update(t.vehicle, t.bike);
        // While Dryverpunk is on (`general.enabled`), in any input mode, and `steer.linear_lock`
        // is on: startup_tweaks.lua puts every car on the linear turn branch, whose speed
        // taper (`c0(speed)`) only this patch removes. Not while autodrive steers (its inputs
        // are tuned for the tapered lock), and not while VR Port's own road curve is live (it
        // writes maxWheelTurnDeg too).
        // With `steer.linear_lock` off and the wheel active in VR, VR Port's curve is still
        // suppressed above, so the game's own tapered steering applies. Not supported: the
        // setting's description says off is not compatible with the VR mod.
        let vr_curve_live = t.vr.stereo_active && !t.vr.road_curve_suppressed;
        game::steer_taper::update(
            t.vehicle,
            s.enabled
                && s.steer_linear_lock
                && !t.bike
                && t.vehicle != 0
                && hud::autodrive() != Some(true)
                && !vr_curve_live,
        );
    }

    /// The frame's FFB: the conditions, the effects (the device thread gates and shapes them
    /// and sends them to the wheel at its own rate, device.rs), and the output with the device
    /// thread's latest result.
    fn ffb(&mut self, t: &Tick, paused: bool) -> (ffb::Output, ffb::Conditions, ffb::Target) {
        let (settings, map) = (&t.settings, &t.map);
        let chassis = game::wheel_phys::chassis();
        let conditions = ffb::Conditions {
            // Some categories are off on a motorcycle (ffb::Category::BIKE_OFF).
            enabled: ffb::Category::for_vehicle(settings.ffb_enabled(), t.bike),
            gain: settings.ffb_gain,
            min_force: map.min_force,
            parking_weight: settings.ffb_parking_weight,
            soft_lock: settings.ffb_soft_lock,
            soft_lock_ramp_deg: map.soft_lock_ramp_deg,
            rotation_deg: map.rotation_deg,
            driving: game::player_vehicle::driving(),
            paused,
            player_updates: game::input_hook::player_updates(),
            speed: t.speed,
            // The wall sits where direct mode reaches the car's full lock.
            lock: (t.mode == InputMode::Direct).then_some(map.steer_range),
            motion: game::player_vehicle::motion(),
            throttle: t.pedals.map_or(0.0, |p| p.throttle),
            brake: t.pedals.map_or(0.0, |p| p.brake),
            // The engine's front wheel angles; else, in direct mode, the commanded angle:
            // steer_command(wheel) as TurnX, applied as that fraction of the car's full lock.
            road_wheel: match (
                chassis,
                t.mode,
                &t.input,
                game::wheel_phys::max_wheel_turn(),
            ) {
                (Some(ch), ..) => Some(ch.road_wheel()),
                (None, InputMode::Direct, Some(state), Some(max)) => Some(
                    steer_command(
                        map.steer(state),
                        map.steer_range,
                        settings,
                        t.vr.stereo_active,
                        t.bike,
                    ) * max.to_radians(),
                ),
                _ => None,
            },
            chassis,
            flat_tires: game::wheel_phys::flat_tires().unwrap_or_else(hud::flat_tires),
            // Autodrive turns the front tires: the rim follows them (`ffb::Target::follow`).
            follow: match (
                hud::autodrive() == Some(true) && t.mode == InputMode::Direct,
                chassis,
                game::wheel_phys::max_wheel_turn(),
            ) {
                (true, Some(ch), Some(max)) => Some(steering::follow_position(
                    ch.road_wheel(),
                    max,
                    map.steer_range,
                    mapping::vr_cabin_lock_active(settings, t.vr.stereo_active, t.bike),
                )),
                _ => None,
            },
            surfaces: [0, 1].map(game::wheel_phys::surface_name),
            // Last tick's gearbox state (it updates after the FFB).
            stalled: self.gearbox.stalled,
            in_water: car::in_water(),
            // With strict clutch a shift without it stalls: the stall shudder, not the grind.
            stall_shudder: self.gearbox.shudder
                || !settings.strict_clutch && self.clutch_shift.grinding(Instant::now())
                || self.over_rev_hold.grinding(Instant::now()),
            crank: self.gearbox.crank,
            // The gear: the one the manual gearbox wrote last tick, else `[vehicle+0xBC8]`
            // (falling back to the CET blackboard if unreadable). The RPM from `[vehicle+0xBD0]`
            // (falling back to the blackboard if unreadable).
            gear: self.gear_written.or_else(|| t.live_gear()),
            rpm_fraction: t.engine_fraction(),
            engine_buzz: settings.ffb_engine_buzz,
            shift_kick: settings.ffb_shift_kick,
            centering: settings.ffb_centering,
            centering_damper: settings.ffb_centering_damper,
            // Steering weight by the car's mass (from memory); not on motorcycles.
            mass_weight: chassis.filter(|ch| !ch.two_wheels).map_or(1.0, |ch| {
                ffb::mass_weight(ch.mass, settings.ffb_mass_weight)
            }),
            tire_window: (settings.ffb_tire_peak_deg, settings.ffb_tire_fade_deg),
        };
        for name in ffb::unknown_surfaces(&conditions.surfaces, conditions.chassis.as_ref()) {
            triage::report("surface", name, || {
                format!(
                    "unknown surface material: road texture uses {}; give it a value in ffb::surfaces::SURFACES",
                    ffb::TEXTURE_UNKNOWN
                )
            });
        }
        let (mut out, target) = self.ffb.effects(0.0, &conditions);
        device::publish(device::Frame {
            target,
            cue_levels: out.cue_levels,
            cue_raw: out.cue_raw,
            force_sign: map.force_sign,
            steer_axis: map.steer.index,
            steer_sign: if map.steer.positive { 1.0 } else { -1.0 },
            rate: settings.ffb_device_rate,
            vr_focused: t.vr_focused,
            ffb_on: settings.ffb_on,
        });
        if let Some(shaped) = &self.device.shaped {
            // The device thread's latest result was shaped from the last frame's target. Its
            // vibration is this frame's target at the same fade, as the device thread will play
            // it within a tick, so the played cue lines up with this frame's cue levels.
            let mut shaped = *shaped;
            shaped.play(&target);
            out.apply(&shaped);
        }
        telemetry::set_ffb_values(&out);
        (out, conditions, target)
    }

    /// The Game actions binds, and the handbrake (its bind, the external lever and the
    /// H-shifter's handbrake gate), as pad buttons (`input/pad_buttons.rs`), while focused and
    /// while no bind's row listens (so B pressed to bind it doesn't also go back). The
    /// H-shifter's gate counts only while driving and out of menus, where A isn't the
    /// handbrake. The paddles shift gears with the manual gearbox (unless it's set to the
    /// H-shifter only), and are the bumpers otherwise and in menus. With the pad buttons off,
    /// only the handbrake still goes through. Returns the pad buttons.
    fn pad_buttons(&mut self, t: &Tick) -> u16 {
        let (settings, map) = (&t.settings, &t.map);
        let none = |_: u16| false;
        let lever = self.lever.update(
            map.lever,
            &t.inputs(&none),
            map.lever_on_at.unwrap_or(settings.lever_on_at),
        );
        let gate = t.held(map.gate) && !t.menu && game::player_vehicle::driving();
        let actions = if settings.pad_buttons {
            // With the manual gearbox the engine start input is the ignition while driving: it
            // isn't also its pad button there (the G29's dial press is A, the handbrake).
            let ignition = (t.manual && !t.menu && game::player_vehicle::driving())
                .then_some(map.engine_start.input)
                .filter(|&input| input != Bind::Unset);
            map.pad_inputs()
                .filter(|&(trigger, _)| Some(trigger.input) != ignition)
                .filter(|&(trigger, _)| self.gestures.held(trigger))
                .fold(0, |bits, (_, bit)| bits | bit)
        } else {
            0
        };
        // The parking brake latches from the handbrake's button (its bind, or the pad's A while
        // driving): not from a lever or the H-shifter's gate, which stay where they're put.
        let in_car = !t.menu && game::player_vehicle::driving();
        let button = self.gestures.held(map.handbrake) || actions & pad::HANDBRAKE != 0;
        if !settings.park_brake || !settings.enabled || !game::player_vehicle::driving() {
            self.park.release();
        } else if in_car && t.focused {
            let was = self.park.on();
            let on = self
                .park
                .update(button, t.speed, self.pulls_away, Instant::now());
            if on != was {
                info!(
                    Dryverpunk::env(),
                    "parking brake {}",
                    match (on, self.pulls_away) {
                        (true, _) => "on",
                        (false, true) => "off (pulling away)",
                        (false, false) => "off",
                    }
                );
            }
        }
        let pad = if t.focused && settings.enabled {
            input::pad_buttons::bits(&input::pad_buttons::PadMap {
                actions,
                handbrake: self.gestures.held(map.handbrake)
                    || lever
                    || gate
                    || (self.park.on() && !t.menu)
                    || (self.prnd.hold() && !t.menu),
                bumpers: (settings.pad_buttons && (!t.paddle_shift || t.menu)).then(|| {
                    (
                        self.gestures.held(map.upshift),
                        self.gestures.held(map.downshift),
                    )
                }),
            })
        } else {
            0
        };
        // With no wheel read, controller 0 still carries the pad binds on keys and other
        // devices; with none of those either it's left to the real pad, or none.
        if settings.enabled && (t.input.is_some() || map.pad_off_wheel()) {
            input::xinput::publish_buttons(pad);
        } else {
            input::xinput::deactivate_buttons();
        }
        self.handbrake = game::player_vehicle::driving() && pad & pad::HANDBRAKE != 0;
        self.log_pads(t, pad);
        pad
    }

    /// With the debug tools on, log each change of what the game reads from the XInput
    /// controllers (menus included), next to the buttons Dryverpunk adds, and of the keys that
    /// move a menu while one is open: for a menu that moves by itself.
    fn log_pads(&mut self, t: &Tick, ours: u16) {
        if !t.settings.debug {
            return;
        }
        let keys = if t.menu && t.focused {
            window::held_menu_keys()
        } else {
            String::new()
        };
        if keys != self.keys_logged {
            info!(
                Dryverpunk::env(),
                "keys held in the menu: {}",
                if keys.is_empty() { "-" } else { &keys }
            );
            self.keys_logged = keys;
        }
        for (index, last) in self.pads_logged.iter_mut().enumerate() {
            let now = input::xinput::returned(index);
            if now != *last {
                *last = now;
                info!(
                    Dryverpunk::env(),
                    "controller {index} as the game reads it: {now}; ours {}; menu {}, focused {}",
                    if index == 0 {
                        pad::text(ours)
                    } else {
                        "-".into()
                    },
                    t.menu,
                    t.focused
                );
            }
        }
    }

    /// The PRND automatic: the paddles' and the H-shifter's position, and the pedals routed
    /// by it (`prnd.rs`). Before the pad buttons, which hold the game's handbrake in P.
    fn prnd(&mut self, t: &Tick) {
        let map = &t.map;
        let paddles = t.prnd && t.shift_mode != 0;
        let none = |_: u16| false;
        self.prnd.update(
            &prnd::PrndInput {
                on: t.prnd,
                vehicle: t.vehicle,
                speed: t.speed,
                up: paddles && (self.gestures.held(map.upshift) || self.gestures.held(map.seq_up)),
                down: paddles
                    && (self.gestures.held(map.downshift) || self.gestures.held(map.seq_down)),
                lever: (t.shift_mode != 1)
                    .then(|| map.gear(&t.inputs(&none)))
                    .flatten(),
                menu: t.menu,
                pedals: t.pedals.map(|p| (p.throttle, p.brake)),
                creep: t.settings.prnd_creep,
            },
            Instant::now(),
        );
    }

    /// Manual gearbox: the H-shifter's or the paddles' gear into the transmission, while
    /// focused.
    fn gearbox(&mut self, t: &Tick) {
        let (settings, map) = (&t.settings, &t.map);
        if self.paddles_for != (t.vehicle, t.manual, t.paddle_shift) {
            self.paddles_for = (t.vehicle, t.manual, t.paddle_shift);
            // Each car, and the manual gearbox switched on or off, starts with the engine on.
            self.gearbox.reset_engine();
            self.paddles.restart();
            self.high_gears = gearbox::HighGears::default();
            self.high_last = gearbox::SettledGear::default();
            self.lever_start.reset();
            self.start_gear = dryverpunk_core::input::Gear::Neutral;
            // Switched on while driving: go on from the game's gear, not from neutral.
            if t.manual
                && t.speed > ADOPT_GEAR_SPEED
                && let Some(gear) = t.adopt_gear()
            {
                self.start_gear = dryverpunk_core::input::Gear::Forward(gear);
                self.paddles.adopt(self.start_gear);
            }
        }
        let gear_count = t.forward_gear_count();
        let forward = if gear_count > 0 { gear_count } else { 6 };
        let now = Instant::now();
        let high_last = self.high_last.update(self.gearbox.last_forward, now);
        if t.vehicle != 0 && t.vehicle != self.clutch_shift_for {
            self.clutch_shift_for = t.vehicle;
            self.clutch_shift.reset();
        }
        let clutch_in = self.clutch_pedal.update(pedal(2), settings.clutch_bite);
        // For the parking brake, next tick: the driver pulls away. From the pedals, since the
        // handbrake opens the automatic clutch. The gear is last tick's: the manual gearbox's,
        // the PRND selector's D or R, else the game's automatic is always in gear.
        let in_gear = if t.manual {
            self.gearbox.selected_gear.is_some_and(|g| g != -1)
        } else {
            self.prnd
                .pos
                .is_none_or(|p| matches!(p, gearbox::Prnd::D | gearbox::Prnd::R))
        };
        self.pulls_away = gearbox::pulls_away(
            pedal(0),
            clutch_in,
            in_gear,
            self.gearbox.engine_state() == gearbox::EngineState::Running,
        );
        // The paddles and a sequential shifter shift alike.
        let up = self.gestures.held(map.upshift) || self.gestures.held(map.seq_up);
        let down = self.gestures.held(map.downshift) || self.gestures.held(map.seq_down);
        let none = |_: u16| false;
        let lever = map
            .gear(&t.inputs(&none))
            .map(|gear| self.h_lever.update(gear, now));
        // Strict clutch makes the H-shifter need the clutch, so without a clutch pedal every gear
        // stalls: the Dryverpunk window says why ([`strict_without_clutch`]).
        STRICT_WITHOUT_CLUTCH.store(
            t.manual
                && settings.strict_clutch
                && t.shift_mode != 1
                && lever.is_some()
                && map.clutch.is_none(),
            Ordering::Relaxed,
        );
        let (min_speeds, max_speeds, min_rpms, max_rpms) = match &t.transmission {
            Some(tr) => (
                tr.min_speeds(),
                tr.max_speeds(),
                tr.min_rpms(),
                tr.max_rpms(),
            ),
            None => (&[][..], &[][..], &[][..], &[][..]),
        };
        let bands = gearbox::GearBands {
            min_speeds,
            max_speeds,
            min_rpms,
            max_rpms,
        };
        let no_clutch = lever.is_some_and(|lever| {
            let revs_fit = gearbox::revs_fit(
                lever,
                t.rpm().unwrap_or(f32::NAN),
                t.speed,
                &bands,
                t.rpm_range(),
            );
            self.clutch_shift.update(
                lever,
                clutch_in,
                revs_fit,
                (settings.clutch_to_shift || settings.strict_clutch) && t.shift_mode != 1,
                t.paddle_shift && (up || down),
                t.manual,
                now,
            )
        });
        let limiter_speeds: Vec<f32> = (1..=forward)
            .map(|g| gearbox::limiter_speed(g, &bands, t.rpm_range()).unwrap_or(f32::NAN))
            .collect();
        let over_rev = gearbox::OverRev {
            max_speeds,
            limiter_speeds: &limiter_speeds,
            forward,
            guard: settings.over_rev_guard,
        };
        // Once per gear table: what the gearbox works from, for reports.
        let table = [min_speeds, max_speeds, min_rpms, max_rpms];
        let stamp = table
            .iter()
            .flat_map(|values| values.iter())
            .fold(table[1].len() as u64, |stamp, value| {
                stamp.rotate_left(5) ^ u64::from(value.to_bits())
            });
        if stamp != self.gear_table_logged && !max_speeds.is_empty() {
            self.gear_table_logged = stamp;
            let (idle, max) = t.rpm_range();
            info!(
                Dryverpunk::env(),
                "gear table: min speed {:?} m/s, max speed {:?} m/s, min rpm {:?}, max rpm {:?}; engine {idle:.0} to {max:.0} rpm; at its maximum at {limiter_speeds:.1?} m/s",
                table[0],
                table[1],
                table[2],
                table[3]
            );
        }
        let stall_speeds = gearbox::stall_speeds(
            forward,
            &bands,
            t.rpm_range(),
            settings.stall_share,
            settings.strict_clutch,
            pedal(0),
        );
        let paddle_stall_speeds = if settings.strict_clutch {
            gearbox::stall_speeds(
                forward,
                &bands,
                t.rpm_range(),
                settings.stall_share,
                false,
                pedal(0),
            )
        } else {
            stall_speeds.clone()
        };
        let speeds = gearbox::GearSpeeds {
            min: min_speeds,
            max: max_speeds,
            stall_share: if settings.strict_clutch {
                1.0
            } else {
                settings.stall_share
            },
        };
        // The throttle started a stalled engine last tick (without strict clutch): the gear for
        // the speed, the paddles go on from it and the H-shifter is ignored until it moves.
        if self.gearbox.auto_started {
            let gear = gearbox::gear_for_speed(t.speed, forward, &speeds);
            self.paddles.adopt(gear);
            self.start_gear = gear;
            self.lever_start.reset();
        }
        // The gear was picked with the H-shifter (for `OverRevHold`): compared by where it came
        // from, since a lever position can stand for another gear (`gearbox::HighGears`).
        let mut from_lever = false;
        let shifter = lever.map(|lever| {
            // Ignored until it moves in a new car or after switching on.
            let moved = self.lever_start.update(lever);
            // Past six forward gears, a lever position can stand for the gear six higher
            // (gearbox::HighGears).
            let mut h_gear = || {
                moved.map(|lever| {
                    self.high_gears
                        .update(lever, forward, high_last, t.speed, &speeds)
                })
            };
            if !t.paddle_shift {
                let gear = h_gear();
                from_lever = gear.is_some();
                return gear.unwrap_or(self.start_gear);
            }
            if t.menu {
                from_lever = self.paddles.from_lever();
                return self.paddles.hold(up, down);
            }
            // A downshift that would over-rev waits until the car is slow enough for it. Only a
            // new press: one that already shifted isn't another downshift, however long it is
            // held while the car slows.
            let waits = down
                && !self.paddles.down_held()
                && gearbox::downshift_waits(self.paddles.gear(), t.speed, &over_rev);
            if waits && !self.down_waited {
                let below = match self.paddles.gear() {
                    Gear::Forward(n) => i32::from(n) - 1,
                    _ => 0,
                };
                info!(
                    Dryverpunk::env(),
                    "paddle downshift to {below} waits at {:.1} m/s: it would over-rev", t.speed
                );
            }
            self.down_waited = waits;
            let down = down && !waits;
            let h = if t.shift_mode == 2 { h_gear() } else { None };
            // "both": the H-shifter's moves set the gear too.
            self.paddles.clutch(clutch_in);
            let picked = self.paddles.update(up, down, h, forward, t.speed);
            // A dual clutch's paddles never lug: too slow for the gear, it shifts down.
            // By the gears' own stall speeds with strict clutch too: its full minimum speeds
            // refused 3rd under 74 km/h (G29, 2026-12-20).
            let gear = self.paddles.fit(&paddle_stall_speeds, t.speed);

            if gear != picked {
                info!(
                    Dryverpunk::env(),
                    "paddle gear {picked:?} -> {gear:?} at {:.1} m/s: under its stall speed",
                    t.speed
                );
            }
            from_lever = self.paddles.from_lever();
            gear
        });
        let over = gearbox::refuses_over_rev(
            shifter,
            self.gear_written,
            self.gearbox.last_forward,
            t.speed,
            &over_rev,
        );
        let reverse = gearbox::refuses_reverse(shifter, self.gear_written, t.speed);
        let refused =
            if self
                .over_rev_hold
                .update(over || reverse, shifter, from_lever, clutch_in, now)
            {
                // The hold keeps one gear: R can only be refused for rolling forward.
                Some(if shifter == Some(Gear::Reverse) {
                    gearbox::Refused::RollingForward
                } else {
                    gearbox::Refused::OverRev
                })
            } else if no_clutch {
                Some(gearbox::Refused::NoClutch)
            } else {
                None
            };
        self.gearbox.shift_sound = settings.shift_sound;
        self.gearbox.game_shift = settings.game_shift;
        self.gearbox.clutch_pull = settings.clutch_pull;
        self.gearbox.clutch_share = settings
            .clutch_slip
            .then(|| gearbox::clutch_share(pedal(2), settings.clutch_bite));
        // The slope only while it matters: it takes script calls.
        let held = settings.hill_start && self.gearbox.holding;
        let hill = gearbox::Hill {
            held,
            gear: shifter,
            clutch_in,
            share: self.gearbox.clutch_share,
            brake: pedal(1),
            handbrake: self.handbrake,
            pitch: held
                .then(game::player_vehicle::motion)
                .flatten()
                .map_or(f32::NAN, |m| m.pitch),
        };
        let hill_hold = self.hill.update(&hill, now);
        // As of last tick: the gearbox decides on the slip with this tick's gear.
        let slipping = self.gearbox.clutch_slips()
            || self
                .gearbox
                .wheels_spin(&stall_speeds, &bands, t.rpm_range());
        let revving = self.gearbox.revving(&stall_speeds, &bands, t.rpm_range());
        let lever_gear = shifter.filter(|_| from_lever).and_then(|g| match g {
            dryverpunk_core::input::Gear::Reverse => Some(0),
            dryverpunk_core::input::Gear::Forward(n) => Some(i32::from(n)),
            dryverpunk_core::input::Gear::Neutral => None,
        });
        let blocked = self
            .blocked
            .update(lever_gear, clutch_in || slipping, t.speed, now);
        // Engine start: a press of its bind; with the bind unset and strict clutch, the throttle.
        // Without strict clutch the throttle start is `gearbox::auto_start`'s, with its delay and
        // the gear for the speed.
        let engine_bind = map.vehicle[mapping::VEHICLE_ACTIONS
            .iter()
            .position(|a| *a == "engine")
            .unwrap_or(0)]
        .input;
        // With a start input (either bind) the throttle starts nothing, unless the setting asks
        // for it: a stalled car is started again (owner of the G29, 2026-12-20).
        let has_start = map.engine_start.input != Bind::Unset || engine_bind != Bind::Unset;
        let throttle_start = settings.throttle_start || !has_start;
        let start_held = self.gestures.held(map.engine_start) || self.engine_bind_held;
        let pressed = start_held && !self.start_held;
        let start =
            pressed || (throttle_start && settings.strict_clutch && pedal(0) > START_THROTTLE);
        // The ignition: held from a press with the engine running, it switches it off. A press
        // that started the engine doesn't (the engine wasn't running when it went down).
        let running = self.gearbox.engine_state() == gearbox::EngineState::Running;
        if !start_held || !running {
            self.start_running_since = None;
        } else if pressed {
            self.start_running_since = Some(now);
        } else if self
            .start_running_since
            .is_some_and(|t| now.saturating_duration_since(t) >= SWITCH_OFF_HOLD)
        {
            self.start_running_since = None;
            if self.gear_written.is_some() {
                self.gearbox.switch_off();
            }
        }
        self.start_held = start_held;
        self.gear_written = self.gearbox.update(
            t.manual && t.focused,
            t.vehicle,
            start,
            &gearbox::Inputs {
                shifter,
                clutch_in,
                slipping,
                choked: self.gearbox.choked(),
                dead: self.gearbox.dead(),
                own_clutch: self.gearbox.own_clutch(from_lever),
                was_stalled: self.gearbox.stalled,
                revving,
                brake: pedal(1),
                throttle: pedal(0),
                handbrake: self.handbrake,
                speed: t.speed,
                forward_gears: (gear_count > 0).then_some(gear_count),
                min_speeds,
                strict_clutch: settings.strict_clutch,
                stall_speeds: &stall_speeds,
                refused,
                hill_hold,
                paddles: !from_lever,
                blocked,
                throttle_start,
            },
            settings
                .rev_match
                .then(|| game::transmission::Revs {
                    rpm: t.rpm().unwrap_or(f32::NAN),
                    bands,
                    range: t.rpm_range(),
                    settle: Duration::from_millis(
                        u64::try_from(settings.rev_match_ms).unwrap_or(0),
                    ),
                    free_rev: settings.free_rev,
                })
                .as_ref(),
        );
        self.log_engine();
        self.follow_engine(t.vehicle);
        // The gearbox only says whether the car may roll free; what slows it is
        // `game::resistance`'s.
        let free = settings.free_roll
            && self.gear_written.is_some()
            && self
                .gearbox
                .decision
                .as_ref()
                .is_some_and(gearbox::Decision::rolls_free);
        self.resistance.update(t.vehicle, settings.air_drag, free);
        self.gearbox.status += &self.resistance.status();
        // Blocked for as long as manual is on, not only on ticks the gearbox writes: on a tick
        // it skips (unfocused, no wheel, gear table unreadable) the automatic would shift and
        // the gearbox would then force its last gear back at the new speed.
        game::gear_hook::set_active(t.manual);
        if t.settings.enabled && t.settings.gearbox_manual {
            if !game::gear_hook::installed() {
                self.gearbox.status = "off (gear hook not installed)".into();
            } else if hud::autodrive() == Some(true) {
                self.gearbox.status = "off (autodrive)".into();
            }
        }
    }

    /// Log the engine's state changes (stalling, saved, off, cranking, started).
    fn log_engine(&mut self) {
        use gearbox::EngineState::{Cranking, Off, Running, Stalling};
        let (was, now) = (self.engine_state, self.gearbox.engine_state());
        if was == now {
            return;
        }
        self.engine_state = now;
        let cause = self.gearbox.engine_cause().map_or("none", |c| c.name());
        let env = Dryverpunk::env();
        match (was, now) {
            (Running, Stalling) => info!(env, "engine stalling ({cause})"),
            (Stalling, Running) => {
                info!(env, "engine saved (clutch, neutral or a gear that pulls)")
            }
            (Stalling, Off) => info!(env, "engine off ({cause})"),
            (Running, Off) => info!(env, "engine switched off"),
            (Off, Cranking) => info!(env, "engine cranking"),
            (Cranking, Off) => info!(env, "starter stopped, engine still off ({cause})"),
            (Cranking, Running) if self.gearbox.auto_started => {
                info!(env, "engine started (throttle)")
            }
            (Cranking, Running) => info!(env, "engine started (start input)"),
            (_, Running) => info!(env, "engine running again (gearbox reset)"),
            (was, now) => info!(env, "engine {} -> {}", was.name(), now.name()),
        }
    }

    /// The game's engine follows the manual gearbox's: off while it is off after a stall, also
    /// while the gearbox doesn't write (alt-tab), and on again once started or when the gearbox
    /// lets go of it (another car, manual off). A car left while stalled is left to the game,
    /// which starts the engine of a car the player gets into. Game thread only.
    fn follow_engine(&mut self, vehicle: usize) {
        let off = vehicle != 0 && self.gearbox.engine_off();
        if off == self.game_engine_off {
            return;
        }
        self.game_engine_off = off;
        if vehicle != 0 {
            let action = if off { "engine_off" } else { "engine_on" };
            natives::input::vehicle_action(Dryverpunk::env(), action, true);
        }
    }

    /// The HUD widgets (hud.reds).
    fn hud(&self, t: &Tick, conditions: &ffb::Conditions) {
        let (settings, map) = (&t.settings, &t.map);
        let flag = |b: bool| if b { 1.0 } else { 0.0 };
        let opt = |v: Option<f32>| v.unwrap_or(f32::NAN);
        Hud::Driving.set(flag(conditions.driving));
        Hud::Gear.set(opt(self
            .gearbox
            .shown_gear()
            .or(self.gear_written)
            .or(conditions.gear)
            .map(|g| g as f32)));
        Hud::Manual.set(flag(t.manual));
        Hud::Prnd.set(self.prnd.pos.map_or(-1.0, |p| f32::from(p.code())));
        Hud::Stalled.set(flag(self.gearbox.stalled));
        // Cruise's set speed, km/h; 0 while off.
        Hud::Cruise.set(match (self.cruise.mode(), self.cruise.target()) {
            (Some(dryverpunk_core::cruise::Mode::Cruise), Some(v)) => {
                (v * dryverpunk_core::cruise::KMH).round()
            }
            _ => 0.0,
        });
        Hud::RpmFraction.set(opt(conditions.rpm_fraction));
        Hud::Rpm.set(opt(t.rpm()));
        let position = t.input.as_ref().map(|s| map.steer(s));
        Hud::RimDeg.set(opt(position.map(|p| p * map.rotation_deg / 2.0)));
        Hud::RotationDeg.set(map.rotation_deg);
        Hud::SteerRangeDeg.set(t.steer_range_deg);
        Hud::RoadWheelDeg.set(opt(conditions.road_wheel.map(f32::to_degrees)));
        Hud::FullLockDeg.set(opt(game::wheel_phys::max_wheel_turn()));
        Hud::Throttle.set(pedal(0));
        Hud::Brake.set(pedal(1));
        Hud::Clutch.set(pedal(2));
        let hide_hud_in_vr = settings.vr_enabled && settings.vr_hide_hud && t.vr.stereo_active;
        Hud::Widgets.set(if hide_hud_in_vr {
            0.0
        } else {
            (u8::from(settings.hud_wheel)
                | u8::from(settings.hud_tach) << 1
                | u8::from(settings.hud_pedals) << 2
                | u8::from(settings.hud_cue) << 3) as f32
        });
        Hud::Scale.set(settings.hud_scale);
        Hud::Bike.set(flag(t.bike));
        Hud::Handbrake.set(flag(self.handbrake));
        Hud::Lever.set(self.lever.value);
        let none = |_: u16| false;
        let inputs = t.inputs(&none);
        let paddle = |a: Trigger, b: Trigger| {
            opt(t
                .input
                .as_ref()
                .map(|_| flag(a.input.held(&inputs) || b.input.held(&inputs))))
        };
        Hud::UpshiftPaddle.set(paddle(map.upshift, map.seq_up));
        Hud::DownshiftPaddle.set(paddle(map.downshift, map.seq_down));
        input::xinput::set_pass_rumble(settings.game_rumble);
        let (rumble_left, rumble_right, _) = input::xinput::rumble();
        Hud::Autodrive.set(hud::autodrive().map_or(f32::NAN, flag));
        Hud::FollowDeg.set(opt(conditions.follow.map(|p| p * map.rotation_deg / 2.0)));
        Hud::FlatTires.set(f32::from(conditions.flat_tires));
        // The dash panel comes from CyberpunkVR Port, whose spawn natives exist only in VR.
        let vr_dash = settings.vr_enabled
            && settings.vr_hud_dash
            && !settings.vr_hide_hud
            && t.vr.stereo_active;
        Hud::VrDash.set(flag(vr_dash));
        Hud::VrDashRight.set(settings.vr_hud_right);
        Hud::VrDashUp.set(settings.vr_hud_up);
        Hud::VrDashForward.set(settings.vr_hud_forward);
        Hud::RumbleLeft.set(rumble_left);
        Hud::RumbleRight.set(rumble_right);
    }

    /// Rev lights: toward the gear's shift point (its max engine RPM, else the engine's max);
    /// dark out of the car, when stalled, and with the engine off.
    fn rev_lights(&self, t: &Tick, conditions: &ffb::Conditions) {
        let gear_max_rpm = conditions.gear.and_then(|g| t.gear_max_rpm(g));
        rev_lights::update(
            t.settings.rev_lights_experimental,
            t.engine_shift_fraction(gear_max_rpm)
                .filter(|_| conditions.driving && !self.gearbox.stalled),
        );
    }

    /// External UDP telemetry export (Forza Data Out) and per-drive binary troubleshooting
    /// capture (`debug.telemetry_dump`), rate-limited and non-blocking.
    fn export_telemetry(
        &mut self,
        env: &SdkEnv,
        t: &Tick,
        ffb_out: &ffb::Output,
        conditions: &ffb::Conditions,
        target: &ffb::Target,
        pad: u16,
    ) {
        let now = Instant::now();
        let dt = now
            .saturating_duration_since(self.last_export_tick)
            .as_secs_f32();
        self.last_export_tick = now;

        let udp_config = match t.settings.telemetry_config() {
            Ok(cfg) if cfg.protocol != telemetry_export::Protocol::Off => Some(cfg),
            _ => None,
        };
        // The record key (or the CET window's button) starts and stops a recording of this
        // drive with the debug tools on, whatever `debug.telemetry_dump` says; the memory scan
        // follows it.
        if natives::recording::take_record_toggle() && t.settings.debug {
            self.manual_record = !self.manual_record;
            telemetry::memscan_set(self.manual_record);
        }
        if self.manual_record && (t.vehicle == 0 || !t.settings.debug) {
            self.manual_record = false;
        }
        let dump_on = t.settings.debug && (t.settings.debug_telemetry_dump || self.manual_record);
        if udp_config.is_none() {
            self.exporter.reset();
        }
        if udp_config.is_none() && !dump_on {
            self.close_input_capture(now);
            if let Some(done) = self.recorder.stop() {
                log_dump(env, &done);
            }
            self.accel.reset();
            return;
        }

        if self.export_vehicle != t.vehicle {
            self.export_vehicle = t.vehicle;
            self.export_distance_m = 0.0;
            self.accel.reset();
        }
        if conditions.player_updates != self.export_player_updates {
            self.export_player_updates = conditions.player_updates;
            self.export_player_update_at = Some(now);
        }
        let simulating = self
            .export_player_update_at
            .is_some_and(|at| now.saturating_duration_since(at) <= ffb::WATCHDOG);
        let active = conditions.driving && !conditions.paused && simulating;
        if active && dt > 0.0 && dt < 0.5 {
            self.export_distance_m += t.speed.abs() * dt;
        }
        let accel_local = self.accel.update(conditions.motion, dt);
        let (rpm_idle, rpm_max) = t.rpm_range();
        let rpm = if active && !self.gearbox.stalled {
            t.rpm().unwrap_or(0.0)
        } else {
            0.0
        };
        let gear = self
            .gearbox
            .shown_gear()
            .or(self.gear_written)
            .or(conditions.gear)
            .unwrap_or(-1);
        let steer = t.input.as_ref().map_or(0.0, |s| t.map.steer(s));
        let lever = if self.lever.value.is_finite() {
            self.lever.value.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let handbrake = if self.handbrake { 1.0 } else { lever };
        let (vel_local, heading, pitch, roll, body_slip, wheel_slip) = match conditions.motion {
            Some(m) => {
                let slip = if m.v_x.abs() > 1.0 {
                    m.v_y.atan2(m.v_x.abs())
                } else {
                    0.0
                };
                (
                    m.to_local(m.world_velocity),
                    m.heading,
                    m.pitch,
                    m.roll,
                    slip,
                    m.wheel_slip,
                )
            }
            None => ([0.0; 3], 0.0, 0.0, 0.0, 0.0, 0.0),
        };
        // telemetry_export's wheel order is [FL, FR, RL, RR]; these are the chassis wheels in
        // that order: [FL, FR, RR, RL] on a car, front 0 and rear 1 on a bike (both shown on
        // each side).
        let wheel_map: [usize; 4] = if conditions.chassis.map_or(t.bike, |ch| ch.two_wheels) {
            [0, 0, 1, 1]
        } else {
            [0, 1, 3, 2]
        };
        let reorder = |w: [f32; 4]| wheel_map.map(|i| w[i]);
        let (
            contact,
            damper_force,
            suspension_compression,
            suspension_max_travel,
            tire_radius,
            world_pos,
            mass,
        ) = match conditions.chassis {
            Some(ch) => (
                wheel_map.map(|i| ch.contact[i]),
                reorder(ch.damper_force),
                reorder(ch.spring_compression),
                reorder(ch.suspension_travel),
                reorder(ch.tire_radius),
                ch.position,
                ch.mass,
            ),
            None => (
                [!ffb_out.in_air; 4],
                [0.0; 4],
                [0.0; 4],
                [0.0; 4],
                [0.0; 4],
                [0.0; 3],
                0.0,
            ),
        };
        let speed_scale = ((t.speed.abs() - 2.0) / 13.0).clamp(0.0, 1.0);
        let surface_rumble = [0, 1, 2, 3].map(|i| {
            if contact[i] && !ffb_out.in_air {
                ffb::surface_level(&game::wheel_phys::surface_name(wheel_map[i])) * speed_scale
            } else {
                0.0
            }
        });
        let sample = telemetry_export::Sample {
            active,
            timestamp_ms: self.exporter.timestamp_ms(now),
            speed: t.speed,
            rpm,
            rpm_idle,
            rpm_max,
            gear,
            gear_count: t.forward_gear_count(),
            throttle: pedal(0),
            brake: pedal(1),
            clutch: pedal(2),
            handbrake,
            steer,
            steer_deg: steer * t.map.rotation_deg / 2.0,
            road_wheel_deg: conditions.road_wheel.map_or(0.0, f32::to_degrees),
            accel_local,
            vel_local,
            yaw_rate: ffb_out.yaw_rate.to_radians(),
            heading,
            pitch,
            roll,
            world_pos,
            body_slip,
            wheel_slip,
            in_air: ffb_out.in_air,
            contact,
            damper_force,
            suspension_compression,
            suspension_max_travel,
            tire_radius,
            surface_rumble,
            distance_m: self.export_distance_m,
            stalled: self.gearbox.stalled,
            bike: t.bike,
            mass,
            flat_tires: conditions.flat_tires,
            ffb_cue: ffb_out.cue as u8,
        };
        if let Some(config) = udp_config {
            self.exporter.send(config, &sample, now);
        }

        // The game's own input (read downstream of the game's input system, so overlays that
        // keep input from the game keep it out of the dump too), captured only while driving
        // with the game focused, no menu or CET overlay, after a settle delay.
        let gates_open = dump_on
            && active
            && t.window_focused
            && !t.vr.menu_open
            && car::in_menu() == Some(false)
            && car::overlay_open() == Some(false);
        if !gates_open {
            self.close_input_capture(now);
        }
        let input_captured = self.input_gate.allow(gates_open, now);

        if !dump_on {
            if let Some(done) = self.recorder.stop() {
                log_dump(env, &done);
            }
            return;
        }

        let game_input = game::input_hook::take_game_input();
        let (game_input, game_actions) = if input_captured {
            self.actions_latch |= natives::input::take_game_actions();
            (game_input, self.actions_latch)
        } else {
            natives::input::clear();
            self.actions_latch = 0;
            (None, 0)
        };
        let (game_accelerate, game_decelerate, game_turn) = game_input.unwrap_or_default();
        let (wheel_buttons, wheel_axes, wheel_pov, shifter_gear) = match &t.input {
            Some(state) => {
                let sg = gear_code(t.map.shifter.and(t.gear()).map(|g| match g {
                    Gear::Reverse => 0,
                    Gear::Neutral => -1,
                    Gear::Forward(n) => i32::from(n),
                }));
                (
                    telemetry_export::frame::pack_buttons(&state.buttons),
                    telemetry_export::frame::pack_axes(&state.axes),
                    (state.pov & 0xFFFF) as u16,
                    sg,
                )
            }
            None => ([0; 4], [0; 8], 0xFFFF, 0),
        };
        // The pedal axes on a device of their own, as it reads them.
        let ext_pedal_axes = t.map.pedals().map(|a| {
            t.raw_axis(a.filter(|a| a.source != Source::Primary))
                .map_or(0, |raw| {
                    raw.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
                })
        });
        let (xinput_real_pad, xinput_pad) = input::xinput::real_state();
        let (xinput_rumble_l, xinput_rumble_r) = input::xinput::rumble_raw();

        let (clutch, clutch_share) = game::clutch_hook::probe();
        let clutch_on = clutch.mode() != dryverpunk_core::clutch::Mode::Off;
        let frame = telemetry_export::Frame {
            window_focused: t.window_focused,
            input_captured,
            game_input_valid: game_input.is_some(),
            ffb_clipped: ffb_out.clipped,
            xinput_real_pad,
            ext_handbrake_active: self.lever.is_on(),
            ffb_gate: ffb_out.gate as u8,
            shifter_gear,
            manual_gearbox: Hud::Manual.get() > 0.5,
            tick_gap_ms: self.tick_gap.map_or(f32::NAN, |d| d.as_secs_f32() * 1000.0),
            tick_cost_ms: self
                .tick_cost
                .map_or(f32::NAN, |d| d.as_secs_f32() * 1000.0),
            device_rate: self.device.rate,
            device_busy: self.device.busy,
            device_write_max_ms: self.device.write_max_ms,
            gearbox_active: self.gearbox.active,
            gearbox_shifter: gear_code(self.gearbox.shifter),
            gearbox_selected: gear_code(self.gearbox.decision.map(|d| d.selected.unwrap_or(-1))),
            gearbox_stall_speed: self.gearbox.stall_speed,
            gearbox_stall_cause: gearbox::StallCause::code(self.gearbox.stall_cause),
            gearbox_hill_start: self.gearbox.hill_start,
            gearbox_blip: self.gearbox.blip,
            gearbox_clutch_pull: self.gearbox.pulling(),
            gearbox_neutral_brake: self.resistance.neutral_brake().unwrap_or(f32::NAN),
            gearbox_throttle_brakes: self.throttle_brakes,
            gearbox_rev_throttle: self.rev_throttle.unwrap_or(f32::NAN),
            clutch_mode: clutch.mode().code(),
            clutch_share,
            clutch_torque: if clutch_on { clutch.torque } else { f32::NAN },
            clutch_line_rpm: clutch.line_rpm,
            clutch_met_rpm: clutch.met_rpm,
            clutch_idle_help: clutch.idle_help,
            gearbox_target: gear_code(self.gearbox.decision.map(|d| d.target)),
            gearbox_engaged: gear_code(self.gearbox.decision.map(|d| d.engaged)),
            gearbox_game_target: gear_code(self.gearbox.game_gears.map(|g| g.0)),
            gearbox_game_engaged: gear_code(self.gearbox.game_gears.map(|g| g.1)),
            gearbox_clutch_in: self.gearbox.decision.is_some_and(|d| d.clutch_in),
            gearbox_auto_clutch: self.gearbox.decision.is_some_and(|d| d.auto_clutch),
            gearbox_holding: self.gearbox.holding,
            gearbox_shudder: self.gearbox.shudder,
            gearbox_engine: self.gearbox.engine_state() as u8,
            gearbox_refused: gearbox::Refused::code(self.gearbox.refused),
            gearbox_cut_throttle: self.gearbox.cut_throttle,
            gearbox_throttle_scale: self.gearbox.throttle_scale,
            gearbox_lift: self.gearbox.lifted,
            gearbox_preseat: self.gearbox.preseat,
            gearbox_matched_rpm: self.gearbox.matched_rpm.unwrap_or(f32::NAN),
            gearbox_free_rpm: self.gearbox.free_rpm.unwrap_or(f32::NAN),
            gearbox_last_forward: self.gearbox.last_forward.clamp(0, 127) as i8,
            cruise_mode: match self.cruise.mode() {
                None => 0,
                Some(dryverpunk_core::cruise::Mode::Cruise) => 1,
            },
            cruise_target: self
                .cruise
                .target()
                .map_or(f32::NAN, |v| v * dryverpunk_core::cruise::KMH),
            cruise_throttle: self.cruise.output,
            gearbox_status: self
                .prnd
                .status()
                .unwrap_or_else(|| self.gearbox.status.clone()),
            handbrake_held: Hud::Handbrake.get() > 0.5,
            paddles: [
                Hud::UpshiftPaddle.get() > 0.5,
                Hud::DownshiftPaddle.get() > 0.5,
            ],
            autodrive: Hud::Autodrive.get(),
            rotation_deg: Hud::RotationDeg.get(),
            steer_range_deg: Hud::SteerRangeDeg.get(),
            full_lock_deg: Hud::FullLockDeg.get(),
            follow_deg: Hud::FollowDeg.get(),
            handbrake_lever: Hud::Lever.get(),
            ffb_fade: ffb_out.fade,
            ffb_force: ffb_out.force,
            ffb_requested: ffb_out.requested,
            ffb_unclipped: ffb_out.unclipped,
            ffb_slip_angle: ffb_out.slip_angle,
            ffb_grip_use: ffb_out.grip_use,
            ffb_rear_slip: ffb_out.rear_slip,
            ffb_oversteer: ffb_out.oversteer,
            ffb_counter_steer: ffb_out.counter,
            ffb_pull: ffb_out.tires.flat_pull + ffb_out.tires.grind_pull,
            ffb_wobble: ffb_out.tires.wobble,
            ffb_heave: ffb_out.tires.heave_force,
            ffb_torque_steer: ffb_out.tires.torque_steer,
            ffb_rim_speed: ffb_out.rim_speed,
            ffb_aligning: ffb_out.aligning,
            ffb_impact: ffb_out.impact,
            ffb_soft_lock: ffb_out.soft_lock,
            ffb_centering: ffb_out.centering,
            ffb_speed_damper: ffb_out.speed_damper,
            ffb_spring: ffb_out.spring,
            ffb_damper: ffb_out.damper,
            ffb_friction: ffb_out.friction,
            ffb_vibration: ffb_out.vibration,
            ffb_vibration_hz: ffb_out.vibration_hz,
            ffb_front_buzz: ffb_out.cue_levels.front_buzz,
            ffb_rear_rumble: ffb_out.cue_levels.rear_rumble,
            ffb_wheelspin: ffb_out.cue_levels.wheelspin,
            ffb_thump: ffb_out.cue_levels.thump,
            ffb_road: ffb_out.cue_levels.road,
            ffb_stall: ffb_out.cue_levels.stall,
            ffb_engine: ffb_out.cue_levels.engine,
            ffb_shift: ffb_out.cue_levels.shift,
            ffb_limiter: ffb_out.cue_levels.limiter,
            ffb_brake: ffb_out.cue_levels.brake,
            ffb_lockup: ffb_out.cue_levels.lockup,
            ffb_grind: ffb_out.cue_levels.grind,
            ffb_crank: ffb_out.cue_levels.crank,
            ffb_played: ffb::CueLevels::playing(ffb_out.cue, ffb_out.vibration).to_array(),
            ffb_hz: ffb_out.cue_hz.to_array(),
            ffb_raw: ffb_out.cue_raw.to_array(),
            ffb_wave: ffb::CueLevels::CUES.map(|c| c.waveform() as u8),
            ffb_waveform: ffb_out.waveform as u8,
            wheel_buttons,
            wheel_axes,
            wheel_pov,
            pad_buttons: pad,
            xinput_buttons: xinput_pad.buttons,
            xinput_trigger: [xinput_pad.left_trigger, xinput_pad.right_trigger],
            xinput_stick: [
                xinput_pad.thumb_lx,
                xinput_pad.thumb_ly,
                xinput_pad.thumb_rx,
                xinput_pad.thumb_ry,
            ],
            xinput_rumble: [xinput_rumble_l, xinput_rumble_r],
            ext_pedal_axes,
            game_accelerate,
            game_decelerate,
            game_turn,
            game_actions,
            ..telemetry_export::Frame::from_sample(&sample)
        };

        let dump_rate_hz = t.settings.telemetry_rate_hz.clamp(10, 120) as u16;
        let (vehicle_name, vehicle_record) = car::vehicle_info();
        let metadata_ready = conditions.chassis.is_some() && !vehicle_record.is_empty();
        let out_dir = paths::out_dir();
        let frames_taken = self.recorder.frames_taken();
        if let Some(done) = self.recorder.tick(
            dump_on,
            t.vehicle,
            dump_rate_hz,
            &frame,
            metadata_ready,
            &out_dir,
            now,
            || telemetry_export::Model::new(conditions, target, ffb_out),
            |started_unix| {
                let (gear_min_speeds_mps, gear_max_speeds_mps, gear_max_rpms) =
                    match &t.transmission {
                        Some(tr) => (
                            tr.min_speeds().to_vec(),
                            tr.max_speeds().to_vec(),
                            tr.max_rpms().to_vec(),
                        ),
                        None => (Vec::new(), Vec::new(), Vec::new()),
                    };
                let devices = env_scan::devices().iter().map(device_summary).collect();
                let wheel = self.device.device.as_ref().map(|(d, _)| device_summary(d));
                let mapping = Some(telemetry_export::MappingSummary {
                    profile: t.map.profile.to_string(),
                    verified: t.map.verified,
                    rotation_deg: t.map.rotation_deg,
                    steer_range: t.map.steer_range,
                    steer_axis: t.map.steer.index,
                    throttle_axis: t.map.throttle.index,
                    brake_axis: t.map.brake.index,
                    clutch_axis: t.map.clutch.map(|a| a.index),
                    pedals_released_at_max: t.map.pedals_released_at_max(),
                    clutch_as_brake: t.map.clutch_as_brake,
                    separate_pedals: t.map.separate_pedals(),
                    force_sign: t.map.force_sign,
                    shifter_reverse_button: t.map.shifter.map(|(_, s)| s.reverse),
                    shifter_first_gear_button: t.map.shifter.map(|(_, s)| s.first_gear),
                    handbrake_button: button_index(t.map.handbrake.input),
                    upshift_button: button_index(t.map.upshift.input),
                    downshift_button: button_index(t.map.downshift.input),
                    ffb_toggle_button: button_index(t.map.ffb_toggle.input),
                    gearbox_toggle_button: button_index(t.map.gearbox_toggle.input),
                });
                let hardware = telemetry_export::HardwareInfo {
                    wheel,
                    mapping,
                    separate_pedals: self
                        .devices
                        .infos(&device_ids(
                            t.map.pedals().iter().flatten().map(|a| a.source),
                        ))
                        .first()
                        .map(|d| device_summary(d)),
                    external_handbrake: self
                        .devices
                        .infos(&device_ids(t.map.lever.source()))
                        .first()
                        .map(|d| device_summary(d)),
                    devices,
                    vr: telemetry_export::VrSummary {
                        detected: t.vr.detected,
                        stereo_active: t.vr.stereo_active,
                        road_curve_suppressed: t.vr.road_curve_suppressed,
                        cabin_lock_active: mapping::vr_cabin_lock_active(
                            &t.settings,
                            t.vr.stereo_active,
                            t.bike,
                        ),
                    },
                    xinput: telemetry_export::XInputSummary {
                        hooked: input::xinput::is_installed(),
                        real_pad_connected: xinput_real_pad,
                    },
                };
                telemetry_export::CarMetadata {
                    dryverpunk_version: version::BUILD_VERSION.to_string(),
                    started_unix,
                    rate_hz: dump_rate_hz,
                    environment: Some(env_scan::snapshot()),
                    hardware: Some(hardware),
                    settings: t.settings.sanitized_entries(),
                    vehicle_name,
                    vehicle_record,
                    bike: t.bike,
                    mass_kg: mass,
                    rpm_idle,
                    rpm_max,
                    gear_count: t.forward_gear_count(),
                    max_wheel_turn_deg: game::wheel_phys::max_wheel_turn(),
                    axles_m: conditions.chassis.and_then(|ch| ch.axles),
                    tire_radius_m: tire_radius,
                    suspension_max_travel_m: suspension_max_travel,
                    gear_min_speeds_mps,
                    gear_max_speeds_mps,
                    gear_max_rpms,
                }
            },
        ) {
            log_dump(env, &done);
        }
        self.recorder.settings(&t.settings);
        if self.recorder.frames_taken() != frames_taken {
            self.actions_latch = 0;
        }
    }

    /// Stop capturing the game's input for recordings: the settle delay starts over and every
    /// latched action is dropped.
    fn close_input_capture(&mut self, now: Instant) {
        self.input_gate.allow(false, now);
        natives::input::clear();
        self.actions_latch = 0;
    }

    /// Memory scan: requests from CET, the poke, then a frame if one is due. With the debug
    /// tools off, requests are dropped and any recording or poke is ended.
    fn memscan(&mut self, t: &Tick) {
        let debug = t.settings.debug;
        let (toggle, set, commands) = telemetry::take_memscan_requests();
        if !debug {
            self.memscan.off();
            telemetry::set_memscan_poke_text(String::new());
        } else if toggle || set.is_some_and(|on| on != self.memscan.recording()) {
            self.memscan.toggle(t.vehicle);
        }
        if debug && !commands.is_empty() {
            self.memscan.apply_commands(commands);
            telemetry::set_memscan_poke_text(self.memscan.poke_text());
        }
        self.memscan.apply_poke(t.vehicle);
        let shifter = t.gear().map_or(f32::NAN, |g| match g {
            Gear::Reverse => 0.0,
            Gear::Neutral => -1.0,
            Gear::Forward(n) => f32::from(n),
        });
        let steer = t.input.as_ref().map_or(f32::NAN, |s| t.map.steer(s));
        let (bb_gear, bb_rpm) = car::last_refs();
        let ref_gear = t.live_gear().map_or(bb_gear, |g| g as f32);
        let ref_rpm = t.rpm().unwrap_or(bb_rpm);
        self.memscan.tick(&[
            ref_gear,
            ref_rpm,
            t.speed,
            pedal(0),
            pedal(1),
            steer,
            if self.handbrake { 1.0 } else { 0.0 },
            shifter,
        ]);
        telemetry::set_memscan_status(self.memscan.status());
    }

    /// Feed the game through the selected path while the wheel is readable.
    fn inject(&mut self, t: &Tick) {
        let (settings, map) = (&t.settings, &t.map);
        let mut rev = None;
        let mut brakes = false;
        let injected = t.pedals.map(|mut values| {
            // Manual gearbox: a stalled engine gives no power, and the pedals go to the game
            // inputs that drive and brake in the car's direction (`gearbox::route_pedals`).
            if self.gearbox.stalled {
                values.throttle = 0.0;
            } else if self.gearbox.throttle_brakes(t.speed) {
                brakes = true;
                // The engine still revs: nothing is connected to it.
                rev = t
                    .focused
                    .then_some(values.throttle * self.gearbox.throttle_scale);
                values.throttle = 0.0;
            }
            // Rev matching: cut, then back over a moment; and the blip that brings the engine
            // up to a gear's speed while the gear is out.
            values.throttle =
                (values.throttle * self.gearbox.throttle_scale).max(self.gearbox.blip);
            if let Some(p) = self.prnd.pedals {
                (values.throttle, values.brake) = (p.accel, p.decel);
            } else if self.gearbox.active {
                (values.throttle, values.brake) = gearbox::route_pedals(
                    values.throttle,
                    values.brake,
                    self.gearbox.reverse,
                    t.speed,
                );
            }
            values
        });
        game::clutch_hook::rev(rev);
        (self.throttle_brakes, self.rev_throttle) = (brakes, rev);
        match (injected, t.mode) {
            // Direct writes bypass the game's input contexts, so only while the game (or VR
            // headset session) has focus and no VR menu/world map is open.
            (Some(values), InputMode::Direct) if t.focused && !t.vr.menu_open => {
                let wheel = t.input.as_ref().map_or(0.0, |s| map.steer(s));
                let hold_center = t.vr.stereo_active
                    && settings.vr_enabled
                    && settings.vr_suppress_hand_steering
                    && !t.vr.weapon_drawn;
                game::input_hook::publish(
                    steer_command(wheel, map.steer_range, settings, t.vr.stereo_active, t.bike),
                    values.throttle,
                    values.brake,
                    hold_center,
                );
            }
            _ => game::input_hook::deactivate(),
        }
    }

    /// The overlay's status text; once a second it also updates the frame rate.
    fn report(&mut self, t: &Tick, ffb_out: &ffb::Output, pad: u16) {
        let (settings, map, focused) = (&t.settings, &t.map, t.focused);
        let force = ffb_out.force;
        let report = self.last_report.elapsed() >= REPORT_EVERY;
        if report {
            self.rate = self.ticks_since_report as f32 / self.last_report.elapsed().as_secs_f32();
            self.ticks_since_report = 0;
            self.last_report = Instant::now();
        }

        let device = match &self.device.device {
            Some((i, _)) => format!("{} ({:04X}:{:04X}, {})", i.name, i.vid, i.pid, map.profile),
            None => "no wheel".into(),
        };
        // Short: the per-effect values, the axes and the buttons are in `.drvp` recordings, and the
        // wheel, pedals and car values in the export telemetry window.
        let mut text = format!(
            "{device}\n{:.0} frames/s, device {:.0}/s ({:.0}% busy)  focused {focused}{}",
            self.rate,
            self.device.rate,
            self.device.busy * 100.0,
            if !t.window_focused && t.vr_focused {
                " (vr)"
            } else {
                ""
            },
        );
        if let Some(vr_line) = self.vr.status(&t.vr) {
            text += &format!("\n{vr_line}");
        }
        text += &format!(
            "\nffb: gate {}  out {force:+.2}{}  (kill switch key)",
            ffb_out.gate.name(),
            if ffb_out.in_air { "  IN AIR" } else { "" },
        );
        let path = match t.mode {
            InputMode::Off => String::new(),
            InputMode::Direct => format!(": {}", game::input_hook::status()),
        };
        let gate = if t.listening.is_some() {
            "listening: press the input to bind".to_string()
        } else {
            input::bind::overlay_text(t.map.gate, t.map.shifter)
        };
        text += &format!(
            "\ninput {}{path}  |  pad {}  |  handbrake {}  lever {}  gate {}  |  devices {}",
            t.mode.name(),
            pad::text(pad),
            if self.handbrake { "ON" } else { "off" },
            self.lever.text(
                t.map.lever,
                t.map.lever_on_at.unwrap_or(settings.lever_on_at),
            ),
            gate,
            self.devices.text(&t.map.devices()),
        );
        text += &format!("\nxinput {}", input::xinput::status());
        text += &format!(
            "\ngearbox {}  ({})",
            self.prnd
                .status()
                .unwrap_or_else(|| self.gearbox.status.clone()),
            game::gear_hook::status(),
        );
        let telemetry_status = match t.settings.telemetry_config() {
            Ok(cfg) => self.exporter.status_line(cfg),
            Err(err) => format!("bad target ({err})"),
        };
        text += &format!("\ntelemetry {telemetry_status}");
        if let Some(dump_status) = self.recorder.status_line() {
            text += &format!("  |  dump {dump_status}");
        }
        if let Some(message) = &self.last_error {
            text += &format!("\nlast error: {message}");
        }
        if let Some(message) = game::offsets::build::unknown_message() {
            text += &format!("\n{message}");
        }
        set_status(text);
    }
}

/// A gear for a recording's `i8` channel: −1 neutral, 0 reverse, 1..; −2 for none.
fn gear_code(gear: Option<i32>) -> u8 {
    telemetry_export::frame::gear_code(gear)
}

/// Log a closed `.drvp` capture: saved, or cut short by a write error.
fn log_dump(env: &SdkEnv, done: &telemetry_export::FinishedDump) {
    let t = &done.totals;
    match &done.error {
        None => info!(
            env,
            "telemetry dump saved ({} frames, {} rows, {} events, {} dropped, {} bytes): {}",
            done.frames,
            t.total_rows(),
            t.events,
            t.dropped,
            t.bytes,
            done.path.display()
        ),
        Some(err) => warn!(
            env,
            "telemetry dump stopped by an error after {} frames ({}): {}",
            done.frames,
            err,
            done.path.display()
        ),
    }
}

fn device_summary(d: &DeviceInfo) -> telemetry_export::DeviceSummary {
    telemetry_export::DeviceSummary {
        name: d.name.clone(),
        vid: d.vid,
        pid: d.pid,
        force_feedback: d.force_feedback,
        dev_type: d.dev_type,
    }
}

#[cfg(test)]
mod input_gate_tests {
    use super::*;

    #[test]
    fn input_gate_requires_settle_cooldown_and_resets_immediately_when_closed() {
        let mut gate = InputGate::default();
        let t0 = Instant::now();
        assert!(!gate.allow(false, t0));
        assert!(!gate.allow(true, t0));
        assert!(!gate.allow(true, t0 + Duration::from_millis(499)));
        assert!(gate.allow(true, t0 + INPUT_SETTLE));
        // Closing any gate resets the cooldown immediately.
        assert!(!gate.allow(false, t0 + Duration::from_millis(600)));
        assert!(!gate.allow(true, t0 + Duration::from_millis(700)));
        assert!(!gate.allow(true, t0 + Duration::from_millis(1100)));
        assert!(gate.allow(true, t0 + Duration::from_millis(1200)));
    }
}
