//! The one-time metadata of a `.drvp` recording (its meta chunk): the game and mod versions,
//! the PC, the controllers and mapping, the settings and the car. No machine names, user
//! names or serials.

use dryverpunk_record::drvp::json;
use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

/// One GPU adapter reported by DXGI (zero PII).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct GpuInfo {
    pub name: String,
    pub vram_mb: u64,
    #[serde(serialize_with = "hex4")]
    pub vendor_id: u32,
    #[serde(serialize_with = "hex4")]
    pub device_id: u32,
}

/// Generic computer hardware & OS specs (zero machine names, usernames, or serials).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct SystemInfo {
    pub os: String,
    pub cpu: String,
    pub logical_cores: u32,
    pub ram_mb: u64,
    pub gpus: Vec<GpuInfo>,
}

/// One installed mod or plugin with an optional version string and relative path/filename.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ModEntry {
    pub name: String,
    pub version: Option<String>,
    pub path: Option<String>,
}

/// Installed mods discovered strictly inside `<game_dir>` (relative names only).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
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
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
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
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct VrSummary {
    pub detected: bool,
    pub stereo_active: bool,
    pub road_curve_suppressed: bool,
    pub cabin_lock_active: bool,
}

/// XInput hook status at drive start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct XInputSummary {
    pub hooked: bool,
    pub real_pad_connected: bool,
}

/// Hardware & controller state captured once when a drive starts.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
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

/// `n` as four uppercase hex digits, as Windows shows VIDs and PIDs.
fn hex4<S: Serializer>(n: &u32, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&format!("{n:04X}"))
}

/// The VID and PID both as hex text and as numbers.
impl Serialize for DeviceSummary {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut device = serializer.serialize_struct("DeviceSummary", 7)?;
        device.serialize_field("name", &self.name)?;
        device.serialize_field("vid", &format!("{:04X}", self.vid))?;
        device.serialize_field("pid", &format!("{:04X}", self.pid))?;
        device.serialize_field("vid_dec", &self.vid)?;
        device.serialize_field("pid_dec", &self.pid)?;
        device.serialize_field("force_feedback", &self.force_feedback)?;
        device.serialize_field("dev_type", &self.dev_type)?;
        device.end()
    }
}

/// The car's values go in a `vehicle` object.
impl Serialize for CarMetadata {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        MetaJson {
            dryverpunk_version: &self.dryverpunk_version,
            started_unix: self.started_unix,
            rate_hz: self.rate_hz,
            environment: self.environment.as_ref(),
            hardware: self.hardware.as_ref(),
            settings: &self.settings,
            vehicle: VehicleJson {
                name: &self.vehicle_name,
                record: &self.vehicle_record,
                bike: self.bike,
                mass_kg: self.mass_kg,
                rpm_idle: self.rpm_idle,
                rpm_max: self.rpm_max,
                gear_count: self.gear_count,
                max_wheel_turn_deg: self.max_wheel_turn_deg,
                axles_m: self.axles_m,
                tire_radius_m: self.tire_radius_m,
                suspension_max_travel_m: self.suspension_max_travel_m,
                gear_min_speeds_mps: &self.gear_min_speeds_mps,
                gear_max_speeds_mps: &self.gear_max_speeds_mps,
                gear_max_rpms: &self.gear_max_rpms,
            },
        }
        .serialize(serializer)
    }
}

#[derive(Serialize)]
struct MetaJson<'a> {
    dryverpunk_version: &'a str,
    started_unix: u64,
    rate_hz: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    environment: Option<&'a EnvironmentInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hardware: Option<&'a HardwareInfo>,
    #[serde(
        serialize_with = "json::ordered_map",
        skip_serializing_if = "Vec::is_empty"
    )]
    settings: &'a Vec<(String, String)>,
    vehicle: VehicleJson<'a>,
}

#[derive(Serialize)]
struct VehicleJson<'a> {
    name: &'a str,
    record: &'a str,
    bike: bool,
    mass_kg: f32,
    rpm_idle: f32,
    rpm_max: f32,
    gear_count: i32,
    max_wheel_turn_deg: Option<f32>,
    axles_m: Option<(f32, f32)>,
    tire_radius_m: [f32; 4],
    suspension_max_travel_m: [f32; 4],
    gear_min_speeds_mps: &'a [f32],
    gear_max_speeds_mps: &'a [f32],
    gear_max_rpms: &'a [f32],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_holds_environment_hardware_settings_and_car() {
        let meta = CarMetadata {
            dryverpunk_version: "0.3.1-test".into(),
            started_unix: 1,
            rate_hz: 60,
            environment: Some(EnvironmentInfo {
                exe_name: "Cyberpunk2077.exe".into(),
                exe_file_version: Some("2.5.0.1".into()),
                system: SystemInfo {
                    gpus: vec![GpuInfo {
                        name: "NVIDIA GeForce RTX 4090".into(),
                        vram_mb: 24576,
                        vendor_id: 0x10DE,
                        device_id: 0x2684,
                    }],
                    ..SystemInfo::default()
                },
                ..EnvironmentInfo::default()
            }),
            hardware: Some(HardwareInfo {
                wheel: Some(DeviceSummary {
                    name: "G923".into(),
                    vid: 0x046D,
                    pid: 0xC266,
                    force_feedback: true,
                    dev_type: 0x16,
                }),
                ..HardwareInfo::default()
            }),
            settings: vec![("general.enabled".into(), "1".into())],
            vehicle_name: "Quadra \"V-Tech\"".into(),
            axles_m: Some((1.4, 1.5)),
            ..CarMetadata::default()
        };
        let json = serde_json::to_string(&meta).unwrap();
        assert!(
            json.contains("\"name\":\"Quadra \\\"V-Tech\\\"\""),
            "{json}"
        );
        assert!(json.contains("\"rate_hz\":60"));
        assert!(json.contains("\"exe_file_version\":\"2.5.0.1\""));
        assert!(json.contains("\"NVIDIA GeForce RTX 4090\""));
        assert!(json.contains("\"vid\":\"046D\""));
        assert!(json.contains("\"general.enabled\":\"1\""));
        assert!(json.contains("\"axles_m\":[1.4,1.5]"));
    }
}
