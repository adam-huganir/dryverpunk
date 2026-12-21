//! Triage file: things found in game that need a decision, such as a surface material the
//! road texture has no value for. Each is written once per session (by kind and name) to
//! `triage.txt` in the CET mod's folder, next to the `.drvp` recordings, appended across
//! sessions. Lines: `<unix time>  <kind> <name>  <message>`. Only with the debug tools on
//! (`debug.enabled`).
//!
//! A report can come every FFB tick (a wheel on an unlisted material), so an already seen
//! one costs a lock and a lookup, no allocation, and the file is written outside the lock.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::sync::Mutex;

/// Names seen this session, by kind.
static SEEN: Mutex<Option<HashMap<&'static str, HashSet<String>>>> = Mutex::new(None);

/// Record `message` for `name` of `kind` (e.g. "surface"), once per session. Write failures
/// are ignored.
pub fn report(kind: &'static str, name: &str, message: impl FnOnce() -> String) {
    // A debug tool: nothing is noted with them off, so turning them on reports from then.
    if !cfg!(test) && !crate::settings::get().debug {
        return;
    }
    {
        let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        let names = seen
            .get_or_insert_with(HashMap::new)
            .entry(kind)
            .or_default();
        if names.contains(name) {
            return;
        }
        names.insert(name.to_string());
    }
    if cfg!(test) {
        return;
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let path = dryverpunk_plumbing::paths::out_dir().join("triage.txt");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "{stamp}  {kind} {name}  {}", message());
    }
}
