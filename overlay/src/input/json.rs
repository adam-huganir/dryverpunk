//! The overlay's own format: [`Recording`] as JSON. Any converter can write it; fields it leaves out
//! read as zero.

use std::path::Path;

use crate::recording::Recording;

pub fn load(path: &Path) -> Result<Recording, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_reader(std::io::BufReader::new(file))
        .map_err(|e| format!("{}: {e}", path.display()))
}
