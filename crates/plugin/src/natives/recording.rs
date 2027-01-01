//! The open `.drvp` recording's event streams and the CET mod's natives.
//!
//! Events: `log` (every plugin log line, `crate::log`), `setting` (a setting changed during the
//! drive) and `marker` (a hotkey acted, or the mark key was pressed, for lining a recording up
//! with a video).
//!
//! The CET window's record button, and the `cet` stream, which the CET mod fills with what only
//! it reads (the vehicle blackboard, script getters, motion it derives). The CET mod checks
//! [`recording_id`] each update; when it changes to a new file it declares its columns
//! ([`log_schema`]), then sends a row per update ([`log_row`]).
//!
//! Columns and values are separated by `\x1f`; a column is its name, then optionally `\x1e`
//! and its unit. A name starting with `$` is text; every other column is a number (empty or
//! unparsable is NaN).

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use dryverpunk_plumbing::paths;
use dryverpunk_plumbing::reveal::reveal;
use dryverpunk_record::drvp::{Handle, Schema, Sink, Ty, enumeration};
use dryverpunk_record::report;
use red4ext_rs::types::RedString;

use crate::log::Level;

const SEP: char = '\x1f';
const UNIT_SEP: char = '\x1e';

static RECORD_TOGGLE: AtomicBool = AtomicBool::new(false);

/// Ask the game-frame tick to start or stop a recording of this drive.
pub fn request_record_toggle() {
    RECORD_TOGGLE.store(true, Ordering::Relaxed);
}

/// Whether a start or stop was asked for since the last call.
pub fn take_record_toggle() -> bool {
    RECORD_TOGGLE.swap(false, Ordering::Relaxed)
}

/// `Dryverpunk_RecordToggle()`: start or stop a recording of this drive (debug tools on), as
/// the record key does.
pub fn record_toggle() {
    request_record_toggle();
}

struct Open {
    id: u32,
    sink: Sink,
    log: Handle,
    setting: Handle,
    marker: Handle,
    /// Presses of the mark input in this file.
    marks: u32,
    /// The `cet` stream, once declared, and which of its columns are text.
    cet: Option<(Handle, Vec<bool>)>,
}

fn event_schemas() -> [Schema; 3] {
    let mut log = Schema::events("log", "The plugin's log lines");
    log.add("level", enumeration(&Level::NAMES), "", "")
        .add("msg", Ty::Str, "", "");
    let mut setting = Schema::events("setting", "A setting changed during the recording");
    setting
        .add("key", Ty::Str, "", "")
        .add("value", Ty::Str, "", "");
    let mut marker = Schema::events(
        "marker",
        "A hotkey acted, or the mark key was pressed (to line the recording up with a video)",
    );
    marker.add("label", Ty::Str, "", "");
    [log, setting, marker]
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);

fn open() -> std::sync::MutexGuard<'static, Option<Open>> {
    OPEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Numbers each file, for [`recording_id`].
static FILES: AtomicU32 = AtomicU32::new(0);

/// The open file's sink, or `None`; set by the tick when a file opens or closes.
pub fn set_open(sink: Option<&Sink>) {
    *open() = sink.map(|sink| {
        let [log, setting, marker] = event_schemas().map(|s| sink.register(&s));
        Open {
            id: FILES.fetch_add(1, Ordering::Relaxed).wrapping_add(1).max(1),
            sink: sink.clone(),
            log,
            setting,
            marker,
            marks: 0,
            cet: None,
        }
    });
}

/// How often the Recordings section's file line is looked up again (it is drawn every frame).
const LAST_RECORDING_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

/// `Dryverpunk_LastRecording() -> String`: the newest recording's name and size, and whether
/// it is being recorded; "" when there is none. For the CET debug window's Recordings section.
pub fn last_recording() -> RedString {
    static CACHE: Mutex<Option<(std::time::Instant, String)>> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let now = std::time::Instant::now();
    if cache
        .as_ref()
        .is_none_or(|(at, _)| now.duration_since(*at) >= LAST_RECORDING_EVERY)
    {
        let text = newest_recording().map_or_else(String::new, |path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let kb = std::fs::metadata(&path).map_or(0, |m| m.len().div_ceil(1024));
            let open = if recording_id() != 0 {
                ", recording"
            } else {
                ""
            };
            format!("{name} ({kb} KB{open})")
        });
        *cache = Some((now, text));
    }
    RedString::from(cache.as_ref().map_or("", |(_, text)| text.as_str()))
}

/// `Dryverpunk_ShowLastRecording() -> String`: open Explorer with the newest recording
/// selected; what happened, for the window.
pub fn show_last_recording() -> RedString {
    let message = match newest_recording() {
        None => "no recording yet: record a drive first".to_string(),
        Some(path) => match reveal(&path) {
            Ok(()) => format!("shown in Explorer: {}", path.display()),
            Err(e) => e,
        },
    };
    RedString::from(message.as_str())
}

/// `Dryverpunk_MakeBugReport() -> String`: zip the newest recording and plugin log, and open
/// Explorer with the zip selected; what happened, for the window.
pub fn make_bug_report() -> RedString {
    let message = match make_report() {
        Ok(path) => match reveal(&path) {
            Ok(()) => format!("bug report zip shown in Explorer: {}", path.display()),
            Err(e) => format!("bug report zip written to {} ({e})", path.display()),
        },
        Err(e) => e,
    };
    RedString::from(message.as_str())
}

/// The newest recording (the open one while recording).
fn newest_recording() -> Option<PathBuf> {
    report::newest(&paths::out_dir(), "telemetry-", ".drvp")
}

/// Zip the newest recording and the newest plugin log (RED4ext names it after the plugin,
/// `dryverpunk_plugin-*.log`) next to the recordings.
fn make_report() -> Result<PathBuf, String> {
    let recording = newest_recording().ok_or("no recording yet: record a drive first")?;
    let log = report::newest(
        &paths::game_dir().join("red4ext/logs"),
        "dryverpunk",
        ".log",
    );
    let files: Vec<PathBuf> = std::iter::once(recording).chain(log).collect();
    report::make(&files, &paths::out_dir())
}

/// Record a plugin log line, if a file is open.
pub fn log_event(level: Level, msg: &str) {
    // Nothing in this module logs while holding the lock, so this can't wait on itself.
    if let Some(o) = open().as_ref() {
        o.sink.event(&o.log, |w| {
            w.int(level as i64);
            w.str(msg);
        });
    }
}

/// Record a setting's new value, if a file is open.
pub fn setting_event(key: &str, value: &str) {
    if let Some(o) = open().as_ref() {
        o.sink.event(&o.setting, |w| {
            w.str(key);
            w.str(value);
        });
    }
}

/// Record a marker, if a file is open.
pub fn marker(label: &str) {
    if let Some(o) = open().as_ref() {
        o.sink.event(&o.marker, |w| w.str(label));
    }
}

/// Record a press of the mark input. Returns its number in the file, counting from 1 like the
/// overlay's `--mark`, or `None` if no file is open.
pub fn mark() -> Option<u32> {
    marker("mark_key");
    let mut open = open();
    let file = open.as_mut()?;
    file.marks += 1;
    Some(file.marks)
}

/// `Dryverpunk_RecordingId() -> Int32`: a number for the open recording, new with each file;
/// 0 while none is open.
pub fn recording_id() -> i32 {
    open()
        .as_ref()
        .map_or(0, |o| i32::try_from(o.id).unwrap_or(i32::MAX))
}

/// The `cet` stream's schema from the CET mod's column list.
fn cet_schema(columns: &str) -> (Schema, Vec<bool>) {
    let mut schema = Schema::rows(
        "cet",
        "What the CET mod reads: the vehicle blackboard, script getters and derived motion",
    );
    let mut text = Vec::new();
    for column in columns.split(SEP).filter(|c| !c.is_empty()) {
        let (name, unit) = column.split_once(UNIT_SEP).unwrap_or((column, ""));
        let (name, is_text) = match name.strip_prefix('$') {
            Some(name) => (name, true),
            None => (name, false),
        };
        schema.add(name, if is_text { Ty::Str } else { Ty::F32 }, unit, "");
        text.push(is_text);
    }
    (schema, text)
}

/// `Dryverpunk_LogSchema(columns: String) -> Bool`: declare the `cet` stream's columns for the
/// open file. False when no file is open or this file already has them.
pub fn log_schema(columns: RedString) -> bool {
    let mut guard = open();
    let Some(o) = guard.as_mut() else {
        return false;
    };
    if o.cet.is_some() {
        return false;
    }
    let (schema, text) = cet_schema(&columns.to_string());
    o.cet = Some((o.sink.register(&schema), text));
    true
}

/// `Dryverpunk_LogRow(values: String)`: one row of the `cet` stream; missing values are NaN
/// (or empty text), extra ones are dropped.
pub fn log_row(values: RedString) {
    let guard = open();
    let Some((o, (handle, text))) = guard.as_ref().and_then(|o| Some((o, o.cet.as_ref()?))) else {
        return;
    };
    let values = values.to_string();
    let mut fields = values.split(SEP);
    o.sink.row(handle, |w| {
        for &is_text in text {
            let v = fields.next().unwrap_or("");
            if is_text {
                w.str(v);
            } else {
                w.f32(v.trim().parse().unwrap_or(f32::NAN));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cet_columns_parse_names_units_and_text() {
        let (s, text) = cet_schema("dt\x1ems\x1f$surface\x1fbb RPMValue\x1f");
        let names: Vec<_> = s.channels.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["dt", "surface", "bb RPMValue"]);
        assert_eq!(s.channels[0].unit, "ms");
        assert_eq!(s.channels[1].ty, Ty::Str);
        assert_eq!(text, [false, true, false]);
    }
}
