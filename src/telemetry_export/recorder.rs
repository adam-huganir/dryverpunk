//! Per-drive binary telemetry file recorder (`debug.telemetry_dump`).
//!
//! Records in Dryverpunk's compact file-only `DRVL` v2 binary format (`240` B/record),
//! independent of whichever Forza UDP telemetry protocol is configured for external dashboards.
//! Starts automatically when the player enters a vehicle and stops/flushes when they leave the
//! vehicle, switch vehicles, disable the setting, or unload the plugin. Records are written
//! only while `frame.sample.active` (driving, not paused or in a menu). After a failed open or
//! write, nothing more is written for that vehicle and the error stays on the status line.
//!
//! Container layout (`.drvp`, little-endian):
//! - `0..4`: file magic `"DRVL"`
//! - `4..6`: container version (`u16 = 2`)
//! - `6..8`: record size (`u16 = 240`)
//! - `8..12`: metadata JSON length `L` (`u32`)
//! - `12..12 + L`: UTF-8 JSON object containing one-time environment, hardware, settings and car metadata
//! - `12 + L..`: raw concatenated 240-byte `DRVL` v2 records

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::Pacer;
use super::dump_format::{self, DumpFrame};

/// 4-byte file container magic (`"DRVL"` = Dryverpunk Log).
pub const FILE_MAGIC: [u8; 4] = *b"DRVL";
/// Container format version (v2 = compact 240-byte file-only records).
pub const CONTAINER_VERSION: u16 = 2;
/// Max wait for car metadata (CET TweakDB + `wheel_phys` chassis) before flushing the header.
const SETTLE_WAIT: Duration = Duration::from_millis(500);

/// One GPU adapter reported by DXGI (zero PII).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GpuInfo {
    pub name: String,
    pub vram_mb: u64,
    pub vendor_id: u32,
    pub device_id: u32,
}

/// Generic computer hardware & OS specs (zero machine names, usernames, or serials).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SystemInfo {
    pub os: String,
    pub cpu: String,
    pub logical_cores: u32,
    pub ram_mb: u64,
    pub gpus: Vec<GpuInfo>,
}

/// One installed mod or plugin with an optional version string and relative path/filename.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModEntry {
    pub name: String,
    pub version: Option<String>,
    pub path: Option<String>,
}

/// Installed mods discovered strictly inside `<game_dir>` (relative names only).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModsInventory {
    pub red4ext: Vec<ModEntry>,
    pub asi: Vec<ModEntry>,
    pub cet: Vec<ModEntry>,
    pub redscript: Vec<String>,
    pub tweaks: Vec<String>,
    pub redmod: Vec<ModEntry>,
    pub archives: Vec<String>,
    pub archives_total: usize,
}

/// One-time environment snapshot (game executable version, computer specs, installed mods).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnvironmentInfo {
    pub exe_name: String,
    pub exe_file_version: Option<String>,
    pub exe_product_version: Option<String>,
    pub system: SystemInfo,
    pub mods: ModsInventory,
}

/// One DirectInput game controller.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceSummary {
    pub name: String,
    pub vid: u16,
    pub pid: u16,
    pub force_feedback: bool,
    /// DirectInput device type (`DI8DEVTYPE_*`, 0x16 driving, 0x18 first person).
    pub dev_type: u8,
}

/// Resolved wheel profile + setting overrides active at drive start.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MappingSummary {
    pub profile: String,
    pub rotation_deg: f32,
    pub steer_range: f32,
    pub steer_axis: usize,
    pub throttle_axis: usize,
    pub brake_axis: usize,
    pub clutch_axis: Option<usize>,
    pub pedals_released_at_max: [bool; 3],
    pub clutch_as_brake: bool,
    pub separate_pedals: bool,
    pub force_sign: f32,
    pub verified: bool,
    pub shifter_reverse_button: Option<usize>,
    pub shifter_first_gear_button: Option<usize>,
    pub handbrake_button: Option<usize>,
    pub upshift_button: Option<usize>,
    pub downshift_button: Option<usize>,
    pub ffb_toggle_button: Option<usize>,
    pub gearbox_toggle_button: Option<usize>,
}

/// CyberpunkVR Port compatibility state at drive start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VrSummary {
    pub detected: bool,
    pub stereo_active: bool,
    pub road_curve_suppressed: bool,
    pub cabin_lock_active: bool,
}

/// XInput hook status at drive start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct XInputSummary {
    pub hooked: bool,
    pub real_pad_connected: bool,
}

/// Hardware & controller state captured once when a drive starts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HardwareInfo {
    pub wheel: Option<DeviceSummary>,
    pub mapping: Option<MappingSummary>,
    pub separate_pedals: Option<DeviceSummary>,
    pub external_handbrake: Option<DeviceSummary>,
    pub devices: Vec<DeviceSummary>,
    pub vr: VrSummary,
    pub xinput: XInputSummary,
}

/// One-time metadata written as JSON at the start of each `.drvp` capture file.
#[derive(Clone, Debug, Default)]
pub struct CarMetadata {
    pub dryverpunk_version: String,
    pub started_unix: u64,
    pub rate_hz: u16,
    pub environment: Option<EnvironmentInfo>,
    pub hardware: Option<HardwareInfo>,
    pub settings: Vec<(String, String)>,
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
        let mut s = String::with_capacity(2048);
        let _ = write!(
            s,
            "{{\"dryverpunk_version\":{},\"started_unix\":{},\"format\":\"drvl\",\"format_version\":{},\"record_bytes\":{},\"rate_hz\":{},",
            json_str(&self.dryverpunk_version),
            self.started_unix,
            CONTAINER_VERSION,
            dump_format::RECORD_LEN,
            self.rate_hz,
        );
        if let Some(env) = &self.environment {
            s.push_str("\"environment\":");
            write_env_json(&mut s, env);
            s.push(',');
        }
        if let Some(hw) = &self.hardware {
            s.push_str("\"hardware\":");
            write_hw_json(&mut s, hw);
            s.push(',');
        }
        if !self.settings.is_empty() {
            s.push_str("\"settings\":{");
            for (i, (k, v)) in self.settings.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                let _ = write!(s, "{}:{}", json_str(k), json_str(v));
            }
            s.push_str("},");
        }
        s.push_str("\"vehicle\":{");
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

fn write_env_json(s: &mut String, env: &EnvironmentInfo) {
    let _ = write!(
        s,
        "{{\"exe_name\":{},\"exe_file_version\":{},\"exe_product_version\":{},\"system\":{{\"os\":{},\"cpu\":{},\"logical_cores\":{},\"ram_mb\":{},\"gpus\":[",
        json_str(&env.exe_name),
        json_opt_str(env.exe_file_version.as_deref()),
        json_opt_str(env.exe_product_version.as_deref()),
        json_str(&env.system.os),
        json_str(&env.system.cpu),
        env.system.logical_cores,
        env.system.ram_mb,
    );
    for (i, g) in env.system.gpus.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        let _ = write!(
            s,
            "{{\"name\":{},\"vram_mb\":{},\"vendor_id\":\"{:04X}\",\"device_id\":\"{:04X}\"}}",
            json_str(&g.name),
            g.vram_mb,
            g.vendor_id,
            g.device_id,
        );
    }
    s.push_str("]},\"mods\":{\"red4ext\":");
    write_mod_entries_json(s, &env.mods.red4ext);
    s.push_str(",\"asi\":");
    write_mod_entries_json(s, &env.mods.asi);
    s.push_str(",\"cet\":");
    write_mod_entries_json(s, &env.mods.cet);
    s.push_str(",\"redscript\":");
    write_str_slice_json(s, &env.mods.redscript);
    s.push_str(",\"tweaks\":");
    write_str_slice_json(s, &env.mods.tweaks);
    s.push_str(",\"redmod\":");
    write_mod_entries_json(s, &env.mods.redmod);
    s.push_str(",\"archives\":");
    write_str_slice_json(s, &env.mods.archives);
    let _ = write!(s, ",\"archives_total\":{}}}}}", env.mods.archives_total);
}

fn write_mod_entries_json(s: &mut String, entries: &[ModEntry]) {
    s.push('[');
    for (i, e) in entries.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        let _ = write!(
            s,
            "{{\"name\":{},\"version\":{},\"path\":{}}}",
            json_str(&e.name),
            json_opt_str(e.version.as_deref()),
            json_opt_str(e.path.as_deref()),
        );
    }
    s.push(']');
}

fn write_str_slice_json(s: &mut String, values: &[String]) {
    s.push('[');
    for (i, v) in values.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&json_str(v));
    }
    s.push(']');
}

fn write_device_json(s: &mut String, d: &DeviceSummary) {
    let _ = write!(
        s,
        "{{\"name\":{},\"vid\":\"{:04X}\",\"pid\":\"{:04X}\",\"vid_dec\":{},\"pid_dec\":{},\"force_feedback\":{},\"dev_type\":{}}}",
        json_str(&d.name),
        d.vid,
        d.pid,
        d.vid,
        d.pid,
        d.force_feedback,
        d.dev_type,
    );
}

fn write_opt_device_json(s: &mut String, d: Option<&DeviceSummary>) {
    match d {
        Some(d) => write_device_json(s, d),
        None => s.push_str("null"),
    }
}

fn write_hw_json(s: &mut String, hw: &HardwareInfo) {
    s.push_str("{\"wheel\":");
    write_opt_device_json(s, hw.wheel.as_ref());
    s.push_str(",\"mapping\":");
    match &hw.mapping {
        Some(m) => {
            let _ = write!(
                s,
                "{{\"profile\":{},\"verified\":{},\"rotation_deg\":{},\"steer_range\":{},\"steer_axis\":{},\"throttle_axis\":{},\"brake_axis\":{},\"clutch_axis\":{},\"pedals_released_at_max\":[{},{},{}],\"clutch_as_brake\":{},\"separate_pedals\":{},\"force_sign\":{},\"shifter_reverse_button\":{},\"shifter_first_gear_button\":{},\"handbrake_button\":{},\"upshift_button\":{},\"downshift_button\":{},\"ffb_toggle_button\":{},\"gearbox_toggle_button\":{}}}",
                json_str(&m.profile),
                m.verified,
                json_f32(m.rotation_deg),
                json_f32(m.steer_range),
                m.steer_axis,
                m.throttle_axis,
                m.brake_axis,
                json_opt_usize(m.clutch_axis),
                m.pedals_released_at_max[0],
                m.pedals_released_at_max[1],
                m.pedals_released_at_max[2],
                m.clutch_as_brake,
                m.separate_pedals,
                json_f32(m.force_sign),
                json_opt_usize(m.shifter_reverse_button),
                json_opt_usize(m.shifter_first_gear_button),
                json_opt_usize(m.handbrake_button),
                json_opt_usize(m.upshift_button),
                json_opt_usize(m.downshift_button),
                json_opt_usize(m.ffb_toggle_button),
                json_opt_usize(m.gearbox_toggle_button),
            );
        }
        None => s.push_str("null"),
    }
    s.push_str(",\"separate_pedals\":");
    write_opt_device_json(s, hw.separate_pedals.as_ref());
    s.push_str(",\"external_handbrake\":");
    write_opt_device_json(s, hw.external_handbrake.as_ref());
    s.push_str(",\"devices\":[");
    for (i, d) in hw.devices.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        write_device_json(s, d);
    }
    let _ = write!(
        s,
        "],\"vr\":{{\"detected\":{},\"stereo_active\":{},\"road_curve_suppressed\":{},\"cabin_lock_active\":{}}},\"xinput\":{{\"hooked\":{},\"real_pad_connected\":{}}}}}",
        hw.vr.detected,
        hw.vr.stereo_active,
        hw.vr.road_curve_suppressed,
        hw.vr.cabin_lock_active,
        hw.xinput.hooked,
        hw.xinput.real_pad_connected,
    );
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

fn json_opt_str(v: Option<&str>) -> String {
    v.map_or_else(|| "null".into(), json_str)
}

fn json_opt_usize(v: Option<usize>) -> String {
    v.map_or_else(|| "null".into(), |n| n.to_string())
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
    /// populated, buffering initial records so nothing is lost.
    Pending {
        vehicle: usize,
        rate_hz: u16,
        /// The first active (driving, unpaused) frame: the wait for metadata starts there, and
        /// no file is opened before it.
        first_active_at: Option<Instant>,
        buffered: Vec<[u8; dump_format::RECORD_LEN]>,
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

/// Streams per-drive `.drvp` `DRVL` v2 telemetry captures to disk.
pub struct Recorder {
    state: State,
    pacer: Pacer,
    file_seq: u32,
    last_error: Option<String>,
    frames_taken: u64,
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
            frames_taken: 0,
        }
    }

    /// How many frames [`Recorder::tick`] has encoded since it was made. A caller that
    /// latches short events into its frames clears them once this count moves.
    pub fn frames_taken(&self) -> u64 {
        self.frames_taken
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
        frame: &DumpFrame,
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

        let due = frame.sample.active && self.pacer.due(now, rate_hz);

        match &mut self.state {
            State::Idle | State::Failed { .. } => {}
            State::Pending {
                first_active_at,
                buffered,
                ..
            } => {
                if due {
                    first_active_at.get_or_insert(now);
                    buffered.push(dump_format::encode_record(frame));
                    self.frames_taken += 1;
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
                    let rec = dump_format::encode_record(frame);
                    self.frames_taken += 1;
                    match writer.write_all(&rec) {
                        Ok(()) => {
                            *packets += 1;
                            *bytes += rec.len() as u64;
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
        buffered: &[[u8; dump_format::RECORD_LEN]],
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
            header[6..8].copy_from_slice(&(dump_format::RECORD_LEN as u16).to_le_bytes());
            header[8..12].copy_from_slice(&(json_bytes.len() as u32).to_le_bytes());
            writer.write_all(&header)?;
            writer.write_all(json_bytes)?;

            let mut bytes = (header.len() + json_bytes.len()) as u64;
            let mut packets = 0u64;
            for rec in buffered {
                writer.write_all(rec)?;
                bytes += rec.len() as u64;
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
    use crate::telemetry_export::Sample;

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
    fn records_v2_header_then_compact_records_and_stops_on_vehicle_exit() {
        let dir = temp_dir("basic");
        let mut rec = Recorder::new();
        let t0 = Instant::now();
        let frame = DumpFrame {
            sample: Sample {
                active: true,
                timestamp_ms: 100,
                speed: 15.0,
                rpm: 3000.0,
                gear: 2,
                ..Sample::default()
            },
            ..DumpFrame::default()
        };
        let meta = |unix| CarMetadata {
            dryverpunk_version: "0.3.1-test".into(),
            started_unix: unix,
            rate_hz: 60,
            environment: Some(EnvironmentInfo {
                exe_name: "Cyberpunk2077.exe".into(),
                exe_file_version: Some("2.5.0.1".into()),
                exe_product_version: Some("2.5".into()),
                system: SystemInfo {
                    os: "Windows 11 (10.0.26100)".into(),
                    cpu: "AMD Ryzen 7".into(),
                    logical_cores: 16,
                    ram_mb: 32768,
                    gpus: vec![GpuInfo {
                        name: "NVIDIA GeForce RTX 4090".into(),
                        vram_mb: 24576,
                        vendor_id: 0x10DE,
                        device_id: 0x2684,
                    }],
                },
                mods: ModsInventory {
                    red4ext: vec![ModEntry {
                        name: "Codeware".into(),
                        version: Some("1.15.0".into()),
                        path: Some("Codeware/Codeware.dll".into()),
                    }],
                    archives: vec!["a.archive".into()],
                    archives_total: 1,
                    ..ModsInventory::default()
                },
            }),
            hardware: Some(HardwareInfo {
                wheel: Some(DeviceSummary {
                    name: "G923".into(),
                    vid: 0x046D,
                    pid: 0xC266,
                    force_feedback: true,
                    dev_type: 0x16,
                }),
                xinput: XInputSummary {
                    hooked: true,
                    real_pad_connected: false,
                },
                ..HardwareInfo::default()
            }),
            settings: vec![("general.enabled".into(), "1".into())],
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

        assert!(
            rec.tick(true, 1, 60, &frame, false, &dir, t0, meta)
                .is_none()
        );
        assert!(
            rec.tick(
                true,
                1,
                60,
                &frame,
                true,
                &dir,
                t0 + Duration::from_millis(20),
                meta
            )
            .is_none()
        );
        assert!(
            rec.tick(
                true,
                1,
                60,
                &frame,
                true,
                &dir,
                t0 + Duration::from_millis(25),
                meta
            )
            .is_none()
        );
        assert!(
            rec.tick(
                true,
                1,
                60,
                &frame,
                true,
                &dir,
                t0 + Duration::from_millis(45),
                meta
            )
            .is_none()
        );

        let done = rec
            .tick(
                true,
                0,
                60,
                &frame,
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
        assert_eq!(u16::from_le_bytes(raw[4..6].try_into().unwrap()), 2);
        assert_eq!(
            u16::from_le_bytes(raw[6..8].try_into().unwrap()) as usize,
            dump_format::RECORD_LEN
        );
        let meta_len = u32::from_le_bytes(raw[8..12].try_into().unwrap()) as usize;
        let json = std::str::from_utf8(&raw[12..12 + meta_len]).unwrap();
        assert!(json.contains("\"name\":\"Quadra \\\"V-Tech\\\"\""));
        assert!(json.contains("\"record_bytes\":240"));
        assert!(json.contains("\"exe_file_version\":\"2.5.0.1\""));
        assert!(json.contains("\"NVIDIA GeForce RTX 4090\""));
        assert!(json.contains("\"general.enabled\":\"1\""));

        let body = &raw[12 + meta_len..];
        assert_eq!(body.len(), 3 * dump_format::RECORD_LEN);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn switching_vehicles_closes_first_and_starts_second() {
        let dir = temp_dir("switch");
        let mut rec = Recorder::new();
        let t0 = Instant::now();
        let frame = DumpFrame {
            sample: Sample {
                active: true,
                ..Sample::default()
            },
            ..DumpFrame::default()
        };
        let meta = |unix| CarMetadata {
            started_unix: unix,
            rate_hz: 60,
            ..CarMetadata::default()
        };

        assert!(
            rec.tick(true, 10, 60, &frame, true, &dir, t0, meta)
                .is_none()
        );
        let first = rec
            .tick(
                true,
                20,
                60,
                &frame,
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
        let driving = DumpFrame {
            sample: Sample {
                active: true,
                ..Sample::default()
            },
            ..DumpFrame::default()
        };
        let paused = DumpFrame::default();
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
        let paused = DumpFrame::default();
        let meta = |unix| CarMetadata {
            started_unix: unix,
            ..CarMetadata::default()
        };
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
        let blocked = dir.join("not_a_dir");
        fs::write(&blocked, b"x").unwrap();
        let mut rec = Recorder::new();
        let t0 = Instant::now();
        let frame = DumpFrame {
            sample: Sample {
                active: true,
                ..Sample::default()
            },
            ..DumpFrame::default()
        };
        let mut opens = 0;
        for ms in (0..1000).step_by(20) {
            let at = t0 + Duration::from_millis(ms);
            let done = rec.tick(
                true,
                1,
                60,
                &frame,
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
        assert_eq!(opens, 0);
        assert!(matches!(rec.state, State::Failed { vehicle: 1 }));

        rec.tick(
            true,
            2,
            60,
            &frame,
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
