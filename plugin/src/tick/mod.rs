//! The game loop: each tick of the game's `Running` state, on the game thread, [`Probe::update`]
//! reads the wheel and the car, computes the frame's force feedback, writes the gear and the
//! inputs, and publishes values for the scripts. Each phase is its own method, run in order on
//! the values of one [`Tick`].

mod drive_log;
mod mapping;

use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use dryverpunk_core::directinput::DeviceInfo;
use dryverpunk_core::input::{AXIS_MAX, Gear, State};
use dryverpunk_core::telemetry_export::dump_format::game_action;
use dryverpunk_core::{ffb, gearbox, pad, profile, steering, telemetry_export};
use red4ext_rs::log::{info, warn};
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
use mapping::{Mapping, effective_steer_range_deg, pedal_value, steer_command};

const REPORT_EVERY: Duration = Duration::from_secs(1);
const RETRY_OPEN_EVERY: Duration = Duration::from_secs(5);
/// Time dilation below this (radial menu, scanner, slow-mo) closes the FFB gate.
const SLOWED_TIME: f32 = 0.95;
/// Settle delay after the focus, menu, overlay and active-driving gates open before the
/// game's input is captured in `.drvp` dumps.
const INPUT_SETTLE: Duration = Duration::from_millis(500);
/// Switching the manual gearbox on above this speed (m/s) keeps the game's gear.
const ADOPT_GEAR_SPEED: f32 = 1.0;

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
    /// The Keys group's keys held last tick: record, FFB kill, gearbox toggle.
    keys_held: [bool; 3],
    ffb: ffb::Ffb,
    /// The game's handbrake is held through the pad (the wheel's button or the lever), while
    /// focused and driving.
    handbrake: bool,
    /// The external handbrake lever (`input/handbrake.rs`).
    lever: input::handbrake::Handbrake,
    pedals: input::pedals::Pedals,
    /// The paddles' sequential gear.
    paddles: gearbox::Sequential,
    /// The H-shifter's positions past six forward gears.
    high_gears: gearbox::HighGears,
    /// The last forward gear engaged, when it changed, and the last one that stayed in for
    /// `gearbox::HIGH_GEAR_SETTLE` (the "last gear" for `high_gears`).
    high_last: (i32, Instant, i32),
    /// The H-shifter's last position, and whether the gear it moved into waits for the
    /// clutch pedal (setting `gearbox.clutch_to_shift`).
    h_lever: Option<dryverpunk_core::input::Gear>,
    clutch_block: bool,
    /// The car the lever state belongs to, when the clutch pedal was last past its bite point,
    /// and when the refused-gear buzz starts if the gear is still blocked.
    block_vehicle: usize,
    clutch_at: Option<Instant>,
    /// The clutch pedal counts as pressed (in at the bite point, out a little below it, so
    /// a foot resting at the bite point doesn't flip the gear in and out).
    clutch_down: bool,
    /// The H-shifter's position as read and since when, and the last one that held for
    /// `LEVER_SETTLE` (a gate brushed on the way isn't a gear).
    lever_raw: Option<(Gear, Instant)>,
    lever_held: Option<Gear>,
    grind_at: Option<Instant>,
    /// The gear-refused buzz plays until then.
    grind_until: Option<Instant>,
    /// The last `high_gears` decision, for the log.
    pub high_choice: Option<gearbox::HighChoice>,
    /// The car and paddle-shift state the paddles' gear belongs to; when either changes the
    /// paddles start again from neutral, so a new car (or paddle shifting turned back on)
    /// doesn't get the last car's gear written while stopped.
    paddles_for: (usize, bool),
    /// The FFB and manual gearbox toggle buttons as held last tick (they act on a press).
    toggles_held: (bool, bool),
    /// Memory scan recorder and poke (`game/memscan.rs`).
    memscan: game::memscan::Memscan,
    /// Manual gearbox (`game/transmission.rs`).
    gearbox: game::transmission::Gearbox,
    /// The optional ABS (`dryverpunk_core::abs`): its state, when it last ran, whether it
    /// worked last tick (the wheel's pulse), and its last event for the log.
    abs: dryverpunk_core::abs::Abs,
    abs_at: Option<Instant>,
    abs_active: bool,
    pub abs_event: Option<dryverpunk_core::abs::Event>,
    /// The gear the manual gearbox wrote last tick (−1 neutral), for the shift kick.
    gear_written: Option<i32>,
    /// Per pedal (throttle, brake, clutch): has its axis reported a real value yet?
    pedal_seen: [bool; 3],
    /// The pause signals last logged (time system, photo mode, menu, slowed, VR menu): logged
    /// when they change, not every report.
    pause_logged: (Option<bool>, Option<bool>, Option<bool>, bool, bool),
    /// Runtime compatibility bridge for CyberpunkVR Port (vr.rs).
    vr: vr::VrBridge,
    /// Outbound UDP telemetry stream (Forza Data Out).
    exporter: telemetry_export::Exporter,
    /// Per-drive binary telemetry file recorder (`debug.telemetry_dump`).
    recorder: telemetry_export::Recorder,
    /// Settle gate for capturing the game's input in `.drvp` dumps.
    input_gate: InputGate,
    /// Dryverpunk hotkeys that acted since the last dump capture (`game_action` bits).
    hotkey_presses: u16,
    /// Game actions and hotkeys seen since the recorder last took a frame, so a tap shorter
    /// than the dump interval still lands in one.
    actions_latch: u16,
    /// Derived local-space acceleration for outbound telemetry.
    accel: telemetry_export::AccelTracker,
    last_export_tick: Instant,
    export_distance_m: f32,
    export_vehicle: usize,
    /// The last `player_updates` count seen by the export and when it changed: the pause menu
    /// and loading screens stop it, and `conditions.paused` doesn't cover them.
    export_player_updates: u32,
    export_player_update_at: Option<Instant>,
    /// The drive log's trackers (`drive_log.rs`).
    drive_log: drive_log::DriveLog,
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
    // Dark rev lights, sent by the device thread if it ticks again before it stops.
    rev_lights::off();
    // Stop the device thread, which drops the wheel (stopping and unloading every effect), and
    // let go of the pad's buttons.
    device::stop();
    *probe = None;
    crate::natives::vr::VR_ACTIVE.store(false, Ordering::Relaxed);
    input::xinput::deactivate_buttons();
    game::input_hook::deactivate();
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
    mode: InputMode,
    /// Riding a motorcycle.
    bike: bool,
    /// The player car's forward speed, m/s (0 when not driving).
    speed: f32,
    /// The player car's object address (0 when not driving).
    vehicle: usize,
    /// The blackboard gear and RPM from CET, when fresh.
    refs: Option<(f32, f32)>,
    manual: bool,
    /// The paddles shift gears (the manual gearbox is on and not set to the H-shifter only).
    paddle_shift: bool,
    /// A menu, photo mode or slowed time (`pause_signals`): the paddles are the pad's bumpers
    /// there, not gears.
    paused: bool,
    /// The pedals from the wheel or the pedal device, before the gearbox routes them; `None`
    /// without a wheel.
    pedals: Option<Pedals>,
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
            keys_held: [false; 3],
            ffb: ffb::Ffb::new(),
            handbrake: false,
            lever: input::handbrake::Handbrake::default(),
            pedals: input::pedals::Pedals::default(),
            paddles: gearbox::Sequential::default(),
            high_gears: gearbox::HighGears::default(),
            high_last: (0, Instant::now(), 0),
            h_lever: None,
            clutch_block: false,
            block_vehicle: 0,
            clutch_at: None,
            clutch_down: false,
            lever_raw: None,
            lever_held: None,
            grind_at: None,
            grind_until: None,
            high_choice: None,
            paddles_for: (0, false),
            toggles_held: (false, false),
            memscan: game::memscan::Memscan::default(),
            gearbox: game::transmission::Gearbox::default(),
            abs: dryverpunk_core::abs::Abs::default(),
            abs_at: None,
            abs_active: false,
            abs_event: None,
            gear_written: None,
            pedal_seen: [false; 3],
            pause_logged: (None, None, None, false, false),
            vr: vr::VrBridge::default(),
            exporter: telemetry_export::Exporter::new(),
            recorder: telemetry_export::Recorder::new(),
            input_gate: InputGate::default(),
            hotkey_presses: 0,
            actions_latch: 0,
            accel: telemetry_export::AccelTracker::default(),
            last_export_tick: Instant::now(),
            export_distance_m: 0.0,
            export_vehicle: 0,
            export_player_updates: 0,
            export_player_update_at: None,
            drive_log: drive_log::DriveLog::default(),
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
    fn injected(&mut self, state: &State, map: &Mapping) -> Pedals {
        // The separate pedal device's axes when it's in use, else the wheel's.
        let pedals = match (&self.pedals.state, map.separate_pedals) {
            (Some(p), true) => p,
            _ => state,
        };
        let mut pedal = |slot: usize, axis: Option<usize>| {
            let Some(axis) = axis else { return 0.0 };
            let raw = pedals.axes[axis];
            self.pedal_seen[slot] |= raw != 0;
            if self.pedal_seen[slot] {
                pedal_value(raw, map.pedals_released_at_max[slot])
            } else {
                0.0
            }
        };
        let throttle = pedal(0, Some(map.throttle_axis));
        let brake = pedal(1, Some(map.brake_axis));
        let clutch = pedal(2, map.clutch_axis);
        // Clutch as brake: the harder-pressed pedal brakes, and there's no clutch.
        let (brake, clutch) = if map.clutch_as_brake {
            (brake.max(clutch), 0.0)
        } else {
            (brake, clutch)
        };
        set_pedals([throttle, brake, clutch]);
        Pedals { throttle, brake }
    }

    fn update(&mut self, env: &SdkEnv) {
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
        let gearbox_key = self.keys(&settings, window_focused);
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
        self.read_pedal_device(env, &settings);
        let bike = game::player_vehicle::bike();
        let steer_range_deg = effective_steer_range_deg(&settings, vr.stereo_active, bike);
        let map = self.mapping(&settings, steer_range_deg);
        let input = self.device.input.clone();
        let pedals = input.as_ref().map(|state| self.injected(state, &map));
        self.toggles(
            env,
            &settings,
            &map,
            input.as_ref().filter(|_| focused),
            gearbox_key,
        );

        let manual = car::manual_gearbox();
        let mut t = Tick {
            mode: InputMode::from_enabled(settings.enabled),
            paddle_shift: manual && settings.shift_mode != 0,
            manual,
            settings,
            window_focused,
            vr_focused,
            focused,
            vr,
            map,
            steer_range_deg,
            input,
            bike,
            speed: game::player_vehicle::speed(),
            vehicle: game::player_vehicle::player_vehicle_ptr(),
            refs: car::fresh_refs(),
            pedals,
            paused: false,
        };
        let paused = self.pause_signals(env, &t.vr);
        t.paused = paused;
        self.car_physics(env, &mut t);
        let (ffb_out, conditions) = self.ffb(&t, paused);

        set_steer(t.input.as_ref().map_or(f32::NAN, |s| t.map.steer(s)));
        if t.input.is_none() {
            set_pedals([f32::NAN; 3]);
        }
        let pad = self.pad_buttons(env, &t);
        self.gearbox(&t);
        self.hud(&t, &conditions);
        self.rev_lights(&t, &conditions);
        self.export_telemetry(env, &t, &ffb_out, &conditions, pad);
        self.memscan(&t);
        self.inject(&t);
        self.drive_log.update(
            env,
            t.settings.drive_log,
            &t,
            &ffb_out,
            &conditions,
            pad,
            &self.gearbox,
        );
        self.report(env, &t, &ffb_out, pad);
    }

    /// The Keys group, on each press. Keys need the game's own window in front, even in VR, so
    /// keys typed in another app never reach Dryverpunk. Record counts presses for the CET mod,
    /// which toggles the CSV and sets the memory scan to match (debug tools only); the FFB key
    /// is the kill switch. Returns whether the gearbox key was pressed: it's handled with the
    /// wheel's toggle button ([`Probe::toggles`]).
    fn keys(&mut self, settings: &Settings, window_focused: bool) -> bool {
        let key = |code: i32| window_focused && code > 0 && window::down(VIRTUAL_KEY(code as u16));
        let keys = [
            settings.debug && key(settings.key_record),
            key(settings.key_ffb_kill),
            key(settings.key_gearbox_toggle),
        ];
        let pressed: [bool; 3] = std::array::from_fn(|i| keys[i] && !self.keys_held[i]);
        self.keys_held = keys;
        let bits = [
            game_action::DRYVERPUNK_RECORD,
            game_action::DRYVERPUNK_FFB_KILL,
            game_action::DRYVERPUNK_GEARBOX_TOGGLE,
        ];
        // Recorded when the key acts: the gearbox key only toggles with `general.enabled` on
        // (`toggles`).
        let acts = [true, true, settings.enabled];
        for ((bit, on), acts) in bits.into_iter().zip(pressed).zip(acts) {
            if on && acts {
                self.hotkey_presses |= bit;
            }
        }
        if pressed[0] {
            status::count_record_press();
        }
        if pressed[1] {
            device::toggle_kill();
        }
        pressed[2]
    }

    /// The separate pedal device, if enabled: its axes replace the wheel's pedals.
    fn read_pedal_device(&mut self, env: &SdkEnv, settings: &Settings) {
        let had_pedals = self.pedals.state.is_some();
        self.pedals.update(env, self.window, settings);
        if self.pedals.state.is_some() != had_pedals {
            // Another device: its axes report afresh.
            self.pedal_seen = [false; 3];
        }
    }

    /// The wheel's mapping: its profile with the settings' overrides, and the steering range
    /// in effect (with the VR cabin-wheel lock match when VR stereo is active on a car).
    fn mapping(&self, settings: &Settings, steer_range_deg: f32) -> Mapping {
        let mut map = Mapping::resolve(
            self.device
                .device
                .as_ref()
                .map_or(&profile::GENERIC, |(_, p)| p),
            settings,
            self.pedals.state.is_some(),
        );
        map.steer_range = (steer_range_deg / map.rotation_deg).clamp(0.05, 1.0);
        let text = match &self.device.device {
            Some((i, _)) => format!("{} ({:04X}:{:04X}), {}", i.name, i.vid, i.pid, map.text()),
            None => "no wheel".into(),
        };
        status::set_wheel(text, map.rotation_deg);
        map
    }

    /// Toggle buttons, on each press while focused (`input` is `None` otherwise): force
    /// feedback (the kill switch, like its key) and the manual gearbox (the gearbox.manual
    /// setting, which the CET mod follows), which its key also toggles.
    fn toggles(
        &mut self,
        env: &SdkEnv,
        settings: &Settings,
        map: &Mapping,
        input: Option<&State>,
        gearbox_key: bool,
    ) {
        let held = |b: Option<usize>| {
            input
                .and_then(|s| b.and_then(|b| s.buttons.get(b)))
                .is_some_and(|&h| h)
        };
        let toggles = (held(map.ffb_toggle_button), held(map.gearbox_toggle_button));
        if settings.enabled {
            if toggles.0 && !self.toggles_held.0 {
                device::toggle_kill();
            }
            let button = toggles.1 && !self.toggles_held.1;
            if button || gearbox_key {
                let on = !settings.gearbox_manual;
                settings::apply(&format!("gearbox.manual={}", u8::from(on)));
                info!(
                    env,
                    "manual gearbox {} ({})",
                    if on { "on" } else { "off" },
                    if button { "wheel button" } else { "key" }
                );
            }
        }
        self.toggles_held = toggles;
    }

    /// Whether the game is paused for the FFB gate: photo mode, a hub menu, slowed time or a VR
    /// menu. Logs the pause signals when they change. The time system's state is logged but
    /// doesn't close the gate (it reads true while driving).
    fn pause_signals(&mut self, env: &SdkEnv, vr: &vr::VrState) -> bool {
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
        photo_mode == Some(true) || menu == Some(true) || slowed || vr.menu_open
    }

    /// The car's physics from memory (`game/wheel_phys.rs`): the CSV values and the chassis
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
        // Whether or not the wheel is injected (`general.enabled`): startup_tweaks.lua puts every car on the linear turn branch,
        // whose speed taper (`c0(speed)`) only this patch removes. Not while
        // autodrive steers (its inputs are tuned for the tapered lock), and not while VR
        // Port's own road curve is live (it writes maxWheelTurnDeg too).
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
    /// thread's latest result for the CSV.
    fn ffb(&mut self, t: &Tick, paused: bool) -> (ffb::Output, ffb::Conditions) {
        let (settings, map) = (&t.settings, &t.map);
        let chassis = game::wheel_phys::chassis();
        let conditions = ffb::Conditions {
            // Some categories are off on a motorcycle (ffb::Category::BIKE_OFF).
            enabled: ffb::Category::for_vehicle(settings.ffb_enabled(), t.bike),
            gain: settings.ffb_gain,
            min_force: settings.ffb_min_force,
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
            feel: ffb::Feel {
                brake: settings.ffb_brake_feel,
                load: settings.ffb_load_feel,
                heave: settings.ffb_heave_feel,
                flat: settings.ffb_flat_feel,
                grind: settings.ffb_grind_feel,
                road: settings.ffb_road_feel,
                texture: settings.ffb_texture_feel,
                counter: settings.ffb_counter_feel,
                torque_steer: settings.ffb_torque_steer_feel,
                water: settings.ffb_water_feel,
            },
            // The engine's front wheel angles; else, in direct mode, the commanded angle:
            // steer_command(wheel) as TurnX, applied as that fraction of the car's full lock.
            road_wheel: match (chassis, t.mode, &t.input, car::max_wheel_turn()) {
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
            flat_tires: hud::flat_tires(),
            // Autodrive turns the front tires: the rim follows them (`ffb::Target::follow`).
            follow: match (
                hud::autodrive() == Some(true) && t.mode == InputMode::Direct,
                chassis,
                car::max_wheel_turn(),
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
            stall_shudder: self.gearbox.shudder
                || self.grind_until.is_some_and(|t| Instant::now() < t),
            in_water: car::in_water(),
            // Last tick's ABS state (it runs after the FFB).
            abs_pulse: if self.abs_active {
                settings.abs_vibration
            } else {
                0.0
            },
            // The gear: the one the manual gearbox wrote last tick, else the
            // blackboard's (the blackboard only follows our writes while the automatic is
            // blocked). The RPM from the blackboard. Both via CET, when fresh.
            gear: self.gear_written.or(t
                .refs
                .map(|(gear, _)| gear)
                .filter(|g| g.is_finite())
                .map(|g| g as i32)),
            rpm_fraction: t.refs.and_then(|(_, rpm)| car::engine_fraction(rpm)),
            engine_buzz: settings.ffb_engine_buzz,
            shift_kick: settings.ffb_shift_kick,
            centering: settings.ffb_centering,
            centering_damper: settings.ffb_centering_damper,
            // Steering weight by the car's mass (from memory); not on motorcycles.
            mass_weight: chassis.filter(|ch| !ch.two_wheels).map_or(1.0, |ch| {
                ffb::mass_weight(ch.mass, settings.ffb_mass_weight)
            }),
            tire_window: ffb::car_window(
                (settings.ffb_tire_peak_deg, settings.ffb_tire_fade_deg),
                car::tire_scales().0.filter(|_| settings.ffb_tire_per_car),
            ),
        };
        for name in ffb::unknown_surfaces(&conditions.surfaces, conditions.chassis.as_ref()) {
            triage::report("surface", name, || {
                format!(
                    "unknown surface material: road texture uses {}; give it a value in ffb::road::SURFACES",
                    ffb::SURFACE_UNKNOWN
                )
            });
        }
        let (mut out, target) = self.ffb.effects(0.0, &conditions);
        device::publish(device::Frame {
            target,
            force_sign: map.force_sign,
            steer_axis: map.steer_axis,
            rate: settings.ffb_device_rate,
            debug: settings.debug,
            vr_focused: t.vr_focused,
            ffb_on: settings.ffb_on,
        });
        if let Some(shaped) = &self.device.shaped {
            out.apply(shaped);
        }
        telemetry::set_ffb_values(&out);
        (out, conditions)
    }

    /// The wheel's buttons and D-pad, and the external handbrake lever, as pad buttons
    /// (`input/pad_buttons.rs`), while focused. The paddles shift gears with the manual gearbox
    /// (unless it's set to the H-shifter only), and are the bumpers otherwise and in menus. With the pad
    /// buttons off, only the handbrake still goes through. Returns the pad buttons.
    fn pad_buttons(&mut self, env: &SdkEnv, t: &Tick) -> u16 {
        let (settings, map) = (&t.settings, &t.map);
        let lever = self.lever.update(env, self.window, settings);
        let pad = match &t.input {
            Some(state) if t.focused && settings.enabled => input::pad_buttons::from_wheel(
                state,
                &input::pad_buttons::PadMap {
                    pass: if settings.pad_buttons {
                        map.pad_buttons
                    } else {
                        &[]
                    },
                    dpad: settings.pad_buttons,
                    handbrake: map.handbrake_button,
                    bumpers: (settings.pad_buttons && (!t.paddle_shift || t.paused))
                        .then_some((map.upshift_button, map.downshift_button)),
                },
                lever,
            ),
            _ => 0,
        };
        if t.input.is_some() && settings.enabled {
            input::xinput::publish_buttons(pad);
        } else {
            input::xinput::deactivate_buttons();
        }
        self.handbrake = game::player_vehicle::driving() && pad & pad::HANDBRAKE != 0;
        pad
    }

    /// Manual gearbox: the H-shifter's or the paddles' gear into the transmission, while
    /// focused.
    fn gearbox(&mut self, t: &Tick) {
        let (settings, map) = (&t.settings, &t.map);
        if self.paddles_for != (t.vehicle, t.paddle_shift) {
            self.paddles_for = (t.vehicle, t.paddle_shift);
            self.paddles = gearbox::Sequential::default();
            self.high_gears = gearbox::HighGears::default();
            self.high_last = (0, Instant::now(), 0);
            // Switched on while driving: go on from the game's gear, not from neutral.
            if t.paddle_shift
                && t.speed > ADOPT_GEAR_SPEED
                && let Some((gear, _)) = t.refs
                && (1.0..=32.0).contains(&gear)
            {
                self.paddles
                    .adopt(dryverpunk_core::input::Gear::Forward(gear as u8));
            }
        }
        let gear_count = car::gear_count();
        let forward = if gear_count > 0 { gear_count } else { 6 };
        let now = Instant::now();
        // The last gear for the high gears: one that really engaged and stayed in, so a gear
        // brushed or refused on the way through the gate doesn't count.
        let engaged_forward = self.gearbox.last_forward;
        if engaged_forward != self.high_last.0 {
            self.high_last.0 = engaged_forward;
            self.high_last.1 = now;
        } else if now.saturating_duration_since(self.high_last.1) >= gearbox::HIGH_GEAR_SETTLE {
            self.high_last.2 = engaged_forward;
        }
        let high_last = if self.high_last.2 >= 1 {
            self.high_last.2
        } else {
            self.gearbox.last_gear()
        };
        // Clutch to shift: the lever moved into a gear without the clutch pedal. A press from
        // `CLUTCH_BEFORE` before the lever arrives counts (a quick dip); a press after it lets
        // the gear in, and within `CLUTCH_AFTER` without the buzz (foot and hand together).
        // Neutral or a paddle ends it too. A menu (no car for a while) doesn't.
        const CLUTCH_BEFORE: Duration = Duration::from_millis(400);
        const CLUTCH_AFTER: Duration = Duration::from_millis(200);
        if t.vehicle != 0 && t.vehicle != self.block_vehicle {
            self.block_vehicle = t.vehicle;
            self.h_lever = None;
            self.clutch_block = false;
            self.grind_at = None;
        }
        const CLUTCH_SLACK: f32 = 0.08;
        const LEVER_SETTLE: Duration = Duration::from_millis(40);
        let clutch_raw = pedal(2);
        if clutch_raw >= settings.clutch_bite {
            self.clutch_down = true;
        } else if clutch_raw.is_nan() || clutch_raw < settings.clutch_bite - CLUTCH_SLACK {
            self.clutch_down = false;
        }
        let clutch_pedal = self.clutch_down;
        let lever = t.input.as_ref().map(|s| {
            let raw = map.gear(s);
            if self.lever_raw.is_none_or(|(g, _)| g != raw) {
                self.lever_raw = Some((raw, now));
            }
            let settled = self
                .lever_raw
                .is_some_and(|(_, since)| now.saturating_duration_since(since) >= LEVER_SETTLE);
            if settled || self.lever_held.is_none() {
                self.lever_held = Some(raw);
            }
            self.lever_held.unwrap_or(raw)
        });
        if clutch_pedal {
            self.clutch_at = Some(now);
        }
        let clutch_ago = self.clutch_at.map(|t| now.saturating_duration_since(t));
        self.gearbox.clutch_seen = (pedal(2), clutch_ago);
        if let (Some(s), Some(lever)) = (t.input.as_ref(), lever) {
            let held = |b: Option<usize>| b.and_then(|b| s.buttons.get(b)).is_some_and(|&h| h);
            let paddle = t.paddle_shift && (held(map.upshift_button) || held(map.downshift_button));
            let moved = self.h_lever.is_some_and(|l| l != lever);
            self.h_lever = Some(lever);
            let in_gear = !matches!(lever, dryverpunk_core::input::Gear::Neutral);
            let cleared = if !settings.clutch_to_shift || settings.shift_mode == 1 {
                Some("the setting")
            } else if clutch_pedal {
                Some("the clutch")
            } else if !in_gear {
                Some("neutral")
            } else if paddle {
                Some("a paddle")
            } else {
                None
            };
            if let Some(by) = cleared {
                if self.clutch_block {
                    self.gearbox.block_cleared = by;
                }
                self.clutch_block = false;
                self.grind_at = None;
            } else if moved && t.manual && clutch_ago.is_none_or(|ago| ago > CLUTCH_BEFORE) {
                self.clutch_block = true;
                self.grind_at = Some(now + CLUTCH_AFTER);
            }
            if self.clutch_block && self.grind_at.is_some_and(|at| now >= at) {
                self.grind_at = None;
                self.grind_until = Some(now + Duration::from_millis(350));
            }
        }
        let max_rpms: Vec<f32> = (1..=forward)
            .map(|g| car::gear_max_rpm(g).unwrap_or(f32::NAN))
            .collect();
        // Borrowed (no copy each tick) and released right after the gearbox update.
        let min_speeds = car::GEAR_MIN_SPEEDS
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let max_speeds = car::GEAR_MAX_SPEEDS
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let speeds = gearbox::GearSpeeds {
            min: &min_speeds,
            max: &max_speeds,
            stall_share: if settings.strict_clutch {
                1.0
            } else {
                settings.stall_share
            },
        };
        let shifter = t.input.as_ref().map(|s| {
            // Past six forward gears, a lever position can stand for the gear six higher
            // (gearbox::HighGears).
            let mut h_gear = || {
                self.high_gears.update(
                    lever.unwrap_or_else(|| map.gear(s)),
                    forward,
                    high_last,
                    t.speed,
                    &speeds,
                )
            };
            if !t.paddle_shift {
                return h_gear();
            }
            let held = |b: Option<usize>| b.and_then(|b| s.buttons.get(b)).is_some_and(|&h| h);
            let (up, down) = (held(map.upshift_button), held(map.downshift_button));
            if t.paused {
                return self.paddles.hold(up, down);
            }
            // A downshift that would over-rev waits until the car is slow enough for it.
            let down = down
                && !(settings.over_rev_guard
                    && matches!(self.paddles.gear(), dryverpunk_core::input::Gear::Forward(n)
                        if gearbox::over_revs(i32::from(n) - 1, t.speed, &max_speeds, forward, true)));
            let h = (settings.shift_mode == 2).then(&mut h_gear);
            self.paddles.update(
                up, down, // "both": the H-shifter's moves set the gear too.
                h, forward, t.speed, now,
            )
        });
        // A gear that isn't in yet and would over-rev stays out (one already in is kept).
        let over_rev = settings.over_rev_guard
            && match shifter {
                Some(dryverpunk_core::input::Gear::Forward(n)) => {
                    let gear = i32::from(n).min(forward);
                    self.gear_written != Some(gear)
                        && gearbox::over_revs(
                            gear,
                            t.speed,
                            &max_speeds,
                            forward,
                            gear < self.gearbox.last_forward,
                        )
                }
                _ => false,
            };
        if let Some(c) = self.high_gears.take_choice() {
            self.high_choice = Some(c);
            self.gearbox.high_choice = Some(c);
        }
        self.gear_written = self.gearbox.update(
            t.manual && t.focused,
            t.vehicle,
            &gearbox::Inputs {
                shifter,
                shift_dip: t.paddle_shift
                    && self.paddles.dip(
                        now,
                        Duration::from_millis(u64::try_from(settings.paddle_dip_ms).unwrap_or(0)),
                    ),
                // Pressed or not (`clutch_down`); the gearbox only compares it with the bite.
                clutch: if clutch_pedal { 1.0 } else { 0.0 },
                brake: pedal(1),
                throttle: pedal(0),
                handbrake: self.handbrake,
                speed: t.speed,
                forward_gears: (gear_count > 0).then_some(gear_count),
                min_speeds: &min_speeds,
                strict_clutch: settings.strict_clutch,
                clutch_bite: settings.clutch_bite,
                stall_share: settings.stall_share,
                over_rev,
                no_clutch: self.clutch_block,
            },
            settings
                .rev_match
                .then(|| game::transmission::Revs {
                    rpm: t.refs.map_or(f32::NAN, |(_, rpm)| rpm),
                    max_speeds: &max_speeds,
                    max_rpms: &max_rpms,
                    range: car::rpm_range(),
                    settle: Duration::from_millis(
                        u64::try_from(settings.rev_match_ms).unwrap_or(0),
                    ),
                    free_rev: settings.free_rev,
                })
                .as_ref(),
        );
    }

    /// The HUD widgets (hud.reds).
    fn hud(&self, t: &Tick, conditions: &ffb::Conditions) {
        let (settings, map) = (&t.settings, &t.map);
        let flag = |b: bool| if b { 1.0 } else { 0.0 };
        let opt = |v: Option<f32>| v.unwrap_or(f32::NAN);
        Hud::Driving.set(flag(conditions.driving));
        Hud::Gear.set(opt(self
            .gearbox
            .selected_gear
            .or(self.gear_written)
            .or(conditions.gear)
            .map(|g| g as f32)));
        Hud::Manual.set(flag(car::manual_gearbox()));
        Hud::Stalled.set(flag(self.gearbox.stalled));
        Hud::RpmFraction.set(opt(conditions.rpm_fraction));
        Hud::Rpm.set(opt(t.refs.map(|(_, rpm)| rpm)));
        let position = t.input.as_ref().map(|s| map.steer(s));
        Hud::RimDeg.set(opt(position.map(|p| p * map.rotation_deg / 2.0)));
        Hud::RotationDeg.set(map.rotation_deg);
        Hud::SteerRangeDeg.set(t.steer_range_deg);
        Hud::RoadWheelDeg.set(opt(conditions.road_wheel.map(f32::to_degrees)));
        Hud::FullLockDeg.set(opt(car::max_wheel_turn()));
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
        let paddle = |b: Option<usize>| {
            opt(t
                .input
                .as_ref()
                .map(|s| flag(b.and_then(|b| s.buttons.get(b)).is_some_and(|&h| h))))
        };
        Hud::UpshiftPaddle.set(paddle(map.upshift_button));
        Hud::DownshiftPaddle.set(paddle(map.downshift_button));
        input::xinput::set_pass_rumble(settings.game_rumble);
        let (rumble_left, rumble_right, _) = input::xinput::rumble();
        Hud::Autodrive.set(hud::autodrive().map_or(f32::NAN, flag));
        Hud::FollowDeg.set(opt(conditions.follow.map(|p| p * map.rotation_deg / 2.0)));
        Hud::FlatTires.set(f32::from(hud::flat_tires()));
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
        let gear_max_rpm = conditions.gear.and_then(car::gear_max_rpm);
        rev_lights::update(
            t.settings.rev_lights_experimental,
            t.refs
                .and_then(|(_, rpm)| car::engine_shift_fraction(rpm, gear_max_rpm))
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
        let dump_on = t.settings.debug && t.settings.debug_telemetry_dump;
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
        let (rpm_idle, rpm_max) = car::rpm_range();
        let rpm = if active && !self.gearbox.stalled {
            t.refs.map_or(0.0, |(_, r)| r)
        } else {
            0.0
        };
        let gear = self
            .gearbox
            .selected_gear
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
            gear_count: car::gear_count(),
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
            self.actions_latch |=
                natives::input::take_game_actions() | std::mem::take(&mut self.hotkey_presses);
            (game_input, self.actions_latch)
        } else {
            natives::input::clear();
            self.hotkey_presses = 0;
            self.actions_latch = 0;
            (None, 0)
        };
        let (game_accelerate, game_decelerate, game_turn) = game_input.unwrap_or_default();
        let (wheel_buttons, wheel_axes, wheel_pov, shifter_gear) = match &t.input {
            Some(state) => {
                let sg = if t.map.shifter.is_none() {
                    -2
                } else {
                    match t.map.gear(state) {
                        Gear::Reverse => 0,
                        Gear::Neutral => -1,
                        Gear::Forward(n) => n as i8,
                    }
                };
                (
                    telemetry_export::dump_format::pack_buttons(&state.buttons),
                    telemetry_export::dump_format::pack_axes(&state.axes),
                    (state.pov & 0xFFFF) as u16,
                    sg,
                )
            }
            None => ([0; 4], [0; 8], 0xFFFF, -2),
        };
        let ext_pedal_axes = match &self.pedals.state {
            Some(ps) => {
                let clamp_axis = |idx: usize| {
                    ps.axes[idx.min(7)].clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
                };
                [
                    clamp_axis(t.map.throttle_axis),
                    clamp_axis(t.map.brake_axis),
                    t.map.clutch_axis.map_or(0, clamp_axis),
                ]
            }
            None => [0; 3],
        };
        let (xinput_real_pad, xinput_pad) = input::xinput::real_state();
        let (xinput_rumble_l, xinput_rumble_r) = input::xinput::rumble_raw();

        let frame = telemetry_export::DumpFrame {
            sample,
            window_focused: t.window_focused,
            input_captured,
            game_input_valid: game_input.is_some(),
            ffb_clipped: ffb_out.clipped,
            xinput_real_pad,
            ext_handbrake_active: self.lever.is_on(),
            ffb_gate: ffb_out.gate as u8,
            shifter_gear,
            ffb_fade: ffb_out.fade,
            ffb_force: ffb_out.force,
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
            ffb_cues: ffb_out.cue_levels,
            wheel_buttons,
            wheel_axes,
            wheel_pov,
            pad_buttons: pad,
            xinput_buttons: xinput_pad.buttons,
            xinput_lt: xinput_pad.left_trigger,
            xinput_rt: xinput_pad.right_trigger,
            xinput_lx: xinput_pad.thumb_lx,
            xinput_ly: xinput_pad.thumb_ly,
            xinput_rx: xinput_pad.thumb_rx,
            xinput_ry: xinput_pad.thumb_ry,
            xinput_rumble_l,
            xinput_rumble_r,
            ext_pedal_axes,
            game_accelerate,
            game_decelerate,
            game_turn,
            game_actions,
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
            |started_unix| {
                let (gear_min_speeds_mps, gear_max_speeds_mps, gear_max_rpms) = car::gear_tables();
                let devices = env_scan::devices().iter().map(device_summary).collect();
                let wheel = self.device.device.as_ref().map(|(d, _)| device_summary(d));
                let mapping = Some(telemetry_export::MappingSummary {
                    profile: t.map.profile.to_string(),
                    verified: t.map.verified,
                    rotation_deg: t.map.rotation_deg,
                    steer_range: t.map.steer_range,
                    steer_axis: t.map.steer_axis,
                    throttle_axis: t.map.throttle_axis,
                    brake_axis: t.map.brake_axis,
                    clutch_axis: t.map.clutch_axis,
                    pedals_released_at_max: t.map.pedals_released_at_max,
                    clutch_as_brake: t.map.clutch_as_brake,
                    separate_pedals: t.map.separate_pedals,
                    force_sign: t.map.force_sign,
                    shifter_reverse_button: t.map.shifter.map(|s| s.reverse),
                    shifter_first_gear_button: t.map.shifter.map(|s| s.first_gear),
                    handbrake_button: t.map.handbrake_button,
                    upshift_button: t.map.upshift_button,
                    downshift_button: t.map.downshift_button,
                    ffb_toggle_button: t.map.ffb_toggle_button,
                    gearbox_toggle_button: t.map.gearbox_toggle_button,
                });
                let hardware = telemetry_export::HardwareInfo {
                    wheel,
                    mapping,
                    separate_pedals: self.pedals.device_info().map(device_summary),
                    external_handbrake: self.lever.device_info().map(device_summary),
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
                    gear_count: car::gear_count(),
                    max_wheel_turn_deg: car::max_wheel_turn(),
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
        if self.recorder.frames_taken() != frames_taken {
            self.actions_latch = 0;
        }
    }

    /// Stop capturing the game's input for dumps: the settle delay starts over and every
    /// latched action or hotkey is dropped.
    fn close_input_capture(&mut self, now: Instant) {
        self.input_gate.allow(false, now);
        natives::input::clear();
        self.hotkey_presses = 0;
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
        let shifter = t.input.as_ref().map_or(f32::NAN, |s| match t.map.gear(s) {
            Gear::Reverse => 0.0,
            Gear::Neutral => -1.0,
            Gear::Forward(n) => f32::from(n),
        });
        let steer = t.input.as_ref().map_or(f32::NAN, |s| t.map.steer(s));
        let (ref_gear, ref_rpm) = car::last_refs();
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
        let now = Instant::now();
        let abs_dt = self
            .abs_at
            .replace(now)
            .map_or(0.0, |at| now.saturating_duration_since(at).as_secs_f32());
        self.abs_active = false;
        let injected = t.pedals.map(|mut values| {
            // The owner's optional brake module: full braking before the pedal's hard stop,
            // and ABS from the wheels' own speeds.
            values.brake = dryverpunk_core::abs::brake_travel(values.brake, settings.brake_full_at);
            if settings.abs_enabled && !self.gearbox.reverse {
                let chassis = game::wheel_phys::chassis();
                let out = self.abs.update(
                    &dryverpunk_core::abs::Inputs {
                        brake: values.brake,
                        throttle: values.throttle,
                        handbrake: self.handbrake,
                        speed: t.speed,
                        on_ground: chassis.is_some_and(|ch| !ch.airborne()),
                        slip: chassis.as_ref().and_then(dryverpunk_core::abs::axle_slip),
                        threshold: settings.abs_slip,
                    },
                    abs_dt,
                );
                values.brake = out.brake;
                self.abs_active = out.active;
                if out.event.is_some() {
                    self.abs_event = out.event;
                }
            }
            // Manual gearbox: a stalled engine gives no power, and the pedals go to the game
            // inputs that drive and brake in the car's direction (`gearbox::route_pedals`).
            if self.gearbox.stalled {
                values.throttle = 0.0;
            }
            // Rev matching: cut, then back over a moment.
            values.throttle *= self.gearbox.throttle_scale;
            telemetry::set_throttle(values.throttle, self.gearbox.cut_throttle);
            if self.gearbox.active {
                (values.throttle, values.brake) = gearbox::route_pedals(
                    values.throttle,
                    values.brake,
                    self.gearbox.reverse,
                    t.speed,
                );
            }
            values
        });
        if injected.is_none() {
            telemetry::set_throttle(f32::NAN, false);
        }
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

    /// The overlay's status text, and once a second the tick line in the log.
    fn report(&mut self, env: &SdkEnv, t: &Tick, ffb_out: &ffb::Output, pad: u16) {
        let (settings, map, focused) = (&t.settings, &t.map, t.focused);
        if let Some(event) = self.abs_event.take()
            && settings.drive_log
        {
            use dryverpunk_core::abs::Event;
            match event {
                Event::Release {
                    front,
                    rear,
                    slip,
                    brake,
                    speed,
                } => info!(
                    env,
                    "abs: {} close to locking (slip front {:.2} rear {:.2}) at brake {brake:.2}, v {speed:.1} m/s -> brake released",
                    match (front, rear) {
                        (true, true) => "both axles",
                        (true, false) => "front",
                        _ => "rear",
                    },
                    slip[0],
                    slip[1]
                ),
                Event::Reapply {
                    after,
                    timed_out,
                    brake,
                } => info!(
                    env,
                    "abs: brake back at {brake:.2} after {:.0} ms ({})",
                    after * 1000.0,
                    if timed_out {
                        "the wheel still slow: timed out"
                    } else {
                        "the wheel turns again"
                    }
                ),
            }
        }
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
        // Short: the per-effect values are in the CSV, the wheel, pedals and car values in the
        // export telemetry window, and the raw axes and buttons in the log.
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
        text += &format!(
            "\ninput {}{path}  |  pad {}  |  handbrake {}  lever {}  |  pedals {}",
            t.mode.name(),
            pad::text(pad),
            if self.handbrake { "ON" } else { "off" },
            self.lever.text(settings),
            self.pedals.text(settings),
        );
        text += &format!("\nxinput {}", input::xinput::status());
        text += &format!("\ngearbox {}", self.gearbox.status);
        let telemetry_status = match t.settings.telemetry_config() {
            Ok(cfg) => self.exporter.status_line(cfg),
            Err(err) => format!("bad target ({err})"),
        };
        text += &format!("\ntelemetry {telemetry_status}");
        if let Some(dump_status) = self.recorder.status_line() {
            text += &format!("  |  dump {dump_status}");
        }
        if let Some(state) = &t.input {
            if report {
                let (rumble_left, rumble_right, rumble_calls) = input::xinput::rumble();
                info!(
                    env,
                    "tick {} ({:.0}/s, device {:.0}/s busy {:.1}% write max {:.2} ms) rumble={:.2}/{:.2} ({} calls, {}) focused={focused} gate={} force={force:+.2} gear={} dpad={} axes=[{}] buttons=[{}]",
                    self.ticks,
                    self.rate,
                    self.device.rate,
                    self.device.busy * 100.0,
                    self.device.write_max_ms,
                    rumble_left,
                    rumble_right,
                    rumble_calls,
                    if settings.game_rumble {
                        "passed"
                    } else {
                        "dropped"
                    },
                    ffb_out.gate.name(),
                    map.gear(state),
                    state.dpad(),
                    axes_text(state),
                    buttons_text(state)
                );
            }
        } else if report {
            info!(
                env,
                "tick {} ({:.0}/s) focused={focused}, no wheel", self.ticks, self.rate
            );
        }
        if let Some(message) = &self.last_error {
            text += &format!("\nlast error: {message}");
        }
        set_status(text);
    }
}

fn axes_text(state: &State) -> String {
    let axes: Vec<String> = state
        .axes
        .iter()
        .map(|a| format!("{:+.2}", *a as f32 / AXIS_MAX as f32))
        .collect();
    axes.join(" ")
}

fn buttons_text(state: &State) -> String {
    let buttons: Vec<String> = state.pressed().map(|b| b.to_string()).collect();
    buttons.join(",")
}

/// Log a closed `.drvp` capture: saved, or cut short by a write error.
fn log_dump(env: &SdkEnv, done: &telemetry_export::FinishedDump) {
    match &done.error {
        None => info!(
            env,
            "telemetry dump saved ({} pkts, {} bytes): {}",
            done.packets,
            done.bytes,
            done.path.display()
        ),
        Some(err) => warn!(
            env,
            "telemetry dump stopped by an error after {} pkts ({}): {}",
            done.packets,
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
