//! Release probe (docs/tasks/08-ffb/08.2-centering.md): the plugin's high-speed effect set on
//! the bench, with no game and no hands. Run with the game closed and **hands off the
//! wheel**; it moves the rim by itself, up to about 60 degrees each way.
//!
//!     cargo run --release --example ffb_release
//!
//! Each case turns the rim to +60 or -60 degrees with a soft hold, then lets go into the
//! effects of a car at about 30 m/s as the plugin would send them (the values from the
//! 2026-11-30 drives, after the 0.8 gain), and records 3 s at 500 writes a second:
//!
//! - the constant force: high-speed centering −0.24·tanh(rim/40°) plus the high-speed damper
//!   −0.00072·(rim speed), capped at 0.64, lifted past the weak zone like `ffb::shape`
//!   (minimum force 0.04);
//! - the device's spring 0.15, damper 0.30 and friction 0.05;
//! - the vibration, a 0.04 sine at 50 Hz.
//!
//! Options: `--rev-lights` (and `--rev-lights-every MS`, default 50) writes the rev lights
//! meanwhile, as the plugin does: through the Logitech driver, as a DirectInput escape on
//! the probe's own wheel device (`Wheel::play_leds`), sweeping the RPM. `--restart` restarts
//! every effect after each write. (Until 2026-12-01 `--rev-lights` wrote them over HID++,
//! which broke the force feedback; that way was removed.)
//!
//! Cases switch parts off, so a wrong sign or a bad part shows as the one case that swings,
//! drifts or runs away. Prints where the rim went (overshoot past center, where it settled)
//! and writes every sample to `target/ffb_release.csv`. Esc or Ctrl+C stops it; the force is
//! released either way.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use dryverpunk::wheel::{AXIS_MAX, Condition, Wheel};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, RegisterClassW, WINDOW_EX_STYLE, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{BOOL, Result, w};

const PERIOD: Duration = Duration::from_micros(2000);
const START_DEG: f32 = 60.0;
const RECORD: Duration = Duration::from_secs(3);
const HOLD_K: f32 = 0.012;
const HOLD_C: f32 = 0.0008;
const HOLD_MAX: Duration = Duration::from_secs(4);
const CENTER_FORCE: f32 = 0.24;
const CENTER_SAT_DEG: f32 = 40.0;
const SPEED_DAMPER: f32 = 0.00072;
const SPEED_DAMPER_MAX: f32 = 0.64;
const MIN_FORCE: f32 = 0.04;
const MIN_FORCE_RAMP: f32 = 0.04;

#[derive(Clone, Copy)]
struct Case {
    name: &'static str,
    centering: bool,
    speed_damper: bool,
    device: bool,
    vibration: bool,
}

const CASES: [Case; 6] = [
    Case {
        name: "all on",
        centering: true,
        speed_damper: true,
        device: true,
        vibration: true,
    },
    Case {
        name: "no vibration",
        centering: true,
        speed_damper: true,
        device: true,
        vibration: false,
    },
    Case {
        name: "no device effects",
        centering: true,
        speed_damper: true,
        device: false,
        vibration: false,
    },
    Case {
        name: "centering only",
        centering: true,
        speed_damper: false,
        device: false,
        vibration: false,
    },
    Case {
        name: "device effects only",
        centering: false,
        speed_damper: false,
        device: true,
        vibration: false,
    },
    Case {
        name: "nothing (coast)",
        centering: false,
        speed_damper: false,
        device: false,
        vibration: false,
    },
];

static QUIT: AtomicBool = AtomicBool::new(false);
/// Bumped after each rev-light write.
static LIGHT_WRITES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

unsafe extern "system" fn on_ctrl(_: u32) -> BOOL {
    QUIT.store(true, Ordering::SeqCst);
    BOOL(1)
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

/// An invisible top-level window: DirectInput needs one for exclusive (FFB) access.
fn hidden_window() -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: w!("dryverpunk_release"),
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("dryverpunk_release"),
            w!("Dryverpunk release probe"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    }
}

fn quit() -> bool {
    QUIT.load(Ordering::SeqCst)
        || unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & 0x8000 != 0 }
}

/// `ffb::shape`: small forces lifted past the weak zone, with a ramp through center.
fn shape(t: f32, m: f32) -> f32 {
    let a = t.abs();
    let lifted = |a: f32| m + (1.0 - m) * a;
    let v = if a >= MIN_FORCE_RAMP {
        lifted(a)
    } else {
        lifted(MIN_FORCE_RAMP) * a / MIN_FORCE_RAMP
    };
    v.copysign(t)
}

struct Rig {
    wheel: Wheel,
    restart: bool,
    seen_writes: u32,
    half: f32,
    start: Instant,
    csv: BufWriter<File>,
    rim: f32,
    speed: f32,
    last: Instant,
    next: Instant,
    /// `--rev-lights`: the gap between escape writes, the last write and the step.
    driver_leds: Option<Duration>,
    led_at: Instant,
    led_step: u32,
}

impl Rig {
    /// Read the rim, then sleep to the next 2 ms tick. With `--restart`, every effect is
    /// restarted after each rev-light write (it helps, but not reliably).
    fn read(&mut self) -> Result<f32> {
        let now = Instant::now();
        // The driver path runs here, on the thread that owns the wheel: an RPM sweep from
        // idle past the red line (where the lights stay all lit) and back to idle.
        if let Some(gap) = self.driver_leds
            && now.duration_since(self.led_at) >= gap
        {
            self.led_at = now;
            self.led_step = (self.led_step + 1) % 24;
            let rpm = self.led_step as f32 / 20.0;
            if let Err(e) = self.wheel.play_leds(rpm, 0.1, 0.9) {
                println!("rev lights (driver) write failed: {e}; stopping them");
                self.driver_leds = None;
            }
            LIGHT_WRITES.fetch_add(1, Ordering::SeqCst);
        }
        let writes = LIGHT_WRITES.load(Ordering::SeqCst);
        if self.restart && writes != self.seen_writes {
            self.seen_writes = writes;
            self.wheel.restart_effects();
        }
        let s = self.wheel.poll()?;
        let rim = s.axes[self.wheel.profile().steer_axis] as f32 / AXIS_MAX as f32 * self.half;
        let dt = now.duration_since(self.last).as_secs_f32();
        if dt > 0.0 {
            self.speed += ((rim - self.rim) / dt - self.speed) * (dt / (0.015 + dt));
        }
        (self.rim, self.last) = (rim, now);
        Ok(rim)
    }

    fn wait(&mut self) {
        self.next += PERIOD;
        let now = Instant::now();
        if self.next > now {
            std::thread::sleep(self.next - now);
        } else {
            self.next = now;
        }
    }

    fn effects(&mut self, spring: f32, damper: f32, friction: f32, vibration: f32) -> Result<()> {
        self.wheel.set_condition(Condition::Spring, spring)?;
        self.wheel.set_condition(Condition::Damper, damper)?;
        self.wheel.set_condition(Condition::Friction, friction)?;
        self.wheel.set_vibration(vibration, 50.0)
    }

    /// Hold the rim at `target` with no device effects.
    fn hold(&mut self, target: f32) -> Result<bool> {
        self.effects(0.0, 0.0, 0.0, 0.0)?;
        let start = Instant::now();
        while start.elapsed() < HOLD_MAX {
            if quit() {
                return Ok(false);
            }
            self.read()?;
            let f = (HOLD_K * (target - self.rim) - HOLD_C * self.speed).clamp(-0.4, 0.4);
            self.wheel.set_force(f)?;
            if (self.rim - target).abs() < 2.0
                && self.speed.abs() < 10.0
                && start.elapsed() > Duration::from_millis(600)
            {
                return Ok(true);
            }
            self.wait();
        }
        Ok(true)
    }

    /// Push +0.2 (right, in our convention) for 200 ms from a still rim near center; the
    /// rim's travel, degrees (positive: it went right, so the force sign is right).
    fn sign_check(&mut self) -> Result<f32> {
        self.hold(0.0)?;
        self.effects(0.0, 0.0, 0.0, 0.0)?;
        let from = self.read()?;
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(200) && !quit() {
            self.wheel.set_force(0.2)?;
            self.read()?;
            self.wait();
        }
        self.wheel.set_force(0.0)?;
        Ok(self.rim - from)
    }

    /// Let go into `case` and record. Returns the samples' rim angles.
    fn release(&mut self, case: &Case, from: f32) -> Result<Vec<(f32, f32)>> {
        let (spring, damper, friction) = if case.device {
            (0.15, 0.30, 0.05)
        } else {
            (0.0, 0.0, 0.0)
        };
        self.effects(
            spring,
            damper,
            friction,
            if case.vibration { 0.04 } else { 0.0 },
        )?;
        let start = Instant::now();
        let mut out = Vec::new();
        while start.elapsed() < RECORD {
            if quit() {
                break;
            }
            self.read()?;
            let center = if case.centering {
                -CENTER_FORCE * (self.rim / CENTER_SAT_DEG).tanh()
            } else {
                0.0
            };
            let drag = if case.speed_damper {
                (-SPEED_DAMPER * self.speed).clamp(-SPEED_DAMPER_MAX, SPEED_DAMPER_MAX)
            } else {
                0.0
            };
            let sum = center + drag;
            let force = if sum == 0.0 {
                0.0
            } else {
                shape(sum.clamp(-1.0, 1.0), MIN_FORCE)
            };
            self.wheel.set_force(force)?;
            let t = start.elapsed().as_secs_f32();
            out.push((t, self.rim));
            writeln!(
                self.csv,
                "{},{:.0},{:.4},{:.3},{:.1},{:.4},{:.4},{:.4}",
                case.name, from, t, self.rim, self.speed, center, drag, force
            )
            .ok();
            self.wait();
        }
        self.wheel.set_force(0.0)?;
        Ok(out)
    }
}

/// Summary of one release: the furthest past center (as a share of the start), and where
/// the rim was over the last half second.
fn summary(samples: &[(f32, f32)], from: f32) -> String {
    let sign = from.signum();
    let past = samples
        .iter()
        .map(|&(_, r)| -r * sign)
        .fold(0.0_f32, f32::max);
    let first_cross = samples
        .iter()
        .find(|&&(_, r)| r * sign <= 0.0)
        .map(|&(t, _)| t);
    let tail: Vec<f32> = samples
        .iter()
        .filter(|&&(t, _)| t >= 2.5)
        .map(|&(_, r)| r)
        .collect();
    let end = tail.iter().sum::<f32>() / tail.len().max(1) as f32;
    let spread = tail.iter().fold(0.0_f32, |m, r| m.max((r - end).abs()));
    format!(
        "crossed center {}  overshoot {:>5.1} deg ({:>3.0}%)  end {:>+6.1} deg (+-{:.1})",
        first_cross.map_or("never   ".into(), |t| format!("at {:.2}s", t)),
        past,
        past / from.abs() * 100.0,
        end,
        spread
    )
}

fn main() -> Result<()> {
    unsafe { SetConsoleCtrlHandler(Some(on_ctrl), true)? };
    let wheel = Wheel::open(hidden_window()?)?;
    println!(
        "opened {} ({}); hands off the wheel; Esc stops",
        wheel.info().name,
        wheel.profile().name
    );
    std::fs::create_dir_all("target").ok();
    let mut csv = BufWriter::new(File::create("target/ffb_release.csv").expect("csv"));
    writeln!(
        csv,
        "case,from,t,rim_deg,rim_speed,centering,speed_damper,force"
    )
    .ok();
    let half = wheel.profile().rotation_deg / 2.0;
    let now = Instant::now();
    let mut rig = Rig {
        wheel,
        restart: std::env::args().any(|a| a == "--restart"),
        seen_writes: 0,
        half,
        start: now,
        csv,
        rim: 0.0,
        speed: 0.0,
        last: now,
        next: now,
        driver_leds: None,
        led_at: now,
        led_step: 0,
    };
    let _ = rig.start;
    std::thread::sleep(Duration::from_secs(2));
    // --rev-lights (or --rev-lights-driver, its old name): write the rev lights through the
    // driver from the probe's loop, a new RPM every --rev-lights-every MS (default 50).
    let args: Vec<String> = std::env::args().collect();
    let gap = args
        .iter()
        .position(|a| a == "--rev-lights-every")
        .and_then(|i| args.get(i + 1)?.parse().ok())
        .unwrap_or(50u64);
    if args.iter().any(|a| a.starts_with("--rev-lights")) {
        match rig.wheel.play_leds(0.0, 0.1, 0.9) {
            Ok(()) => {
                println!("rev lights on through the driver, a new RPM every {gap} ms");
                rig.driver_leds = Some(Duration::from_millis(gap));
            }
            Err(e) => println!("rev lights (driver) unavailable: {e}"),
        }
    }
    let travel = rig.sign_check()?;
    if travel <= 2.0 {
        rig.wheel.set_force(0.0)?;
        println!(
            "sign check: +0.2 moved the rim {travel:+.1} deg (expected right, positive): the force sign is wrong; flip the profile's force_sign (src/profile.rs) and run again"
        );
        return Ok(());
    }
    println!("sign check: +0.2 moved the rim {travel:+.1} deg right: force sign OK");
    'cases: for case in &CASES {
        for from in [START_DEG, -START_DEG] {
            if !rig.hold(from)? {
                break 'cases;
            }
            let samples = rig.release(case, from)?;
            println!(
                "{:<20} from {:+3.0}: {}  re-acquired so far {}",
                case.name,
                from,
                summary(&samples, from),
                rig.wheel.reacquires()
            );
            if quit() {
                break 'cases;
            }
        }
    }
    rig.wheel.set_force(0.0)?;
    rig.effects(0.0, 0.0, 0.0, 0.0)?;
    if rig.driver_leds.is_some() {
        let _ = rig.wheel.play_leds(0.0, 0.1, 0.9);
    }
    rig.csv.flush().ok();
    println!("force released; samples in target/ffb_release.csv");
    Ok(())
}
