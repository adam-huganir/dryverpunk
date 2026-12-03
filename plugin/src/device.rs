//! The device thread (docs/design/ffb/model.md#update-rate): owns the wheel and ticks at its own
//! rate (setting `ffb.device_rate`: 250, 500 or 1000 per second), not the game's frame rate. Each device tick it reads the wheel, shapes
//! the latest game frame's force target against the position just read (`ffb::Shaper`: the
//! gate, fade-in, slew limit, gain and soft lock), and sends the force and the device effects.
//!
//! The game-frame tick (lib.rs) reads the game, computes the effects (`ffb::Ffb::effects`),
//! publishes them here ([`publish`]) and takes the wheel's latest state from here
//! ([`snapshot`]) for steering, pedals, buttons and the overlay.
//!
//! Device trace (debug tools on): the last [`TRACE_SECONDS`] of device ticks are kept in
//! memory, and when the rim turns faster than [`TRACE_TRIGGER`] deg/s with the gate open, the
//! trace is saved [`TRACE_AFTER`] later to `device-trace-<unix time>.csv` in the CET mod
//! folder (at most once per [`TRACE_GAP`]). The telemetry CSV only samples once per game
//! frame; this shows every force the thread sent.
//!
//! Only this thread touches the DirectInput device: it opens it (with the game's window, for
//! exclusive access) and drops it when stopped, which stops every effect. If the game loop
//! stops or hangs, the frame target goes stale and the gate closes within `ffb::WATCHDOG`.

use std::collections::VecDeque;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use dryverpunk_core::directinput::{Condition, DeviceInfo, Wheel};
use dryverpunk_core::ffb::{Gate, Shaped, Shaper, Target};
use dryverpunk_core::input::{AXIS_MAX, State};
use dryverpunk_core::profile::WheelProfile;
use red4ext_rs::PluginOps;
use red4ext_rs::log::{error, info, warn};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::Dryverpunk;
use crate::rev_lights;

/// Device ticks per second for each `ffb.device_rate` choice. The game frame runs at 30–80/s.
const RATES: [u32; 3] = [250, 500, 1000];
/// Until the first game frame says otherwise.
const DEFAULT_RATE: u32 = 500;
const RETRY_OPEN_EVERY: Duration = Duration::from_secs(5);
const REPORT_EVERY: Duration = Duration::from_secs(1);
/// Device trace: how much is kept, the rim speed that saves it (deg/s), how long after
/// that it's saved, and the least time between two saves.
const TRACE_SECONDS: u32 = 8;
const TRACE_TRIGGER: f32 = 500.0;
const TRACE_AFTER: Duration = Duration::from_secs(2);
const TRACE_GAP: Duration = Duration::from_secs(30);
/// How long [`stop`] waits for the thread to drop the wheel.
const STOP_WAIT: Duration = Duration::from_millis(500);

/// What the game-frame tick hands the device thread.
#[derive(Clone, Copy)]
pub struct Frame {
    pub target: Target,
    /// The profile's force sign, possibly flipped by a setting.
    pub force_sign: f32,
    /// Index in `State::axes` of the steering axis, for the soft lock.
    pub steer_axis: usize,
    /// The `ffb.device_rate` choice.
    pub rate: i32,
    /// The debug tools are on (`debug.enabled`): keep and save the device trace.
    pub debug: bool,
    /// VR headset session is active and `vr.allow_unfocused` is enabled, so the FFB gate
    /// stays open even if the desktop mirror window loses focus.
    pub vr_focused: bool,
}

/// One device tick, for the trace.
struct Sample {
    t: f32,
    rim: f32,
    rim_speed: f32,
    force: f32,
    requested: f32,
    centering: f32,
    speed_damper: f32,
    align_fade: f32,
    spring: f32,
    damper: f32,
    friction: f32,
    vibration: f32,
    gate: Gate,
    focused: bool,
    frame_age_ms: f32,
}

/// Save `samples` (oldest first) as a CSV, on its own thread so the device ticks go on.
fn save_trace(samples: Vec<Sample>, trigger: f32) {
    thread::spawn(move || {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let path = crate::game::memscan::out_dir().join(format!("device-trace-{stamp}.csv"));
        let write = || -> std::io::Result<()> {
            let mut f = std::io::BufWriter::new(std::fs::File::create(&path)?);
            writeln!(
                f,
                "t,rim deg,rim speed,force,requested,centering,speed damper,align fade,spring,damper,friction,vibration,gate,focused,frame age ms"
            )?;
            for s in &samples {
                writeln!(
                    f,
                    "{:.4},{:.3},{:.1},{:.4},{:.4},{:.4},{:.4},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},{:.1}",
                    s.t,
                    s.rim,
                    s.rim_speed,
                    s.force,
                    s.requested,
                    s.centering,
                    s.speed_damper,
                    s.align_fade,
                    s.spring,
                    s.damper,
                    s.friction,
                    s.vibration,
                    s.gate as i32,
                    u8::from(s.focused),
                    s.frame_age_ms
                )?;
            }
            f.flush()
        };
        let env = Dryverpunk::env();
        match write() {
            Ok(()) => info!(
                env,
                "device trace saved ({} ticks, rim at {trigger:.0} deg/s): {}",
                samples.len(),
                path.display()
            ),
            Err(e) => error!(env, "device trace not saved: {e}"),
        }
    });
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
}

static SHARED: Mutex<Shared> = Mutex::new(Shared {
    frame: None,
    snapshot: EMPTY,
});
/// The thread should keep running.
static RUN: AtomicBool = AtomicBool::new(false);
/// The thread is running (it clears this once the wheel is dropped).
static ALIVE: AtomicBool = AtomicBool::new(false);
/// The FFB kill switch (its key, Pause by default, or the wheel's FFB button).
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
}

/// Hand over this game frame's force target.
pub fn publish(frame: Frame) {
    shared().frame = Some(frame);
}

/// The wheel and its latest state.
pub fn snapshot() -> Snapshot {
    shared().snapshot.clone()
}

pub fn toggle_kill() {
    KILLED.fetch_xor(true, Ordering::Relaxed);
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
    // Rev lights through the driver (rev_lights.rs): sent here, where the wheel is owned.
    let mut leds = rev_lights::DriverPacer::default();
    let (mut ticks, mut last_report, mut rate) = (0_u32, Instant::now(), 0.0);
    let (mut busy_time, mut write_max, mut busy, mut write_max_ms) =
        (Duration::ZERO, Duration::ZERO, 0.0, 0.0);
    let mut hz = DEFAULT_RATE;
    let started = Instant::now();
    let mut trace: VecDeque<Sample> = VecDeque::new();
    // A pending save (when, the rim speed that triggered it) and the last one.
    let (mut save_at, mut last_save): (Option<(Instant, f32)>, Option<Instant>) = (None, None);
    let mut next = Instant::now();

    while RUN.load(Ordering::SeqCst) {
        let now = Instant::now();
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
                        w.profile().name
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
        shaper.set_killed(KILLED.load(Ordering::Relaxed) || !crate::settings::get().ffb_on);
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
            match w.poll() {
                Ok(state) => input = Some(state),
                Err(e) => failure = Some(format!("poll failed: {e}")),
            }
            if w.reacquires() != before {
                warn!(
                    env,
                    "lost the wheel to another program and took it back ({} times); effects restarted",
                    w.reacquires()
                );
            }
            if let Some(f) = &frame {
                let position = input
                    .as_ref()
                    .and_then(|s: &State| s.axes.get(f.steer_axis))
                    .map(|&v| v as f32 / AXIS_MAX as f32);
                shaped = shaper.shape(&f.target, position, true, focused, now);
                if f.debug {
                    trace.push_back(Sample {
                        t: now.duration_since(started).as_secs_f32(),
                        rim: position.map_or(f32::NAN, |p| p * f.target.rotation_deg / 2.0),
                        rim_speed: shaped.rim_speed,
                        force: shaped.force,
                        requested: f.target.requested,
                        centering: shaped.centering,
                        speed_damper: shaped.speed_damper,
                        align_fade: shaped.align_fade,
                        spring: shaped.spring,
                        damper: shaped.damper,
                        friction: shaped.friction,
                        vibration: shaped.vibration,
                        gate: shaped.gate,
                        focused,
                        frame_age_ms: now.saturating_duration_since(f.target.at).as_secs_f32()
                            * 1000.0,
                    });
                    while trace.len() > (TRACE_SECONDS * hz) as usize {
                        trace.pop_front();
                    }
                    let quiet = last_save.is_none_or(|t| now - t >= TRACE_GAP);
                    if save_at.is_none()
                        && quiet
                        && shaped.gate == Gate::Open
                        && shaped.rim_speed.abs() > TRACE_TRIGGER
                    {
                        save_at = Some((now + TRACE_AFTER, shaped.rim_speed));
                    }
                } else {
                    trace.clear();
                }
            }
            if let Some((at, trigger)) = save_at
                && now >= at
            {
                save_trace(trace.drain(..).collect(), trigger);
                (save_at, last_save) = (None, Some(now));
            }
            let mut send = || -> windows::core::Result<()> {
                w.set_force(shaped.force)?;
                w.set_condition(Condition::Spring, shaped.spring)?;
                w.set_condition(Condition::Damper, shaped.damper)?;
                w.set_condition(Condition::Friction, shaped.friction)?;
                w.set_vibration(shaped.vibration, shaped.vibration_hz)
            };
            let sent_at = Instant::now();
            if let Err(e) = send() {
                failure = Some(format!("force feedback failed: {e}"));
            }
            write_max = write_max.max(sent_at.elapsed());
            if let Some(rpm) = leds.due(rev_lights::driver_rpm(), now)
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
