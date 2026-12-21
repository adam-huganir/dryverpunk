//! The recording's `environment` section: the game, the PC and its mods. No machine names,
//! user names or serials.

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

/// `n` as four uppercase hex digits, as Windows shows VIDs and PIDs.
fn hex4<S: Serializer>(n: &u32, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&format!("{n:04X}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_hex() {
        let environment = EnvironmentInfo {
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
        };
        let env = serde_json::to_string(&environment).unwrap();
        assert!(env.contains(r#""exe_file_version":"2.5.0.1""#), "{env}");
        assert!(env.contains(r#""vendor_id":"10DE""#), "{env}");
    }
}
