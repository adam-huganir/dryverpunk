//! The device thread (docs/design/ffb/model.md#update-rate): owns the wheel and ticks at its own
//! rate (setting `ffb.device_rate`: 250, 500 or 1000 per second), not the game's frame rate. Each device tick it reads the wheel, shapes
//! the latest game frame's force target against the position just read (`ffb::Shaper`: the
//! gate, fade-in, slew limit, gain and soft lock), and sends the force and the device effects.
//!
//! The game-frame tick (`tick/`) reads the game, computes the effects (`ffb::Ffb::effects`),
//! publishes them here ([`publish`]) and takes the wheel's latest state from here
//! ([`snapshot`]) for steering, pedals, buttons and the overlay.
//!
//! While a `.drvp` recording is open, the thread records each tick to it (`record.rs`).
//!
//! Only this thread touches the DirectInput device: it opens it (with the game's window, for
//! exclusive access) and drops it when stopped, which stops every effect. If the game loop
//! stops or hangs, the frame target goes stale and the gate closes within `ffb::WATCHDOG`.

pub mod record;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::log::{error, info, warn};
use dryverpunk_core::directinput::{Condition, DeviceInfo, Wheel};
use dryverpunk_core::ffb::{CueLevels, Curve, Gate, Shaped, Shaper, Target};
use dryverpunk_core::input::{AXIS_MAX, State};
use dryverpunk_core::profile::{RevLights, WheelProfile};
use red4ext_rs::PluginOps;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::Dryverpunk;
use crate::input::latch::Latch;
use crate::rev_lights;

/// Device ticks per second for each `ffb.device_rate` choice. The game frame runs at 30–80/s.
const RATES: [u32; 3] = [250, 500, 1000];
/// Until the first game frame says otherwise.
const DEFAULT_RATE: u32 = 500;
const RETRY_OPEN_EVERY: Duration = Duration::from_secs(5);
const REPORT_EVERY: Duration = Duration::from_secs(1);
/// How long [`stop`] waits for the thread to drop the wheel.
const STOP_WAIT: Duration = Duration::from_millis(500);

/// What the game-frame tick hands the device thread.
#[derive(Clone, Copy)]
pub struct Frame {
    pub target: Target,
    /// Every vibration cue's level this frame, with and without its switch: only for
    /// recordings (`record.rs`), which see each game frame here even when the `frame` stream
    /// skips some.
    pub cue_levels: CueLevels,
    pub cue_raw: CueLevels,
    /// The profile's force sign, possibly flipped by a setting.
    pub force_sign: f32,
    /// Index in `State::axes` of the steering axis, for the soft lock.
    pub steer_axis: usize,
    /// 1 if the steering axis rises turning right, -1 if it falls.
    pub steer_sign: f32,
    /// The `ffb.device_rate` choice.
    pub rate: i32,
    /// VR headset session is active and `vr.allow_unfocused` is enabled, so the FFB gate
    /// stays open even if the desktop mirror window loses focus.
    pub vr_focused: bool,
    /// Force feedback is on (`ffb.enabled`); off works like the kill switch.
    pub ffb_on: bool,
}

/// Device ticks per second for an `ffb.device_rate` choice.
fn rate_hz(choice: i32) -> u32 {
    usize::try_from(choice)
        .ok()
        .and_then(|i| RATES.get(i).copied())
        .unwrap_or(DEFAULT_RATE)
}

/// What the device thread hands back: the wheel and its latest state.
#[derive(Clone)]
pub struct Snapshot {
    pub device: Option<(DeviceInfo, &'static WheelProfile)>,
    pub input: Option<State>,
    pub shaped: Option<Shaped>,
    /// Device ticks per second, over the last second.
    pub rate: f32,
    /// Over the last second: the share of the time the thread spent working (reading the
    /// wheel, shaping, sending), and the longest send to the wheel, ms.
    pub busy: f32,
    pub write_max_ms: f32,
    /// The current error (opening, reading or force feedback), cleared once it works again.
    pub error: Option<String>,
}

const EMPTY: Snapshot = Snapshot {
    device: None,
    input: None,
    shaped: None,
    rate: 0.0,
    busy: 0.0,
    write_max_ms: 0.0,
    error: None,
};

struct Shared {
    frame: Option<Frame>,
    snapshot: Snapshot,
    /// The wheel's buttons read down since the game tick last took a snapshot.
    latched: Latch,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared {
    frame: None,
    snapshot: EMPTY,
    latched: Latch::ZERO,
});
/// The thread should keep running.
static RUN: AtomicBool = AtomicBool::new(false);
/// The thread is running (it clears this once the wheel is dropped).
static ALIVE: AtomicBool = AtomicBool::new(false);
/// The FFB kill switch (its key, Pause, or the FFB on/off bind).
static KILLED: AtomicBool = AtomicBool::new(false);

fn shared() -> std::sync::MutexGuard<'static, Shared> {
    SHARED.lock().unwrap_or_else(|e| e.into_inner())
}

/// Start the thread for the game's `window`, unless it's running.
pub fn start(window: HWND) {
    if ALIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    RUN.store(true, Ordering::SeqCst);
    // HWND isn't Send; the handle is only a number.
    let handle = window.0 as isize;
    let spawned = thread::Builder::new()
        .name("dryverpunk device".into())
        .spawn(move || {
            run(HWND(handle as *mut _));
            ALIVE.store(false, Ordering::SeqCst);
        });
    if let Err(e) = spawned {
        ALIVE.store(false, Ordering::SeqCst);
        error!(Dryverpunk::env(), "could not start the device thread: {e}");
    }
}

/// Stop the thread and wait (up to [`STOP_WAIT`]) for it to drop the wheel, which stops every
/// effect.
pub fn stop() {
    RUN.store(false, Ordering::SeqCst);
    let deadline = Instant::now() + STOP_WAIT;
    while ALIVE.load(Ordering::SeqCst) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(1));
    }
    let mut shared = shared();
    shared.frame = None;
    shared.snapshot = EMPTY;
    shared.latched = Latch::ZERO;
}

/// Hand over this game frame's force target.
pub fn publish(frame: Frame) {
    shared().frame = Some(frame);
}

/// The wheel and its latest state, with every button pressed since the last snapshot held
/// (`input/latch.rs`), so a brief pulse such as a dial click isn't missed.
pub fn snapshot() -> Snapshot {
    let mut shared = shared();
    let mut snapshot = shared.snapshot.clone();
    if let Some(state) = snapshot.input.as_mut() {
        shared.latched.take(state);
    }
    snapshot
}

/// Flips the kill switch. Returns whether force feedback is killed now.
pub fn toggle_kill() -> bool {
    !KILLED.fetch_xor(true, Ordering::Relaxed)
}

/// Clears the kill switch. Returns whether it was set.
pub fn clear_kill() -> bool {
    KILLED.swap(false, Ordering::Relaxed)
}

/// The optional force curve file (`force_curve.lut` in the CET mod's folder), read once at
/// start. With no file, or one that can't be used, the minimum force applies as usual.
fn force_curve(env: &red4ext_rs::SdkEnv) -> Option<Curve> {
    let path = dryverpunk_plumbing::paths::out_dir().join("force_curve.lut");
    if !path.exists() {
        return None;
    }
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) => {
            warn!(
                env,
                "force curve: {} not used ({e}; save it as UTF-8 text)",
                path.display()
            );
            return None;
        }
    };
    // Notepad's UTF-8 files start with a byte order mark.
    match Curve::parse(text.trim_start_matches('\u{feff}')) {
        Ok(curve) => {
            info!(
                env,
                "force curve: using {} in place of the minimum force",
                path.display()
            );
            Some(curve)
        }
        Err(e) => {
            warn!(env, "force curve: {} not used ({e})", path.display());
            None
        }
    }
}

fn run(window: HWND) {
    let env = Dryverpunk::env();
    // SAFETY: the pseudo handle of this thread.
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
    }
    let mut wheel: Option<Wheel> = None;
    let mut last_open: Option<Instant> = None;
    let mut error: Option<String> = None;
    let mut shaper = Shaper::new();
    shaper.set_curve(force_curve(env));
    // Rev lights through the driver (rev_lights.rs): sent here, where the wheel is owned.
    let mut leds = rev_lights::DriverPacer::default();
    let (mut ticks, mut last_report, mut rate) = (0_u32, Instant::now(), 0.0);
    let (mut busy_time, mut write_max, mut busy, mut write_max_ms) =
        (Duration::ZERO, Duration::ZERO, 0.0, 0.0);
    let mut hz = DEFAULT_RATE;
    let mut next = Instant::now();
    let mut last_tick: Option<Instant> = None;

    while RUN.load(Ordering::SeqCst) {
        let now = Instant::now();
        let tick_gap = last_tick.replace(now).map(|t| now - t);
        if wheel.is_none() && last_open.is_none_or(|t| now - t >= RETRY_OPEN_EVERY) {
            last_open = Some(now);
            match Wheel::open(window) {
                Ok(w) => {
                    let i = w.info();
                    info!(
                        env,
                        "opened {} ({:04X}:{:04X}), profile {}, device thread at {hz}/s",
                        i.name,
                        i.vid,
                        i.pid,
                        w.profile().label()
                    );
                    shared().snapshot.device = Some((i.clone(), w.profile()));
                    wheel = Some(w);
                    leds.reset();
                    error = None;
                }
                Err(e) => {
                    let message = format!(
                        "could not open the wheel: {e} (retrying every {}s)",
                        RETRY_OPEN_EVERY.as_secs()
                    );
                    if error.as_ref() != Some(&message) {
                        error!(env, "{message}");
                    }
                    error = Some(message);
                }
            }
        }

        let frame = shared().frame;
        if let Some(f) = &frame {
            let wanted = rate_hz(f.rate);
            if wanted != hz {
                info!(env, "device thread rate {hz}/s -> {wanted}/s");
                hz = wanted;
            }
        }
        let focused =
            unsafe { GetForegroundWindow() } == window || frame.is_some_and(|f| f.vr_focused);
        shaper.set_killed(KILLED.load(Ordering::Relaxed) || frame.is_some_and(|f| !f.ffb_on));
        let mut input = None;
        let mut shaped = Shaped::closed(if wheel.is_some() {
            Gate::NotDriving
        } else {
            Gate::NoWheel
        });
        if let Some(w) = &mut wheel {
            let mut failure = None;
            if let Some(f) = &frame {
                w.set_force_sign(f.force_sign);
            }
            let before = w.reacquires();
            let polled_at = Instant::now();
            match w.poll() {
                Ok(state) => input = Some(state),
                Err(e) => failure = Some(format!("poll failed: {e}")),
            }
            let poll_time = polled_at.elapsed();
            if w.reacquires() != before {
                warn!(
                    env,
                    "lost the wheel to another program and took it back ({} times); effects restarted",
                    w.reacquires()
                );
            }
            let position = frame.as_ref().and_then(|f| {
                input
                    .as_ref()
                    .and_then(|s: &State| s.axes.get(f.steer_axis))
                    .map(|&v| v as f32 / AXIS_MAX as f32 * f.steer_sign)
            });
            if let Some(f) = &frame {
                shaped = shaper.shape(&f.target, position, true, focused, now);
            }
            let mut send = || -> windows::core::Result<()> {
                w.set_force(shaped.force)?;
                w.set_condition(Condition::Spring, shaped.spring)?;
                w.set_condition(Condition::Damper, shaped.damper)?;
                w.set_condition(Condition::Friction, shaped.friction)?;
                w.set_vibration(
                    shaped.vibration,
                    shaped.vibration_hz,
                    shaped.waveform,
                    shaped.first_pull,
                )
            };
            let sent_at = Instant::now();
            if let Err(e) = send() {
                failure = Some(format!("force feedback failed: {e}"));
            }
            let write_time = sent_at.elapsed();
            write_max = write_max.max(write_time);
            if let Some(f) = &frame {
                record::record(
                    now,
                    f,
                    position,
                    &shaped,
                    focused,
                    record::Timing {
                        gap: tick_gap,
                        poll: poll_time,
                        write: write_time,
                        failed: failure.is_some(),
                    },
                );
            }
            if w.profile().rev_lights == RevLights::LogitechEscape
                && let Some(rpm) = leds.due(rev_lights::driver_rpm(), now)
                && let Err(e) = w.play_leds(rpm, rev_lights::START, rev_lights::FULL)
            {
                warn!(
                    env,
                    "rev lights (driver) write failed: {e}; stopped until the setting is turned off and on"
                );
                leds.failed();
            }
            // Logged when it changes, not every tick.
            if failure.is_some() && failure != error {
                error!(env, "{}", failure.as_deref().unwrap_or_default());
            }
            error = failure;
        }

        ticks += 1;
        busy_time += now.elapsed();
        if last_report.elapsed() >= REPORT_EVERY {
            let window = last_report.elapsed().as_secs_f32();
            rate = ticks as f32 / window;
            busy = busy_time.as_secs_f32() / window;
            write_max_ms = write_max.as_secs_f32() * 1000.0;
            (ticks, last_report) = (0, Instant::now());
            (busy_time, write_max) = (Duration::ZERO, Duration::ZERO);
        }
        {
            let mut shared = shared();
            if let Some(state) = &input {
                shared.latched.add(state);
            }
            let s = &mut shared.snapshot;
            s.input = input;
            s.shaped = Some(shaped);
            s.rate = rate;
            s.busy = busy;
            s.write_max_ms = write_max_ms;
            s.error.clone_from(&error);
        }

        next += Duration::from_micros(1_000_000 / u64::from(hz));
        let now = Instant::now();
        if next > now {
            thread::sleep(next - now);
        } else {
            // Behind (a stall): start again from now rather than catching up.
            next = now;
        }
    }
    // Stops and unloads every effect.
    drop(wheel);
    shared().snapshot.device = None;
}
