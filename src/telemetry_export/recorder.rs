//! Per-drive binary telemetry file recorder (`debug.telemetry_dump`).
//!
//! Always records in Dryverpunk's `dryverpunk-debug` v1 binary format (236 B/packet),
//! independent of whichever UDP telemetry protocol is configured for external dashboards.
//! Starts automatically when the player enters a vehicle and stops/flushes when they leave the
//! vehicle, switch vehicles, disable the setting, or unload the plugin. Packets are written
//! only while [`Sample::active`] (driving, not paused or in a menu). After a failed open or
//! write, nothing more is written for that vehicle and the error stays on the status line.
//!
//! Container layout (`.drvp`, little-endian):
//! - `0..4`: file magic `"DRVL"`
//! - `4..6`: container version (`u16 = 1`)
//! - `6..8`: reserved (`u16 = 0`)
//! - `8..12`: metadata JSON length `L` (`u32`)
//! - `12..12 + L`: UTF-8 JSON object containing one-time capture and vehicle metadata
//! - `12 + L..`: raw concatenated 236-byte `dryverpunk-debug` (`DRVP`) packets

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::{Pacer, Protocol, Sample, dryverpunk_debug};

/// 4-byte file container magic (`"DRVL"` = Dryverpunk Log).
pub const FILE_MAGIC: [u8; 4] = *b"DRVL";
/// Container format version.
pub const CONTAINER_VERSION: u16 = 1;
/// Max wait for car metadata (CET TweakDB + `wheel_phys` chassis) before flushing the header.
const SETTLE_WAIT: Duration = Duration::from_millis(500);

/// One-time metadata written as JSON at the start of each `.drvp` capture file.
#[derive(Clone, Debug, Default)]
pub struct CarMetadata {
    pub dryverpunk_version: String,
    pub started_unix: u64,
    pub rate_hz: u16,
    pub vehicle_name: String,
    pub vehicle_record: String,
    pub bike: bool,
    pub mass_kg: f32,
    pub rpm_idle: f32,
    pub rpm_max: f32,
    pub gear_count: i32,
    pub max_wheel_turn_deg: Option<f32>,
    pub axles_m: Option<(f32, f32)>,
    pub tire_radius_m: [f32; 4],
    pub suspension_max_travel_m: [f32; 4],
    pub gear_min_speeds_mps: Vec<f32>,
    pub gear_max_speeds_mps: Vec<f32>,
    pub gear_max_rpms: Vec<f32>,
}

impl CarMetadata {
    /// Format as a self-contained UTF-8 JSON object ending with `\n`.
    pub fn to_json(&self) -> String {
        let mut s = String::with_capacity(512);
        let _ = write!(
            s,
            "{{\"dryverpunk_version\":{},\"started_unix\":{},\"protocol\":{},\"protocol_version\":{},\"packet_bytes\":{},\"rate_hz\":{},\"vehicle\":{{",
            json_str(&self.dryverpunk_version),
            self.started_unix,
            json_str(Protocol::DryverpunkDebug.name()),
            dryverpunk_debug::VERSION,
            dryverpunk_debug::PACKET_LEN,
            self.rate_hz,
        );
        let _ = write!(
            s,
            "\"name\":{},\"record\":{},\"bike\":{},\"mass_kg\":{},\"rpm_idle\":{},\"rpm_max\":{},\"gear_count\":{},",
            json_str(&self.vehicle_name),
            json_str(&self.vehicle_record),
            self.bike,
            json_f32(self.mass_kg),
            json_f32(self.rpm_idle),
            json_f32(self.rpm_max),
            self.gear_count,
        );
        let _ = write!(
            s,
            "\"max_wheel_turn_deg\":{},\"axles_m\":{},\"tire_radius_m\":{},\"suspension_max_travel_m\":{},",
            json_opt_f32(self.max_wheel_turn_deg),
            match self.axles_m {
                Some((f, r)) => format!("[{},{}]", json_f32(f), json_f32(r)),
                None => "null".into(),
            },
            json_f32_slice(&self.tire_radius_m),
            json_f32_slice(&self.suspension_max_travel_m),
        );
        let _ = writeln!(
            s,
            "\"gear_min_speeds_mps\":{},\"gear_max_speeds_mps\":{},\"gear_max_rpms\":{}}}}}",
            json_f32_slice(&self.gear_min_speeds_mps),
            json_f32_slice(&self.gear_max_speeds_mps),
            json_f32_slice(&self.gear_max_rpms),
        );
        s
    }
}

fn json_str(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    out.push('"');
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_f32(v: f32) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "null".into()
    }
}

fn json_opt_f32(v: Option<f32>) -> String {
    v.map_or_else(|| "null".into(), json_f32)
}

fn json_f32_slice(values: &[f32]) -> String {
    let mut out = String::from("[");
    for (i, &v) in values.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&json_f32(v));
    }
    out.push(']');
    out
}

/// Summary returned when a recording closes.
#[derive(Clone, Debug)]
pub struct FinishedDump {
    pub path: PathBuf,
    pub packets: u64,
    pub bytes: u64,
    /// Why the recording ended early (a failed write or flush); `None` when it was saved whole.
    pub error: Option<String>,
}

enum State {
    Idle,
    /// Waiting briefly for `Chassis` and CET car metadata so the one-time file header is
    /// populated, buffering initial packets so nothing is lost.
    Pending {
        vehicle: usize,
        rate_hz: u16,
        /// The first active (driving, unpaused) frame: the wait for metadata starts there, and
        /// no file is opened before it.
        first_active_at: Option<Instant>,
        buffered: Vec<[u8; dryverpunk_debug::PACKET_LEN]>,
    },
    Recording {
        vehicle: usize,
        path: PathBuf,
        writer: BufWriter<File>,
        packets: u64,
        bytes: u64,
    },
    /// Opening or writing the file failed; nothing more is recorded until the vehicle changes.
    Failed {
        vehicle: usize,
    },
}

/// Streams per-drive `.drvp` `dryverpunk-debug` telemetry captures to disk.
pub struct Recorder {
    state: State,
    pacer: Pacer,
    file_seq: u32,
    last_error: Option<String>,
}

impl Default for Recorder {
    fn default() -> Self {
        Self::new()
    }
}

impl Recorder {
    pub fn new() -> Self {
        Self {
            state: State::Idle,
            pacer: Pacer::default(),
            file_seq: 0,
            last_error: None,
        }
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Close any open recording and return its summary (flushes the buffer first).
    pub fn stop(&mut self) -> Option<FinishedDump> {
        let prev = std::mem::replace(&mut self.state, State::Idle);
        match prev {
            State::Recording {
                path,
                mut writer,
                packets,
                bytes,
                ..
            } => {
                let error = writer.flush().err().map(|e| format!("flush: {e}"));
                if error.is_some() {
                    self.last_error.clone_from(&error);
                }
                Some(FinishedDump {
                    path,
                    packets,
                    bytes,
                    error,
                })
            }
            State::Idle | State::Pending { .. } | State::Failed { .. } => None,
        }
    }

    /// Advance the recorder by one frame.
    ///
    /// - When `enabled` is false or `vehicle == 0`, closes any active file and returns it.
    /// - When `vehicle` changes, closes the previous file and starts a new one.
    /// - `build_metadata` is called once per drive when the header is ready to be written.
    #[allow(clippy::too_many_arguments)]
    pub fn tick<F>(
        &mut self,
        enabled: bool,
        vehicle: usize,
        rate_hz: u16,
        sample: &Sample,
        metadata_ready: bool,
        out_dir: &Path,
        now: Instant,
        build_metadata: F,
    ) -> Option<FinishedDump>
    where
        F: FnOnce(u64) -> CarMetadata,
    {
        let rate_hz = rate_hz.clamp(1, 240);

        if !enabled || vehicle == 0 {
            return self.stop();
        }

        let mut finished = None;
        let same_vehicle = match &self.state {
            State::Idle => false,
            State::Pending { vehicle: v, .. }
            | State::Recording { vehicle: v, .. }
            | State::Failed { vehicle: v } => *v == vehicle,
        };
        if !same_vehicle {
            finished = self.stop();
            self.last_error = None;
            self.pacer.reset();
            self.state = State::Pending {
                vehicle,
                rate_hz,
                first_active_at: None,
                buffered: Vec::new(),
            };
        }

        let due = sample.active && self.pacer.due(now, rate_hz);

        match &mut self.state {
            State::Idle | State::Failed { .. } => {}
            State::Pending {
                first_active_at,
                buffered,
                ..
            } => {
                if due {
                    first_active_at.get_or_insert(now);
                    buffered.push(dryverpunk_debug::encode_packet(sample));
                }
                let settled = first_active_at.is_some_and(|started_at| {
                    metadata_ready || now.saturating_duration_since(started_at) >= SETTLE_WAIT
                });
                if settled {
                    let pending = std::mem::replace(&mut self.state, State::Idle);
                    if let State::Pending {
                        vehicle,
                        rate_hz,
                        buffered,
                        ..
                    } = pending
                    {
                        self.open_and_flush(vehicle, rate_hz, &buffered, out_dir, build_metadata);
                    }
                }
            }
            State::Recording {
                writer,
                packets,
                bytes,
                ..
            } => {
                if due {
                    let pkt = dryverpunk_debug::encode_packet(sample);
                    match writer.write_all(&pkt) {
                        Ok(()) => {
                            *packets += 1;
                            *bytes += pkt.len() as u64;
                        }
                        Err(e) => {
                            let error = format!("write: {e}");
                            finished = self.stop().map(|done| FinishedDump {
                                error: Some(error.clone()),
                                ..done
                            });
                            self.last_error = Some(error);
                            self.state = State::Failed { vehicle };
                        }
                    }
                }
            }
        }

        finished
    }

    fn open_and_flush<F>(
        &mut self,
        vehicle: usize,
        rate_hz: u16,
        buffered: &[[u8; dryverpunk_debug::PACKET_LEN]],
        out_dir: &Path,
        build_metadata: F,
    ) where
        F: FnOnce(u64) -> CarMetadata,
    {
        let unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        self.file_seq = self.file_seq.wrapping_add(1);
        let path = unique_path(out_dir, unix, self.file_seq);

        let result = (|| -> std::io::Result<(BufWriter<File>, u64, u64)> {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let file = File::create(&path)?;
            let mut writer = BufWriter::new(file);

            let meta = CarMetadata {
                rate_hz,
                ..build_metadata(unix)
            };
            let json = meta.to_json();
            let json_bytes = json.as_bytes();
            let mut header = [0u8; 12];
            header[0..4].copy_from_slice(&FILE_MAGIC);
            header[4..6].copy_from_slice(&CONTAINER_VERSION.to_le_bytes());
            header[6..8].copy_from_slice(&0u16.to_le_bytes());
            header[8..12].copy_from_slice(&(json_bytes.len() as u32).to_le_bytes());
            writer.write_all(&header)?;
            writer.write_all(json_bytes)?;

            let mut bytes = (header.len() + json_bytes.len()) as u64;
            let mut packets = 0u64;
            for pkt in buffered {
                writer.write_all(pkt)?;
                bytes += pkt.len() as u64;
                packets += 1;
            }
            Ok((writer, packets, bytes))
        })();

        match result {
            Ok((writer, packets, bytes)) => {
                self.last_error = None;
                self.state = State::Recording {
                    vehicle,
                    path,
                    writer,
                    packets,
                    bytes,
                };
            }
            Err(e) => {
                self.last_error = Some(format!("open: {e}"));
                self.state = State::Failed { vehicle };
            }
        }
    }

    /// Short status text for the overlay when recording or on error; `None` when idle.
    pub fn status_line(&self) -> Option<String> {
        match &self.state {
            State::Idle | State::Failed { .. } => {
                self.last_error.as_ref().map(|e| format!("err: {e}"))
            }
            State::Pending { buffered, .. } => {
                Some(format!("starting ({} buffered)", buffered.len()))
            }
            State::Recording { path, packets, .. } => {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("telemetry.drvp");
                Some(format!("{name} ({packets} pkts)"))
            }
        }
    }
}

fn unique_path(out_dir: &Path, unix: u64, seq: u32) -> PathBuf {
    let base = out_dir.join(format!("telemetry-{unix}.drvp"));
    if !base.exists() {
        base
    } else {
        out_dir.join(format!("telemetry-{unix}-{seq}.drvp"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "dryverpunk_recorder_test_{name}_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn records_header_then_raw_packets_and_stops_on_vehicle_exit() {
        let dir = temp_dir("basic");
        let mut rec = Recorder::new();
        let t0 = Instant::now();
        let sample = Sample {
            active: true,
            timestamp_ms: 100,
            speed: 15.0,
            rpm: 3000.0,
            rpm_idle: 800.0,
            rpm_max: 7000.0,
            gear: 2,
            ..Sample::default()
        };
        let meta = |unix| CarMetadata {
            dryverpunk_version: "0.3.0-test".into(),
            started_unix: unix,
            rate_hz: 60,
            vehicle_name: "Quadra \"V-Tech\"".into(),
            vehicle_record: "Vehicle.v_sport1_quadra".into(),
            bike: false,
            mass_kg: 1550.0,
            rpm_idle: 800.0,
            rpm_max: 7000.0,
            gear_count: 6,
            max_wheel_turn_deg: Some(45.0),
            axles_m: Some((1.4, 1.5)),
            tire_radius_m: [0.35, 0.35, 0.37, 0.37],
            suspension_max_travel_m: [0.55; 4],
            gear_min_speeds_mps: vec![0.0, 10.0],
            gear_max_speeds_mps: vec![15.0, 30.0],
            gear_max_rpms: vec![6800.0, 6800.0],
        };

        // Tick 1: metadata not ready yet -> buffers packet 1.
        assert!(
            rec.tick(true, 1, 60, &sample, false, &dir, t0, meta)
                .is_none()
        );
        // Tick 2: metadata ready -> opens file, writes header + buffered packet 1 + packet 2.
        assert!(
            rec.tick(
                true,
                1,
                60,
                &sample,
                true,
                &dir,
                t0 + Duration::from_millis(20),
                meta
            )
            .is_none()
        );
        // Tick 3: rate-limited (5 ms later) -> skipped.
        assert!(
            rec.tick(
                true,
                1,
                60,
                &sample,
                true,
                &dir,
                t0 + Duration::from_millis(25),
                meta
            )
            .is_none()
        );
        // Tick 4: writes packet 3.
        assert!(
            rec.tick(
                true,
                1,
                60,
                &sample,
                true,
                &dir,
                t0 + Duration::from_millis(45),
                meta
            )
            .is_none()
        );

        // Exit vehicle (vehicle == 0): flushes and closes.
        let done = rec
            .tick(
                true,
                0,
                60,
                &sample,
                false,
                &dir,
                t0 + Duration::from_millis(60),
                meta,
            )
            .expect("recording closed on exit");
        assert_eq!(done.packets, 3);

        let raw = fs::read(&done.path).expect("read dump file");
        assert_eq!(raw.len() as u64, done.bytes);
        assert_eq!(&raw[0..4], b"DRVL");
        assert_eq!(u16::from_le_bytes(raw[4..6].try_into().unwrap()), 1);
        let meta_len = u32::from_le_bytes(raw[8..12].try_into().unwrap()) as usize;
        let json = std::str::from_utf8(&raw[12..12 + meta_len]).unwrap();
        assert!(json.contains("\"name\":\"Quadra \\\"V-Tech\\\"\""));
        assert!(json.contains("\"packet_bytes\":236"));
        assert!(json.contains("\"protocol\":\"dryverpunk-debug\""));

        let body = &raw[12 + meta_len..];
        assert_eq!(body.len(), 3 * dryverpunk_debug::PACKET_LEN);
        for chunk in body.chunks_exact(dryverpunk_debug::PACKET_LEN) {
            assert_eq!(&chunk[0..4], b"DRVP");
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn switching_vehicles_closes_first_and_starts_second() {
        let dir = temp_dir("switch");
        let mut rec = Recorder::new();
        let t0 = Instant::now();
        let sample = Sample {
            active: true,
            ..Sample::default()
        };
        let meta = |unix| CarMetadata {
            started_unix: unix,
            rate_hz: 60,
            ..CarMetadata::default()
        };

        assert!(
            rec.tick(true, 10, 60, &sample, true, &dir, t0, meta)
                .is_none()
        );
        // Switch directly to vehicle 20 -> returns finished dump for vehicle 10.
        let first = rec
            .tick(
                true,
                20,
                60,
                &sample,
                true,
                &dir,
                t0 + Duration::from_millis(25),
                meta,
            )
            .expect("first car closed");
        assert_eq!(first.packets, 1);
        let second = rec.stop().expect("second car closed");
        assert_eq!(second.packets, 1);
        assert_ne!(first.path, second.path);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn paused_frames_are_not_recorded() {
        let dir = temp_dir("paused");
        let mut rec = Recorder::new();
        let t0 = Instant::now();
        let meta = |unix| CarMetadata {
            started_unix: unix,
            ..CarMetadata::default()
        };
        let driving = Sample {
            active: true,
            ..Sample::default()
        };
        let paused = Sample::default();
        rec.tick(true, 1, 60, &driving, true, &dir, t0, meta);
        for ms in (20..2000).step_by(20) {
            let at = t0 + Duration::from_millis(ms);
            rec.tick(true, 1, 60, &paused, true, &dir, at, meta);
        }
        let done = rec.stop().expect("closed");
        assert_eq!(done.packets, 1);
        assert!(done.error.is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_file_is_opened_before_the_first_active_frame() {
        let dir = temp_dir("pending_paused");
        let mut rec = Recorder::new();
        let t0 = Instant::now();
        let paused = Sample::default();
        let meta = |unix| CarMetadata {
            started_unix: unix,
            ..CarMetadata::default()
        };
        // Sitting in a car in the pause menu, well past SETTLE_WAIT.
        for ms in (0..2000).step_by(20) {
            let at = t0 + Duration::from_millis(ms);
            rec.tick(true, 1, 60, &paused, false, &dir, at, meta);
        }
        assert!(rec.stop().is_none());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_open_is_not_retried_for_the_same_vehicle() {
        let dir = temp_dir("failed");
        // A file where the output folder should be: creating the folder fails.
        let blocked = dir.join("not_a_dir");
        fs::write(&blocked, b"x").unwrap();
        let mut rec = Recorder::new();
        let t0 = Instant::now();
        let sample = Sample {
            active: true,
            ..Sample::default()
        };
        let mut opens = 0;
        for ms in (0..1000).step_by(20) {
            let at = t0 + Duration::from_millis(ms);
            let done = rec.tick(
                true,
                1,
                60,
                &sample,
                true,
                &blocked.join("sub"),
                at,
                |unix| {
                    opens += 1;
                    CarMetadata {
                        started_unix: unix,
                        ..CarMetadata::default()
                    }
                },
            );
            assert!(done.is_none());
            assert!(
                rec.status_line()
                    .is_some_and(|s| s.starts_with("err: open"))
            );
        }
        // `build_metadata` runs only once the folder and file exist, so it never ran; the
        // status line kept the error on every tick above.
        assert_eq!(opens, 0);
        assert!(matches!(rec.state, State::Failed { vehicle: 1 }));

        // A different vehicle tries again.
        rec.tick(
            true,
            2,
            60,
            &sample,
            true,
            &dir,
            t0 + Duration::from_secs(2),
            |unix| CarMetadata {
                started_unix: unix,
                ..CarMetadata::default()
            },
        );
        assert!(rec.last_error().is_none());
        assert!(rec.stop().is_some());

        let _ = fs::remove_dir_all(&dir);
    }
}
