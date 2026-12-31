//! Vibration probe (docs/design/ffb/model.md): does a vibration lose strength when we change
//! it while it plays? Run with the game closed and **hands off the wheel**; it shakes the rim
//! by itself (at most 0.3 force).
//!
//!     task probe:thump
//!
//! Plays each case a few times and measures how far the rim swings. A wave comes from:
//!
//! - `steady`: the wheel's own sine at one strength, sent once
//! - `updated`: the same, but its strength changes by a hair every 16 ms, like a game frame's
//! - `drawn`: a sine we draw with the constant force, 500 times a second
//!
//! The thumps fade out like the plugin's, so there `updated` is what the plugin does. If
//! `updated` swings the rim less than `steady`, the wheel doesn't take changes well, and
//! `drawn` shows whether drawing the wave ourselves is better.
//!
//! Prints a summary and writes every sample to `target/ffb_thump.csv`. Esc or Ctrl+C stops
//! it; the force is released either way.

mod common;

use std::f32::consts::TAU;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::{Duration, Instant};

use dryverpunk::directinput::{Condition, Wheel};
use dryverpunk::ffb::{Side, Waveform};
use dryverpunk::input::AXIS_MAX;
use windows::core::Result;

const TRIALS: usize = 5;
const TICK: Duration = Duration::from_millis(2);
const GAME_FRAME: Duration = Duration::from_millis(16);
/// How much `updated` changes the strength each frame, as a share of it.
const CHANGE: f32 = 0.02;
/// The firmware's damper and friction while driving, so the rim feels like it does in the game.
const DAMPER: f32 = 0.17;
const FRICTION: f32 = 0.07;
/// Hold: a soft spring and damper toward center (force per degree, per degree/s).
const HOLD_K: f32 = 0.01;
const HOLD_C: f32 = 0.0006;
const HOLD_MAX_FORCE: f32 = 0.2;
const HOLD_MIN: Duration = Duration::from_millis(500);
const HOLD_MAX: Duration = Duration::from_millis(2500);
/// The rim counts as settled below this speed (deg/s) and within this angle.
const SETTLED_SPEED: f32 = 5.0;
const SETTLED_DEG: f32 = 10.0;
/// A trial ends early once the rim is this far from where it started.
const MAX_TRAVEL_DEG: f32 = 60.0;

#[derive(Clone, Copy, PartialEq)]
enum Source {
    Steady,
    Updated,
    Drawn,
}

struct Case {
    name: &'static str,
    source: Source,
    strength: f32,
    hz: f32,
    /// The strength dies away over this time (s).
    fade_s: Option<f32>,
    length: Duration,
}

const fn buzz(name: &'static str, source: Source, strength: f32, hz: f32) -> Case {
    Case {
        name,
        source,
        strength,
        hz,
        fade_s: None,
        length: Duration::from_millis(400),
    }
}

const fn thump(name: &'static str, source: Source) -> Case {
    Case {
        name,
        source,
        strength: 0.3,
        hz: 10.0,
        fade_s: Some(0.12),
        length: Duration::from_millis(300),
    }
}

const CASES: [Case; 8] = [
    buzz("10 Hz steady", Source::Steady, 0.2, 10.0),
    buzz("10 Hz updated", Source::Updated, 0.2, 10.0),
    buzz("10 Hz drawn", Source::Drawn, 0.2, 10.0),
    buzz("45 Hz steady", Source::Steady, 0.2, 45.0),
    buzz("45 Hz updated", Source::Updated, 0.2, 45.0),
    buzz("45 Hz drawn", Source::Drawn, 0.2, 45.0),
    thump("thump updated", Source::Updated),
    thump("thump drawn", Source::Drawn),
];

struct Rig {
    wheel: Wheel,
    half_rotation: f32,
    start: Instant,
    next_tick: Instant,
    csv: BufWriter<File>,
    /// The rim's angle, deg, and speed, deg/s.
    rim: f32,
    speed: f32,
    last_sample: Instant,
}

/// What a trial did to the rim, in degrees.
struct Response {
    /// The largest swing back and forth, without the slower movement under it.
    swing: f32,
    /// How far the rim ended from where it started.
    push: f32,
}

impl Rig {
    /// Wait for the next tick and read the rim.
    fn sample(&mut self) -> Result<Instant> {
        self.next_tick += TICK;
        let now = Instant::now();
        match self.next_tick.checked_duration_since(now) {
            Some(wait) => std::thread::sleep(wait),
            None => self.next_tick = now,
        }
        let now = Instant::now();
        let state = self.wheel.poll()?;
        let rim = state.axes[self.wheel.profile().steer_axis] as f32 / AXIS_MAX as f32
            * self.half_rotation;
        let dt = now.duration_since(self.last_sample).as_secs_f32();
        if dt > 0.0 {
            self.speed += ((rim - self.rim) / dt - self.speed) * (dt / (0.01 + dt));
        }
        (self.rim, self.last_sample) = (rim, now);
        Ok(now)
    }

    /// Bring the rim to the center and wait until it's still (or `HOLD_MAX`).
    fn hold(&mut self) -> Result<()> {
        let start = Instant::now();
        while !common::quit() && start.elapsed() < HOLD_MAX {
            self.sample()?;
            let settled = self.speed.abs() < SETTLED_SPEED && self.rim.abs() < SETTLED_DEG;
            if start.elapsed() >= HOLD_MIN && settled {
                break;
            }
            let force = -HOLD_K * self.rim - HOLD_C * self.speed;
            self.wheel
                .set_force(force.clamp(-HOLD_MAX_FORCE, HOLD_MAX_FORCE))?;
        }
        self.wheel.set_force(0.0)
    }

    fn vibrate(&mut self, strength: f32, hz: f32) -> Result<()> {
        self.wheel
            .set_vibration(strength, hz, Waveform::Sine, Side::Right)
    }

    fn play(&mut self, case: &Case, trial: usize) -> Result<Response> {
        let mut rims = Vec::new();
        let from = self.rim;
        let start = Instant::now();
        let mut next_frame = start;
        let mut frame = 0_u32;
        while start.elapsed() < case.length
            && (self.rim - from).abs() < MAX_TRAVEL_DEG
            && !common::quit()
        {
            let t = start.elapsed().as_secs_f32();
            let strength = case.strength * case.fade_s.map_or(1.0, |fade_s| (-t / fade_s).exp());
            match case.source {
                Source::Steady => self.vibrate(strength, case.hz)?,
                Source::Updated => {
                    if Instant::now() >= next_frame {
                        next_frame += GAME_FRAME;
                        frame += 1;
                        let change = if frame.is_multiple_of(2) { CHANGE } else { 0.0 };
                        self.vibrate(strength * (1.0 - change), case.hz)?;
                    }
                }
                Source::Drawn => self.wheel.set_force(strength * (TAU * case.hz * t).sin())?,
            }
            let now = self.sample()?;
            rims.push(self.rim);
            writeln!(
                self.csv,
                "{:.5},{},{trial},{:.5},{:.4}",
                now.duration_since(self.start).as_secs_f64(),
                case.name,
                now.duration_since(start).as_secs_f64(),
                self.rim
            )
            .ok();
        }
        self.release()?;
        Ok(Response {
            swing: swing(
                &rims,
                (1.0 / (case.hz * TICK.as_secs_f32())).round() as usize,
            ),
            push: self.rim - from,
        })
    }

    fn release(&mut self) -> Result<()> {
        self.vibrate(0.0, 10.0)?;
        self.wheel.set_force(0.0)
    }
}

/// The largest swing of `rims` around its average over one `period` (in samples).
fn swing(rims: &[f32], period: usize) -> f32 {
    let around: Vec<f32> = rims
        .windows(period + 1)
        .map(|window| window[period / 2] - window.iter().sum::<f32>() / window.len() as f32)
        .collect();
    let highest = around.iter().copied().fold(f32::MIN, f32::max);
    let lowest = around.iter().copied().fold(f32::MAX, f32::min);
    (highest - lowest).max(0.0)
}

fn median(mut values: Vec<f32>) -> f32 {
    values.sort_by(f32::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(f32::NAN)
}

/// Every case `TRIALS` times, in turns, so a warming motor affects them all alike.
fn run(rig: &mut Rig) -> Result<Vec<Vec<Response>>> {
    let mut responses: Vec<Vec<Response>> = CASES.iter().map(|_| Vec::new()).collect();
    for trial in 0..TRIALS {
        for (i, case) in CASES.iter().enumerate() {
            rig.hold()?;
            let response = rig.play(case, trial)?;
            if common::quit() {
                return Ok(responses);
            }
            responses[i].push(response);
        }
        println!("round {} of {TRIALS} done", trial + 1);
    }
    Ok(responses)
}

fn main() -> Result<()> {
    common::stop_on_ctrl_c()?;
    let wheel = Wheel::open(common::hidden_window("Dryverpunk vibration probe")?)?;
    println!(
        "opened {} ({}), hands off the wheel; Esc stops",
        wheel.info().name,
        wheel.profile().name
    );
    std::fs::create_dir_all("target").ok();
    let mut csv = BufWriter::new(File::create("target/ffb_thump.csv").expect("csv"));
    writeln!(csv, "t,case,trial,since_start,rim_deg").ok();
    let half_rotation = wheel.profile().rotation_deg / 2.0;
    let now = Instant::now();
    let mut rig = Rig {
        wheel,
        half_rotation,
        start: now,
        next_tick: now,
        csv,
        rim: 0.0,
        speed: 0.0,
        last_sample: now,
    };
    std::thread::sleep(Duration::from_secs(3));
    rig.wheel.set_condition(Condition::Damper, DAMPER)?;
    rig.wheel.set_condition(Condition::Friction, FRICTION)?;

    let responses = run(&mut rig);
    // Whatever happened, leave the wheel without force.
    let released = rig.release();
    rig.csv.flush().ok();

    println!("\ncase             swing deg  push deg  each swing");
    for (case, responses) in CASES.iter().zip(&responses?) {
        let each: Vec<String> = responses
            .iter()
            .map(|r| format!("{:.1}", r.swing))
            .collect();
        println!(
            "{:<15}  {:>9.2}  {:>8.1}  {}",
            case.name,
            median(responses.iter().map(|r| r.swing).collect()),
            median(responses.iter().map(|r| r.push).collect()),
            each.join(" ")
        );
    }
    println!("samples in target/ffb_thump.csv");
    released
}
