//! Standalone UDP telemetry probe: sends synthetic Forza Data Out packets to verify a
//! Stryder-IT SIM Dashboard or SimHub setup without launching Cyberpunk 2077.
//!
//! Usage:
//!   cargo run --example telemetry_probe -- [--host 127.0.0.1] [--port 5300]
//!                                          [--format dash|horizon] [--rate 60]
//!                                          [--seconds 30] [--dump DIR]

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration, Instant};

use clap::{Parser, ValueEnum};
use dryverpunk::telemetry_export::{Config, Exporter, Frame, Protocol, Sample, forza};
use dryverpunk_logic::car::{EngineSpec, GearSpec, Spec};
use dryverpunk_record::drvp::Handle;
use dryverpunk_record::recording::{Recording, Tick};

/// Sends synthetic Forza Data Out packets to check a dashboard without the game.
#[derive(Parser)]
struct Args {
    #[arg(long, default_value_t = IpAddr::V4(Ipv4Addr::LOCALHOST))]
    host: IpAddr,
    #[arg(long, default_value_t = forza::DEFAULT_PORT)]
    port: u16,
    #[arg(long, value_enum, default_value_t = Format::Dash)]
    format: Format,
    /// Packets a second, 10-120.
    #[arg(long, default_value_t = 60, value_parser = clap::value_parser!(u16).range(10..=120))]
    rate: u16,
    /// Stop after this many seconds.
    #[arg(long)]
    seconds: Option<u64>,
    /// Also write a recording to this directory.
    #[arg(long)]
    dump: Option<PathBuf>,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    #[value(alias = "forza_dash")]
    Dash,
    #[value(alias = "forza_horizon")]
    Horizon,
}

fn synthetic_sample(elapsed_s: f32, timestamp_ms: u32) -> Sample {
    // 18-second loop: accelerate through gears 1..6 (0..12 s), brake to stop in neutral (12..15 s),
    // brief reverse (15..18 s).
    let phase = elapsed_s % 18.0;
    let (gear, rpm, speed, throttle, brake) = if phase < 12.0 {
        let g = (phase / 2.0).floor() as i32 + 1;
        let in_gear = (phase % 2.0) / 2.0;
        let rpm = 2200.0 + in_gear * 5300.0;
        let speed = (phase / 12.0) * 65.0; // up to ~234 km/h
        (g.min(6), rpm, speed, 0.85, 0.0)
    } else if phase < 15.0 {
        let frac = (phase - 12.0) / 3.0;
        let speed = (1.0 - frac) * 65.0;
        let rpm = 850.0 + (1.0 - frac) * 2000.0;
        (-1, rpm, speed, 0.0, 0.75)
    } else {
        let frac = (phase - 15.0) / 3.0;
        let speed = -((frac * std::f32::consts::PI).sin() * 8.0);
        let rpm = 1200.0 + (frac * std::f32::consts::PI).sin() * 2500.0;
        (0, rpm, speed, 0.4, 0.0)
    };
    let steer = (elapsed_s * 0.9).sin() * 0.6;
    let lat_accel = steer * speed.abs().min(30.0) * 0.25;
    Sample {
        active: true,
        timestamp_ms,
        speed,
        rpm,
        rpm_idle: 850.0,
        rpm_max: 7800.0,
        gear,
        gear_count: 6,
        throttle,
        brake,
        clutch: 0.0,
        handbrake: 0.0,
        steer,
        steer_deg: steer * 270.0,
        accel_local: [lat_accel, 0.0, (throttle - brake) * 9.81],
        vel_local: [0.0, 0.0, speed],
        yaw_rate: steer * 0.5,
        heading: (elapsed_s * 0.2) % std::f32::consts::TAU,
        contact: [true; 4],
        suspension_compression: [0.22 + steer * 0.04, 0.22 - steer * 0.04, 0.24, 0.24],
        suspension_max_travel: [0.55; 4],
        tire_radius: [0.35, 0.35, 0.37, 0.37],
        distance_m: elapsed_s * 25.0,
        mass: 1500.0,
        ..Sample::default()
    }
}

fn main() {
    let args = Args::parse();
    let config = Config {
        protocol: match args.format {
            Format::Dash => Protocol::ForzaDash,
            Format::Horizon => Protocol::ForzaHorizon,
        },
        target: SocketAddr::new(args.host, args.port),
        rate_hz: args.rate,
    };
    let (limit_s, dump_dir) = (args.seconds, args.dump);

    println!(
        "Dryverpunk telemetry probe: {} -> {} at {} Hz{}",
        config.protocol.name(),
        config.target,
        config.rate_hz,
        limit_s.map_or(" (Ctrl+C to stop)".to_string(), |s| format!(" for {s} s"))
    );

    let mut exporter = Exporter::new();
    let mut recording = dump_dir
        .clone()
        .map(|dir| Recording::new(dir, "telemetry", env!("CARGO_PKG_VERSION")));
    let mut frame_stream: Option<Handle> = None;
    let start = Instant::now();
    let mut last_log = start;
    let step = Duration::from_secs_f64(1.0 / f64::from(config.rate_hz));

    loop {
        let now = Instant::now();
        let elapsed = now.saturating_duration_since(start);
        if limit_s.is_some_and(|s| elapsed >= Duration::from_secs(s)) {
            break;
        }
        let sample = synthetic_sample(elapsed.as_secs_f32(), exporter.timestamp_ms(now));
        exporter.send(config, &sample, now);
        if let Some(recording) = &mut recording {
            let frame = Frame::from_sample(&sample);
            let step = recording.tick(Tick {
                enabled: true,
                drive: 1,
                rate_hz: config.rate_hz,
                active: frame.active,
                meta_ready: true,
                now,
            });
            if let Some(sink) = step.opened {
                frame_stream = Some(sink.register_stream::<Frame>());
            }
            if let (Some(sink), Some(stream)) = (step.row, &frame_stream) {
                sink.write(stream, &frame);
            }
            if let Some(mut meta) = step.meta {
                let spec = Spec {
                    mass_kg: sample.mass,
                    max_wheel_turn_deg: 45.0,
                    engine: EngineSpec {
                        idle_rpm: sample.rpm_idle,
                        max_rpm: sample.rpm_max,
                        ..EngineSpec::default()
                    },
                    gears: [
                        (0.0, 15.0),
                        (10.0, 28.0),
                        (20.0, 42.0),
                        (32.0, 56.0),
                        (44.0, 70.0),
                        (56.0, 85.0),
                    ]
                    .map(|(min_speed_m_s, max_speed_m_s)| GearSpec {
                        min_speed_m_s,
                        max_speed_m_s,
                        max_rpm: 7500.0,
                        ..GearSpec::default()
                    })
                    .to_vec(),
                    ..Spec::default()
                };
                meta.section(
                    "car",
                    &serde_json::json!({
                        "name": "Telemetry Probe Car",
                        "record": "Vehicle.telemetry_probe",
                        "layout": "car",
                        "axles_m": [1.4, 1.4],
                        "spec": spec,
                    }),
                );
                meta.write();
            }
        }

        if now.saturating_duration_since(last_log) >= Duration::from_secs(1) {
            last_log = now;
            let gear_str = match sample.gear {
                0 => "R".to_string(),
                -1 => "N".to_string(),
                g => g.to_string(),
            };
            println!(
                "{} | gear {:>2} | {:4.0} rpm | {:5.1} km/h | thr {:3.0}% brk {:3.0}%",
                exporter.status_line(config),
                gear_str,
                sample.rpm,
                sample.speed.abs() * 3.6,
                sample.throttle * 100.0,
                sample.brake * 100.0,
            );
        }
        sleep(step);
    }
    if let Some(done) = recording.as_mut().and_then(Recording::stop) {
        println!(
            "dump saved ({} frames, {} bytes): {}",
            done.rows,
            done.totals.bytes,
            done.path.display()
        );
    }
    println!("done: {}", exporter.status_line(config));
}
