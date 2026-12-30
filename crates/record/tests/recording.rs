use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use dryverpunk_record::drvp::{Handle, Schema, Ty, block, read};
use dryverpunk_record::recording::{Finished, Recording, Tick};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "dryverpunk_recording_test_{name}_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn schema() -> Schema {
    let mut s = Schema::rows("frame", "");
    s.add("speed", Ty::F32, "m/s", "");
    s
}

/// A recording and the owner of its one stream.
struct Drive {
    rec: Recording,
    frame: Option<Handle>,
    metas: u32,
}

impl Drive {
    fn new(dir: &Path) -> Self {
        Drive {
            rec: Recording::new(dir.to_owned(), "telemetry", "9.9.9"),
            frame: None,
            metas: 0,
        }
    }

    fn tick(
        &mut self,
        drive: usize,
        active: bool,
        meta_ready: bool,
        now: Instant,
    ) -> Option<Finished> {
        let step = self.rec.tick(Tick {
            enabled: true,
            drive,
            rate_hz: 60,
            active,
            meta_ready,
            now,
        });
        if let Some(sink) = step.opened {
            self.frame = Some(sink.register(&schema()));
        }
        if let (Some(sink), Some(frame)) = (step.row, &self.frame) {
            sink.row(frame, |w| w.f32(15.0));
        }
        if let Some(mut meta) = step.meta {
            self.metas += 1;
            meta.section("car", &serde_json::json!({"name": "Quadra"}));
            meta.write();
        }
        step.closed
    }
}

#[test]
fn records_rows_and_metadata_and_stops_when_the_drive_ends() {
    let dir = temp_dir("basic");
    let mut drive = Drive::new(&dir);
    let t0 = Instant::now();
    for (ms, ready) in [(0, false), (20, true), (25, true), (45, true)] {
        assert!(
            drive
                .tick(1, true, ready, t0 + Duration::from_millis(ms))
                .is_none()
        );
    }
    let done = drive
        .tick(0, true, false, t0 + Duration::from_millis(60))
        .expect("closed when the drive ended");
    // 0 ms, 20 ms and 45 ms are due at 60 Hz; 25 ms isn't.
    assert_eq!(done.rows, 3);
    assert!(done.error.is_none());
    assert_eq!(drive.metas, 1);

    let raw = fs::read(&done.path).unwrap();
    assert_eq!(raw.len() as u64, done.totals.bytes);
    let file = read::File::parse(&raw).unwrap();
    assert!(file.complete);
    let meta = file.meta.as_deref().unwrap();
    assert!(
        meta.starts_with(r#"{"recording":{"dryverpunk_version":"9.9.9","started_unix":"#),
        "{meta}"
    );
    assert!(
        meta.ends_with(r#""rate_hz":60},"car":{"name":"Quadra"}}"#),
        "{meta}"
    );
    let cols = block::columns(&[Ty::F32]);
    assert_eq!(file.rows(1, &cols).len(), 3);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn metadata_waits_for_its_values_until_the_settle_time() {
    let dir = temp_dir("settle");
    let mut drive = Drive::new(&dir);
    let t0 = Instant::now();
    for ms in (0..600).step_by(20) {
        drive.tick(1, true, false, t0 + Duration::from_millis(ms));
        assert_eq!(drive.metas, u32::from(ms >= 500), "at {ms} ms");
    }
    assert!(drive.rec.stop().is_some());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_new_drive_closes_the_first_file_and_starts_a_second() {
    let dir = temp_dir("switch");
    let mut drive = Drive::new(&dir);
    let t0 = Instant::now();
    assert!(drive.tick(10, true, true, t0).is_none());
    let first = drive
        .tick(20, true, true, t0 + Duration::from_millis(25))
        .expect("first drive closed");
    assert_eq!(first.rows, 1);
    let second = drive.rec.stop().expect("second drive closed");
    assert_eq!(second.rows, 1);
    assert_ne!(first.path, second.path);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn inactive_ticks_are_not_recorded() {
    let dir = temp_dir("paused");
    let mut drive = Drive::new(&dir);
    let t0 = Instant::now();
    drive.tick(1, true, true, t0);
    for ms in (20..2000).step_by(20) {
        drive.tick(1, false, true, t0 + Duration::from_millis(ms));
    }
    let done = drive.rec.stop().expect("closed");
    assert_eq!(done.rows, 1);
    assert!(done.error.is_none());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn no_file_opens_before_the_first_active_tick() {
    let dir = temp_dir("pending");
    let mut drive = Drive::new(&dir);
    let t0 = Instant::now();
    for ms in (0..2000).step_by(20) {
        drive.tick(1, false, false, t0 + Duration::from_millis(ms));
    }
    assert!(drive.rec.sink().is_none());
    assert!(drive.rec.stop().is_none());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_failed_open_is_not_retried_for_the_same_drive() {
    let dir = temp_dir("failed");
    let blocked = dir.join("not_a_dir");
    fs::write(&blocked, b"x").unwrap();
    let mut drive = Drive::new(&blocked.join("sub"));
    let t0 = Instant::now();
    for ms in (0..1000).step_by(20) {
        assert!(
            drive
                .tick(1, true, true, t0 + Duration::from_millis(ms))
                .is_none()
        );
        assert!(drive.frame.is_none());
        assert!(
            drive
                .rec
                .status_line()
                .is_some_and(|s| s.starts_with("err: open"))
        );
    }
    assert_eq!(drive.metas, 0);

    // A new drive clears the error and tries again (and fails again, in the same folder).
    drive.tick(2, false, true, t0 + Duration::from_secs(2));
    assert!(drive.rec.last_error().is_none());
    let _ = fs::remove_dir_all(&dir);
}
