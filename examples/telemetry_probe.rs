//! Standalone UDP telemetry probe: sends synthetic Forza Data Out packets to verify a
//! Stryder-IT SIM Dashboard or SimHub setup without launching Cyberpunk 2077.
//!
//! Usage:
//!   cargo run --example telemetry_probe -- [--host 127.0.0.1] [--port 5300]
//!                                          [--format dash|horizon|dryverpunk-debug] [--rate 60]
//!                                          [--seconds 30] [--dump DIR]

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration, Instant};

use dryverpunk::telemetry_export::{
    CarMetadata, Config, Exporter, Protocol, Recorder, Sample, forza,
};

fn parse_args() -> Result<(Config, Option<u64>, Option<PathBuf>), String> {
    let mut host = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let mut port = forza::DEFAULT_PORT;
    let mut protocol = Protocol::ForzaDash;
    let mut rate_hz: u16 = 60;
    let mut seconds: Option<u64> = None;
    let mut dump_dir: Option<PathBuf> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--host" => {
                let v = args.next().ok_or("--host needs an IP address")?;
                host = v.parse().map_err(|e| format!("bad --host \"{v}\": {e}"))?;
            }
            "--port" => {
                let v = args.next().ok_or("--port needs a port number")?;
                port = v.parse().map_err(|e| format!("bad --port \"{v}\": {e}"))?;
            }
            "--format" => {
                let v = args
                    .next()
                    .ok_or("--format needs dash|horizon|dryverpunk-debug")?;
                protocol = match v.as_str() {
                    "dash" | "forza_dash" => Protocol::ForzaDash,
                    "horizon" | "forza_horizon" => Protocol::ForzaHorizon,
                    "dryverpunk-debug" | "dryverpunk_debug" => Protocol::DryverpunkDebug,
                    _ => {
                        return Err(format!(
                            "unknown --format \"{v}\" (use dash, horizon, dryverpunk-debug)"
                        ));
                    }
                };
            }
            "--rate" => {
                let v = args.next().ok_or("--rate needs Hz (10-120)")?;
                rate_hz = v
                    .parse::<u16>()
                    .map_err(|e| format!("bad --rate \"{v}\": {e}"))?
                    .clamp(10, 120);
            }
            "--seconds" => {
                let v = args.next().ok_or("--seconds needs a number")?;
                seconds = Some(
                    v.parse()
                        .map_err(|e| format!("bad --seconds \"{v}\": {e}"))?,
                );
            }
            "--dump" => {
                let v = args.next().ok_or("--dump needs a directory path")?;
                dump_dir = Some(PathBuf::from(v));
            }
            "-h" | "--help" => {
                return Err(
                    "usage: telemetry_probe [--host 127.0.0.1] [--port 5300] [--format dash|horizon|dryverpunk-debug] [--rate 60] [--seconds N] [--dump DIR]"
                        .into(),
                );
            }
            other => return Err(format!("unknown argument \"{other}\" (try --help)")),
        }
    }
    Ok((
        Config {
            protocol,
            target: SocketAddr::new(host, port),
            rate_hz,
        },
        seconds,
        dump_dir,
    ))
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
    let (config, limit_s, dump_dir) = match parse_args() {
        Ok(v) => v,
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(if msg.starts_with("usage:") { 0 } else { 2 });
        }
    };

    println!(
        "Dryverpunk telemetry probe: {} -> {} at {} Hz{}",
        config.protocol.name(),
        config.target,
        config.rate_hz,
        limit_s.map_or(" (Ctrl+C to stop)".to_string(), |s| format!(" for {s} s"))
    );

    let mut exporter = Exporter::new();
    let mut recorder = Recorder::new();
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
        if let Some(dir) = &dump_dir {
            recorder.tick(
                true,
                1,
                config.rate_hz,
                &sample,
                true,
                dir,
                now,
                |started_unix| CarMetadata {
                    dryverpunk_version: env!("CARGO_PKG_VERSION").into(),
                    started_unix,
                    rate_hz: config.rate_hz,
                    vehicle_name: "Telemetry Probe Car".into(),
                    vehicle_record: "Vehicle.telemetry_probe".into(),
                    bike: false,
                    mass_kg: sample.mass,
                    rpm_idle: sample.rpm_idle,
                    rpm_max: sample.rpm_max,
                    gear_count: sample.gear_count,
                    max_wheel_turn_deg: Some(45.0),
                    axles_m: Some((1.4, 1.4)),
                    tire_radius_m: sample.tire_radius,
                    suspension_max_travel_m: sample.suspension_max_travel,
                    gear_min_speeds_mps: vec![0.0, 10.0, 20.0, 32.0, 44.0, 56.0],
                    gear_max_speeds_mps: vec![15.0, 28.0, 42.0, 56.0, 70.0, 85.0],
                    gear_max_rpms: vec![7500.0; 6],
                },
            );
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
    if let Some(done) = recorder.stop() {
        println!(
            "dump saved ({} pkts, {} bytes): {}",
            done.packets,
            done.bytes,
            done.path.display()
        );
    }
    println!("done: {}", exporter.status_line(config));
}
