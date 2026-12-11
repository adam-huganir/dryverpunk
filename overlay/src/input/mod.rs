//! Reading a recording into [`Recording`]. Each format is a module with a `load` function; the file
//! extension picks it. A new capture format adds a module here and nothing else changes.

mod cet_csv;
mod drvp;
mod json;

use std::path::Path;

use crate::recording::Recording;

pub fn load(path: &Path) -> Result<Recording, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut recording = match ext.as_str() {
        "json" => json::load(path)?,
        "csv" => cet_csv::load(path)?,
        "drvp" => drvp::load(path)?,
        _ => {
            return Err(format!(
                "{}: unknown recording format (expected .drvp, the plugin's recording, .json, the \
                 overlay's own format, or .csv, the CET mod's telemetry CSV)",
                path.display()
            ));
        }
    };
    if recording.meta.source.is_empty() {
        recording.meta.source = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
    }
    if recording.frames.len() < 2 {
        return Err(format!("{}: fewer than two frames", path.display()));
    }
    if recording.frames.windows(2).any(|w| w[1].t < w[0].t) {
        return Err(format!("{}: frame times go backwards", path.display()));
    }
    Ok(recording)
}
