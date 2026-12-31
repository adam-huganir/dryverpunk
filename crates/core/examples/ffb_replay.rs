//! Crash replay: plays a recorded crash on the wheel with different versions of the hit, to
//! choose one without the game. Run with the game closed and **hold the wheel as you drive,
//! thumbs outside the rim**: the hits use the motor's full force. Nothing moves until you press
//! a button.
//!
//!     task probe:replay
//!
//! - right / left paddle: play the next / previous version
//! - A: play it again
//! - Y: mark or unmark it as a favorite
//!
//! Esc or Ctrl+C stops it and prints the favorites. The force is cut when the rim gets
//! `MAX_TRAVEL_DEG` from where the replay started, and released however it ends.
//!
//! The recording is `target/crash.csv`: per device tick, the time from the hit (s), the
//! steering force, the jolt, the spring, damper and friction, and the vibration's strength and
//! frequency.

mod common;

use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use dryverpunk::directinput::{Condition, Wheel};
use dryverpunk::input::{AXIS_MAX, State};
use windows::core::Result;

const RECORDING: &str = "target/crash.csv";
const TICK: Duration = Duration::from_millis(2);
const MAX_TRAVEL_DEG: f32 = 120.0;
/// The rim between replays.
const REST_SPRING: f32 = 0.2;
const REST_DAMPER: f32 = 0.2;
const A_BUTTON: usize = 0;
const Y_BUTTON: usize = 3;

struct Version {
    name: &'static str,
    /// The hit's force `t` seconds after it, given the recorded jolt.
    hit: fn(t: f32, jolt: f32) -> f32,
    /// The other vibration (a rear slide here) stops for this long, leaving the hit the whole
    /// motor.
    alone_s: f32,
}

const VERSIONS: [Version; 5] = [
    Version {
        name: "as in the game now",
        hit: |t, jolt| {
            jolt + 0.33 * fade(t, 0.26) * square(t, 12.0) + 0.27 * fade(t, 0.35) * sine(t, 6.0)
        },
        alone_s: 0.75,
    },
    Version {
        name: "hard rattle",
        hit: |t, _| fade(t, 0.35) * square(t, 12.0),
        alone_s: 0.8,
    },
    Version {
        name: "rattle with a little thump",
        hit: |t, _| fade(t, 0.35) * (0.75 * square(t, 12.0) + 0.25 * sine(t, 6.0)),
        alone_s: 0.8,
    },
    Version {
        name: "rattle with more thump",
        hit: |t, _| fade(t, 0.35) * (0.55 * square(t, 12.0) + 0.45 * sine(t, 6.0)),
        alone_s: 0.8,
    },
    Version {
        name: "rattle with a little thump that lasts longer",
        hit: |t, _| 0.75 * fade(t, 0.3) * square(t, 12.0) + 0.25 * fade(t, 0.6) * sine(t, 6.0),
        alone_s: 1.0,
    },
];

fn fade(t: f32, time_s: f32) -> f32 {
    (-t / time_s).exp()
}

fn sine(t: f32, hz: f32) -> f32 {
    (TAU * hz * t).sin()
}

fn square(t: f32, hz: f32) -> f32 {
    if (t * hz).fract() < 0.5 { 1.0 } else { -1.0 }
}

/// One recorded device tick; `at_s` is from the hit.
#[derive(Clone, Copy)]
struct Tick {
    at_s: f32,
    steer: f32,
    jolt: f32,
    spring: f32,
    damper: f32,
    friction: f32,
    vibration: f32,
    vibration_hz: f32,
}

fn read_recording() -> Vec<Tick> {
    let text = std::fs::read_to_string(RECORDING).expect(RECORDING);
    text.lines()
        .skip(1)
        .map(|line| {
            let values: Vec<f32> = line.split(',').map(|v| v.parse().expect(line)).collect();
            let [
                at_s,
                steer,
                jolt,
                spring,
                damper,
                friction,
                vibration,
                vibration_hz,
            ] = values.try_into().expect("8 columns");
            Tick {
                at_s,
                steer,
                jolt,
                spring,
                damper,
                friction,
                vibration,
                vibration_hz,
            }
        })
        .collect()
}

struct Rig {
    wheel: Wheel,
    recording: Vec<Tick>,
}

impl Rig {
    fn rim_deg(&self, state: &State) -> f32 {
        let profile = self.wheel.profile();
        state.axes[profile.steer_axis] as f32 / AXIS_MAX as f32 * profile.rotation_deg / 2.0
    }

    fn conditions(&mut self, spring: f32, damper: f32, friction: f32) -> Result<()> {
        self.wheel.set_condition(Condition::Spring, spring)?;
        self.wheel.set_condition(Condition::Damper, damper)?;
        self.wheel.set_condition(Condition::Friction, friction)
    }

    fn rest(&mut self) -> Result<()> {
        self.wheel.set_force(0.0)?;
        self.conditions(REST_SPRING, REST_DAMPER, 0.0)
    }

    /// Play the crash with this version of the hit; returns how far the rim moved from the
    /// hit on, deg.
    fn play(&mut self, version: &Version) -> Result<f32> {
        let state = self.wheel.poll()?;
        let from = self.rim_deg(&state);
        let (mut lowest, mut highest) = (f32::MAX, f32::MIN);
        let mut vibration_turn = 0.0_f32;
        let mut last_s = self.recording[0].at_s;
        let start = Instant::now();
        for i in 0..self.recording.len() {
            let tick = self.recording[i];
            let due = Duration::from_secs_f32(tick.at_s - self.recording[0].at_s);
            if let Some(wait) = due.checked_sub(start.elapsed()) {
                std::thread::sleep(wait);
            }
            let state = self.wheel.poll()?;
            let rim = self.rim_deg(&state);
            if common::quit() || (rim - from).abs() > MAX_TRAVEL_DEG {
                break;
            }
            vibration_turn += tick.vibration_hz * (tick.at_s - last_s);
            last_s = tick.at_s;
            let mut force = tick.steer;
            if !(0.0..version.alone_s).contains(&tick.at_s) {
                force += tick.vibration * (TAU * vibration_turn).sin();
            }
            if tick.at_s >= 0.0 {
                force += (version.hit)(tick.at_s, tick.jolt);
                (lowest, highest) = (lowest.min(rim), highest.max(rim));
            }
            self.conditions(tick.spring, tick.damper, tick.friction)?;
            self.wheel.set_force(force)?;
        }
        self.rest()?;
        Ok((highest - lowest).max(0.0))
    }
}

fn run(rig: &mut Rig, favorites: &mut [bool]) -> Result<()> {
    let profile = rig.wheel.profile();
    let (next, previous) = (
        profile.upshift_button.expect("a right paddle"),
        profile.downshift_button.expect("a left paddle"),
    );
    let mut current: Option<usize> = None;
    let mut before = rig.wheel.poll()?.buttons;
    while !common::quit() {
        std::thread::sleep(TICK);
        let buttons = rig.wheel.poll()?.buttons;
        let pressed = |button: usize| buttons[button] && !before[button];
        let chosen = if pressed(next) {
            Some(current.map_or(0, |i| (i + 1) % VERSIONS.len()))
        } else if pressed(previous) {
            Some(current.map_or(0, |i| (i + VERSIONS.len() - 1) % VERSIONS.len()))
        } else if pressed(A_BUTTON) {
            Some(current.unwrap_or(0))
        } else {
            None
        };
        if let Some(i) = current.filter(|_| pressed(Y_BUTTON)) {
            favorites[i] = !favorites[i];
            let mark = if favorites[i] { "favorite" } else { "unmarked" };
            println!("   {}: {mark}", i + 1);
        }
        before = buttons;
        if let Some(i) = chosen {
            current = Some(i);
            println!("{}. {}", i + 1, VERSIONS[i].name);
            let moved = rig.play(&VERSIONS[i])?;
            println!("   the rim moved {moved:.0} deg");
            // Presses during the replay don't start another.
            before = rig.wheel.poll()?.buttons;
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    common::stop_on_ctrl_c()?;
    let recording = read_recording();
    let wheel = Wheel::open(common::hidden_window("Dryverpunk crash replay")?)?;
    println!("opened {} ({})", wheel.info().name, wheel.profile().name);
    println!("Hold the wheel as you drive, thumbs outside the rim: these are full-force hits.");
    println!("Right paddle: next. Left paddle: previous. A: again. Y: favorite. Esc: stop.\n");
    let mut rig = Rig { wheel, recording };
    rig.rest()?;
    let mut favorites = [false; VERSIONS.len()];
    let result = run(&mut rig, &mut favorites);
    // Whatever happened, leave the wheel without force.
    let released = rig
        .wheel
        .set_force(0.0)
        .and_then(|()| rig.conditions(0.0, 0.0, 0.0));
    println!("\nfavorites:");
    for (i, version) in VERSIONS.iter().enumerate().filter(|&(i, _)| favorites[i]) {
        println!("{}. {}", i + 1, version.name);
    }
    result.and(released)
}
