//! The recording's `hardware` section: the controllers, the mapping, VR and XInput. No
//! serials.

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_hex_and_numbers() {
        let hardware = HardwareInfo {
            wheel: Some(DeviceSummary {
                name: "G923 \"TRUEFORCE\"".into(),
                vid: 0x046D,
                pid: 0xC266,
                force_feedback: true,
                dev_type: 0x16,
            }),
            ..HardwareInfo::default()
        };
        let hw = serde_json::to_string(&hardware).unwrap();
        assert!(
            hw.contains(r#""name":"G923 \"TRUEFORCE\"","vid":"046D""#),
            "{hw}"
        );
        assert!(hw.contains(r#""vid_dec":1133"#), "{hw}");
    }
}
