//! Sine sweep: plays each whole frequency for a second and records how the rim follows, to see
//! what the wheel makes of it. Run with the game closed, hands off the wheel, or holding it to
//! compare.
//!
//!     task probe:sweep -- --from 5 --to 90 --rate 500 --force 0.4
//!
//! Writes `target/ffb_sweep.csv`. Esc or Ctrl+C stops it. The force is cut when the rim gets
//! `MAX_TRAVEL_DEG` from where it started, and released however it ends.

mod common;

use std::f64::consts::TAU;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use clap::Parser;
use dryverpunk::directinput::{Condition, Wheel};
use dryverpunk::input::AXIS_MAX;
use windows::core::Result;

const PER_FREQUENCY: Duration = Duration::from_secs(1);
const POLL: Duration = Duration::from_micros(250);
const MAX_TRAVEL_DEG: f32 = 120.0;
/// The bench's.
const SPRING: f32 = 0.2;
const DAMPER: f32 = 0.2;

#[derive(Parser)]
struct Args {
    #[arg(long, default_value_t = 5)]
    from: u32,
    #[arg(long, default_value_t = 90)]
    to: u32,
    /// Writes per second.
    #[arg(long, default_value_t = 500)]
    rate: u32,
    #[arg(long, default_value_t = 0.4)]
    force: f64,
    #[arg(long, default_value = "target/ffb_sweep.csv")]
    out: PathBuf,
}

fn sweep(wheel: &mut Wheel, args: &Args) -> Result<()> {
    let profile = wheel.profile();
    let rim_deg = |wheel: &mut Wheel| -> Result<f32> {
        let axis = wheel.poll()?.axes[profile.steer_axis];
        Ok(axis as f32 / AXIS_MAX as f32 * profile.rotation_deg / 2.0)
    };
    let mut csv = BufWriter::new(File::create(&args.out).expect("the csv"));
    writeln!(csv, "t_s,hz,sent,write_us,rim_deg").ok();
    wheel.set_condition(Condition::Spring, SPRING)?;
    wheel.set_condition(Condition::Damper, DAMPER)?;
    let began_deg = rim_deg(wheel)?;
    let between_writes = Duration::from_secs(1) / args.rate;
    let start = Instant::now();
    let (mut next_write, mut last_write, mut phase) = (start, start, 0.0);
    for hz in args.from..=args.to {
        let until = start + PER_FREQUENCY * (hz - args.from + 1);
        while Instant::now() < until {
            let now = Instant::now();
            let rim = rim_deg(wheel)?;
            if common::quit() || (rim - began_deg).abs() > MAX_TRAVEL_DEG {
                println!("stopped at {hz} Hz, the rim at {rim:.0} deg");
                return Ok(());
            }
            let (mut sent, mut write_us) = (f64::NAN, f64::NAN);
            if now >= next_write {
                phase += f64::from(hz) * now.duration_since(last_write).as_secs_f64();
                last_write = now;
                sent = args.force * (TAU * phase).sin();
                wheel.set_force(sent as f32)?;
                write_us = now.elapsed().as_secs_f64() * 1e6;
                next_write = (next_write + between_writes).max(now);
            }
            let t_s = now.duration_since(start).as_secs_f64();
            writeln!(csv, "{t_s:.6},{hz},{sent:.4},{write_us:.0},{rim:.4}").ok();
            std::thread::sleep(POLL);
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    common::stop_on_ctrl_c()?;
    let args = Args::parse();
    let mut wheel = Wheel::open(common::hidden_window("Dryverpunk sine sweep")?)?;
    println!("opened {}", wheel.info().name);
    let result = sweep(&mut wheel, &args);
    wheel.set_force(0.0)?;
    for condition in Condition::ALL {
        wheel.set_condition(condition, 0.0)?;
    }
    result
}
