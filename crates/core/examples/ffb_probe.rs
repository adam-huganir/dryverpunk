//! Wheel probe: open the wheel outside the game, show its axes and buttons, and play a
//! constant force on a key press.
//!
//!     cargo run --example ffb_probe            # interactive probe
//!     cargo run --example ffb_probe -- --list  # only list attached game controllers
//!
//! Keys (read globally, so they work while another window has focus):
//!   Left / Right  hold to push the wheel left / right at the current level
//!   Up / Down     raise / lower the level in 5% steps (capped at 50%)
//!   Esc           quit (Ctrl+C also quits; force is released either way)
//!
//! Force is zero unless an arrow key is held, so letting go always stops the wheel.

mod common;

use std::io::Write;
use std::time::{Duration, Instant};

use clap::Parser;
use dryverpunk::directinput::{self, Wheel};
use dryverpunk::input::AXIS_MAX;
use dryverpunk::profile;
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_DOWN, VK_LEFT, VK_RIGHT, VK_UP};
use windows::core::Result;

const MAX_LEVEL: f32 = 0.5;
const STEP: f32 = 0.05;

/// Like `down`, but true only on the poll where the key was first pressed.
fn pressed(key: VIRTUAL_KEY, was: &mut bool) -> bool {
    let now = common::down(key);
    let edge = now && !*was;
    *was = now;
    edge
}

fn list() -> Result<()> {
    let devices = directinput::list_devices()?;
    if devices.is_empty() {
        println!("no game controllers attached");
    }
    for d in devices {
        let profile = match profile::known(d.vid, d.pid) {
            Some(p) => p.label(),
            None if d.force_feedback && d.wheel_type() => profile::GENERIC.label(),
            None if d.force_feedback => "not a wheel type: not opened".into(),
            None => "no force feedback: not opened".into(),
        };
        println!(
            "{:04X}:{:04X}  ffb={:<5}  type=0x{:02X}  {}  [{}]",
            d.vid, d.pid, d.force_feedback, d.dev_type, d.name, profile
        );
    }
    Ok(())
}

/// Wheel probe: the wheel's axes and buttons, and a constant force on the arrow keys.
#[derive(Parser)]
struct Args {
    /// Only list the attached game controllers.
    #[arg(long)]
    list: bool,
}

fn main() -> Result<()> {
    if Args::parse().list {
        return list();
    }
    common::stop_on_ctrl_c()?;

    let mut wheel = Wheel::open(common::hidden_window("Dryverpunk probe")?)?;
    let info = wheel.info();
    println!(
        "opened {} ({:04X}:{:04X}), profile {}",
        info.name,
        info.vid,
        info.pid,
        wheel.profile().label()
    );
    let shifter = wheel.profile().shifter;
    println!("Left/Right: push   Up/Down: level   Esc: quit\n");

    let mut level = 0.2_f32;
    let (mut up, mut dn) = (false, false);
    let mut last_print = Instant::now();
    let mut seen = [false; 128];
    while !common::quit() {
        if pressed(VK_UP, &mut up) {
            level = (level + STEP).min(MAX_LEVEL);
        }
        if pressed(VK_DOWN, &mut dn) {
            level = (level - STEP).max(0.0);
        }
        let force = match (common::down(VK_LEFT), common::down(VK_RIGHT)) {
            (true, false) => -level,
            (false, true) => level,
            _ => 0.0,
        };
        wheel.set_force(force)?;
        let state = wheel.poll()?;
        // Latch every button seen since the last print, so a press shorter than the print
        // interval (a dial click is a brief pulse) still shows.
        for b in state.pressed() {
            seen[b] = true;
        }

        if last_print.elapsed() >= Duration::from_millis(50) {
            last_print = Instant::now();
            let mut state = state;
            state.buttons = std::mem::replace(&mut seen, [false; 128]);
            let axes: Vec<String> = state
                .axes
                .iter()
                .map(|a| format!("{:+.2}", *a as f32 / AXIS_MAX as f32))
                .collect();
            let buttons: Vec<String> = state.pressed().map(|b| b.to_string()).collect();
            print!(
                "\rX Y Z Rx Ry Rz S0 S1 = [{}]  dpad={:<10}  gear={}  buttons=[{}]  level={:.0}%  force={:+.2}   \x1b[K",
                axes.join(" "),
                state.dpad(),
                shifter.map_or("-".to_string(), |s| state.gear(s).to_string()),
                buttons.join(","),
                level * 100.0,
                force,
            );
            let _ = std::io::stdout().flush();
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    wheel.set_force(0.0)?;
    println!("\nreleased force, exiting");
    Ok(())
}
