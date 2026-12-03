//! Force feedback latency probe (docs/design/ffb/model.md#update-rate): does the wheel apply
//! forces later when the plugin writes them faster? Run with the game closed and **hands off
//! the wheel**; it moves the rim by itself (at most 0.3 force, about 20 degrees).
//!
//!     cargo run --release --example ffb_latency
//!
//! For each write rate (60, 250, 500 and 1000 per second) it holds the rim near center with
//! a soft constant-force controller, then steps the force to ±0.3 and times how long the rim
//! takes to move 0.5 degree that way. While it runs, every write carries a new value (a tiny
//! dither), and the damper condition is rewritten 60 times a second, like the plugin in a
//! drive. If the wheel's driver queues writes it can't keep up with, the time grows with the
//! rate (and over the run). The motor needs some time to move the rim at all, so compare the
//! rates with each other, not with zero.
//!
//! Prints a summary and writes every sample to `target/ffb_latency.csv`. Esc or Ctrl+C stops
//! it; the force is released either way.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use dryverpunk::directinput::{Condition, Wheel};
use dryverpunk::input::AXIS_MAX;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, RegisterClassW, WINDOW_EX_STYLE, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{BOOL, Result, w};

const RATES: [u32; 4] = [60, 250, 500, 1000];
const TRIALS: usize = 6;
const STEP_FORCE: f32 = 0.3;
const MOVED_DEG: f32 = 0.5;
/// End a step after this much travel or time, then hold again.
const STEP_MAX_DEG: f32 = 20.0;
const STEP_TIMEOUT: Duration = Duration::from_millis(1500);
/// Hold: a soft spring and damper toward center (force per degree, per degree/s).
const HOLD_K: f32 = 0.01;
const HOLD_C: f32 = 0.0006;
const HOLD_MIN: Duration = Duration::from_millis(800);
const HOLD_MAX: Duration = Duration::from_millis(4000);
/// The rim counts as settled for a step below this speed, deg/s, and within this angle.
const SETTLED_SPEED: f32 = 15.0;
const SETTLED_DEG: f32 = 10.0;
const DITHER: f32 = 0.002;
const POLL: Duration = Duration::from_micros(250);

static QUIT: AtomicBool = AtomicBool::new(false);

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
            lpszClassName: w!("dryverpunk_latency"),
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("dryverpunk_latency"),
            w!("Dryverpunk latency probe"),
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

/// Writes at a fixed rate, with the dither and the 60/s damper rewrite, and samples the rim
/// as often as it can.
struct Rig {
    wheel: Wheel,
    half_rotation: f32,
    start: Instant,
    csv: BufWriter<File>,
    rate: u32,
    next_write: Instant,
    next_condition: Instant,
    writes: u64,
    write_time: Duration,
    write_max: Duration,
    /// Last rim angle, deg, and its speed, deg/s.
    rim: f32,
    speed: f32,
    last_sample: Instant,
}

impl Rig {
    /// One loop pass: sample the rim, and write `force` if a write is due. Returns the rim.
    fn tick(&mut self, phase: &str, force: f32) -> Result<f32> {
        let now = Instant::now();
        let state = self.wheel.poll()?;
        let rim = state.axes[self.wheel.profile().steer_axis] as f32 / AXIS_MAX as f32
            * self.half_rotation;
        let dt = now.duration_since(self.last_sample).as_secs_f32();
        if dt > 0.0 {
            let raw = (rim - self.rim) / dt;
            self.speed += (raw - self.speed) * (dt / (0.01 + dt));
        }
        (self.rim, self.last_sample) = (rim, now);

        let mut sent = f32::NAN;
        if now >= self.next_write {
            let dither = if self.writes.is_multiple_of(2) {
                DITHER
            } else {
                -DITHER
            };
            sent = (force + dither).clamp(-STEP_FORCE - DITHER, STEP_FORCE + DITHER);
            let t = Instant::now();
            self.wheel.set_force(sent)?;
            if now >= self.next_condition {
                let c = if self.writes.is_multiple_of(2) {
                    0.25
                } else {
                    0.251
                };
                self.wheel.set_condition(Condition::Damper, c)?;
                self.next_condition = now + Duration::from_micros(16_667);
            }
            let took = t.elapsed();
            (self.write_time, self.write_max) = (self.write_time + took, self.write_max.max(took));
            self.writes += 1;
            self.next_write += Duration::from_micros(1_000_000 / u64::from(self.rate));
            if self.next_write < now {
                self.next_write = now;
            }
        }
        writeln!(
            self.csv,
            "{:.5},{},{},{:.4},{:.4},{:.3}",
            now.duration_since(self.start).as_secs_f64(),
            self.rate,
            phase,
            force,
            sent,
            rim
        )
        .ok();
        std::thread::sleep(POLL);
        Ok(rim)
    }

    /// Hold the rim near center until it's still (or `HOLD_MAX`).
    fn hold(&mut self) -> Result<bool> {
        let start = Instant::now();
        loop {
            if quit() {
                return Ok(false);
            }
            let force = (-HOLD_K * self.rim - HOLD_C * self.speed).clamp(-STEP_FORCE, STEP_FORCE);
            self.tick("hold", force)?;
            let settled = self.speed.abs() < SETTLED_SPEED && self.rim.abs() < SETTLED_DEG;
            if (start.elapsed() >= HOLD_MIN && settled) || start.elapsed() >= HOLD_MAX {
                return Ok(true);
            }
        }
    }

    /// Step the force to `sign` × `STEP_FORCE`; the time until the rim moved `MOVED_DEG` that
    /// way, or `None` on a timeout.
    fn step(&mut self, sign: f32) -> Result<Option<Duration>> {
        let (start, from) = (Instant::now(), self.rim);
        let mut moved = None;
        loop {
            if quit() {
                return Ok(moved);
            }
            let rim = self.tick("step", sign * STEP_FORCE)?;
            let travel = (rim - from) * sign;
            if moved.is_none() && travel >= MOVED_DEG {
                moved = Some(start.elapsed());
            }
            if travel >= STEP_MAX_DEG || start.elapsed() >= STEP_TIMEOUT {
                return Ok(moved);
            }
        }
    }
}

fn median(v: &mut [f32]) -> f32 {
    if v.is_empty() {
        return f32::NAN;
    }
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

fn main() -> Result<()> {
    unsafe { SetConsoleCtrlHandler(Some(on_ctrl), true)? };
    let wheel = Wheel::open(hidden_window()?)?;
    println!(
        "opened {} ({}), hands off the wheel; Esc stops",
        wheel.info().name,
        wheel.profile().name
    );
    std::fs::create_dir_all("target").ok();
    let mut csv = BufWriter::new(File::create("target/ffb_latency.csv").expect("csv"));
    writeln!(csv, "t,rate,phase,force,sent,rim_deg").ok();
    let half_rotation = wheel.profile().rotation_deg / 2.0;
    let now = Instant::now();
    let mut rig = Rig {
        wheel,
        half_rotation,
        start: now,
        csv,
        rate: RATES[0],
        next_write: now,
        next_condition: now,
        writes: 0,
        write_time: Duration::ZERO,
        write_max: Duration::ZERO,
        rim: 0.0,
        speed: 0.0,
        last_sample: now,
    };
    std::thread::sleep(Duration::from_secs(2));

    println!("rate/s  trials  median ms  each ms                         write avg us  max us");
    'rates: for rate in RATES {
        (rig.rate, rig.writes, rig.write_time, rig.write_max) =
            (rate, 0, Duration::ZERO, Duration::ZERO);
        let mut times = Vec::new();
        for trial in 0..TRIALS {
            if !rig.hold()? {
                break 'rates;
            }
            let sign = if trial % 2 == 0 { 1.0 } else { -1.0 };
            if let Some(t) = rig.step(sign)? {
                times.push(t.as_secs_f32() * 1000.0);
            }
            if quit() {
                break 'rates;
            }
        }
        let each: Vec<String> = times.iter().map(|t| format!("{t:.0}")).collect();
        let avg_us = rig.write_time.as_secs_f32() * 1e6 / rig.writes.max(1) as f32;
        println!(
            "{rate:>6}  {:>6}  {:>9.0}  {:<30}  {:>12.1}  {:>6.0}",
            times.len(),
            median(&mut times.clone()),
            each.join(" "),
            avg_us,
            rig.write_max.as_secs_f32() * 1e6
        );
    }
    rig.wheel.set_force(0.0)?;
    rig.csv.flush().ok();
    println!("force released; samples in target/ffb_latency.csv");
    Ok(())
}
