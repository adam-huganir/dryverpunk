//! Triage file: things found in game that need a decision, such as a surface material the
//! road texture has no value for. Each is written once per session (by key) to
//! `triage.txt` in the CET mod's folder, next to the telemetry CSVs, appended across
//! sessions. Lines: `<unix time>  <key>  <message>`.

use std::collections::HashSet;
use std::io::Write;
use std::sync::Mutex;

static SEEN: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Record `message` under `key`, once per session. Write failures are ignored.
pub fn report(key: &str, message: impl FnOnce() -> String) {
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if !seen
        .get_or_insert_with(HashSet::new)
        .insert(key.to_string())
    {
        return;
    }
    if cfg!(test) {
        return;
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let path = crate::memscan::out_dir().join("triage.txt");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "{stamp}  {key}  {}", message());
    }
}
