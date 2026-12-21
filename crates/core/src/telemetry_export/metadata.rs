//! The one-time metadata of a `.drvp` recording (its meta chunk): the game and mod versions,
//! the PC, the controllers and mapping, the settings and the car. No machine names, user
//! names or serials.

use std::fmt::Write as _;

use dryverpunk_record::drvp::json;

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
            "{{\"dryverpunk_version\":{},\"started_unix\":{},\"rate_hz\":{},",
            json::str(&self.dryverpunk_version),
            self.started_unix,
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
                let _ = write!(s, "{}:{}", json::str(k), json::str(v));
            }
            s.push_str("},");
        }
        s.push_str("\"vehicle\":{");
        let _ = write!(
            s,
            "\"name\":{},\"record\":{},\"bike\":{},\"mass_kg\":{},\"rpm_idle\":{},\"rpm_max\":{},\"gear_count\":{},",
            json::str(&self.vehicle_name),
            json::str(&self.vehicle_record),
            self.bike,
            json::f32(self.mass_kg),
            json::f32(self.rpm_idle),
            json::f32(self.rpm_max),
            self.gear_count,
        );
        let _ = write!(
            s,
            "\"max_wheel_turn_deg\":{},\"axles_m\":{},\"tire_radius_m\":{},\"suspension_max_travel_m\":{},",
            json::opt_f32(self.max_wheel_turn_deg),
            match self.axles_m {
                Some((f, r)) => format!("[{},{}]", json::f32(f), json::f32(r)),
                None => "null".into(),
            },
            json::f32_slice(&self.tire_radius_m),
            json::f32_slice(&self.suspension_max_travel_m),
        );
        let _ = writeln!(
            s,
            "\"gear_min_speeds_mps\":{},\"gear_max_speeds_mps\":{},\"gear_max_rpms\":{}}}}}",
            json::f32_slice(&self.gear_min_speeds_mps),
            json::f32_slice(&self.gear_max_speeds_mps),
            json::f32_slice(&self.gear_max_rpms),
        );
        s
    }
}

fn write_env_json(s: &mut String, env: &EnvironmentInfo) {
    let _ = write!(
        s,
        "{{\"exe_name\":{},\"exe_file_version\":{},\"exe_product_version\":{},\"system\":{{\"os\":{},\"cpu\":{},\"logical_cores\":{},\"ram_mb\":{},\"gpus\":[",
        json::str(&env.exe_name),
        json::opt_str(env.exe_file_version.as_deref()),
        json::opt_str(env.exe_product_version.as_deref()),
        json::str(&env.system.os),
        json::str(&env.system.cpu),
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
            json::str(&g.name),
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
            json::str(&e.name),
            json::opt_str(e.version.as_deref()),
            json::opt_str(e.path.as_deref()),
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
        s.push_str(&json::str(v));
    }
    s.push(']');
}

fn write_device_json(s: &mut String, d: &DeviceSummary) {
    let _ = write!(
        s,
        "{{\"name\":{},\"vid\":\"{:04X}\",\"pid\":\"{:04X}\",\"vid_dec\":{},\"pid_dec\":{},\"force_feedback\":{},\"dev_type\":{}}}",
        json::str(&d.name),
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
                json::str(&m.profile),
                m.verified,
                json::f32(m.rotation_deg),
                json::f32(m.steer_range),
                m.steer_axis,
                m.throttle_axis,
                m.brake_axis,
                json::opt_usize(m.clutch_axis),
                m.pedals_released_at_max[0],
                m.pedals_released_at_max[1],
                m.pedals_released_at_max[2],
                m.clutch_as_brake,
                m.separate_pedals,
                json::f32(m.force_sign),
                json::opt_usize(m.shifter_reverse_button),
                json::opt_usize(m.shifter_first_gear_button),
                json::opt_usize(m.handbrake_button),
                json::opt_usize(m.upshift_button),
                json::opt_usize(m.downshift_button),
                json::opt_usize(m.ffb_toggle_button),
                json::opt_usize(m.gearbox_toggle_button),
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
        let json = meta.to_json();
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
