//! Per-drive `.drvp` recordings (`debug.telemetry_dump`), see `docs/design/drvp-format.md`.
//!
//! A file opens on the first driving (active, unpaused) frame in a vehicle and closes when
//! the player leaves or switches vehicles, the setting goes off, or the plugin unloads. The
//! `frame` stream gets a row on each paced active frame; other streams and events go through
//! [`Recorder::sink`] while a file is open. The metadata chunk is written once the car's data
//! is ready, or [`SETTLE_WAIT`] after the file opened. After a failed open or write nothing
//! more is recorded for that vehicle and the error stays on the status line.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::Pacer;
use super::frame::Frame;
use super::metadata::CarMetadata;
use dryverpunk_record::drvp::{Handle, Session, Sink, Stream, Totals};

/// Max wait for car metadata (CET TweakDB + `wheel_phys` chassis) before writing it anyway.
pub const SETTLE_WAIT: Duration = Duration::from_millis(500);

/// Summary returned when a recording closes.
#[derive(Clone, Debug)]
pub struct FinishedDump {
    pub path: PathBuf,
    /// `frame` rows written.
    pub frames: u64,
    pub totals: Totals,
    /// Why the recording ended early (a failed write or flush); `None` when it was saved whole.
    pub error: Option<String>,
}

struct Open {
    vehicle: usize,
    session: Session,
    frame: Handle,
    opened_at: Instant,
    meta_written: bool,
    frames: u64,
}

enum State {
    Idle,
    /// In a vehicle, waiting for the first active frame to open the file.
    Waiting {
        vehicle: usize,
    },
    Open(Box<Open>),
    /// Opening or writing the file failed; nothing more is recorded until the vehicle changes.
    Failed {
        vehicle: usize,
    },
}

/// Opens, feeds and closes per-drive `.drvp` files.
pub struct Recorder {
    state: State,
    pacer: Pacer,
    file_seq: u32,
    last_error: Option<String>,
    frames_taken: u64,
}

impl Default for Recorder {
    fn default() -> Self {
        Self::new()
    }
}

impl Recorder {
    pub fn new() -> Self {
        Self {
            state: State::Idle,
            pacer: Pacer::default(),
            file_seq: 0,
            last_error: None,
            frames_taken: 0,
        }
    }

    /// How many frames [`Recorder::tick`] has recorded since it was made. A caller that
    /// latches short events into its frames clears them once this count moves.
    pub fn frames_taken(&self) -> u64 {
        self.frames_taken
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// A number for the open file, new with each file; `None` while none is open.
    pub fn file_id(&self) -> Option<u32> {
        matches!(self.state, State::Open(_)).then_some(self.file_seq)
    }

    /// The open file's sink, for other streams and events.
    pub fn sink(&self) -> Option<&Sink> {
        match &self.state {
            State::Open(open) => Some(open.session.sink()),
            _ => None,
        }
    }

    /// Close any open recording and return its summary.
    pub fn stop(&mut self) -> Option<FinishedDump> {
        match std::mem::replace(&mut self.state, State::Idle) {
            State::Open(open) => {
                let done = finish(*open);
                if done.error.is_some() {
                    self.last_error.clone_from(&done.error);
                }
                Some(done)
            }
            State::Idle | State::Waiting { .. } | State::Failed { .. } => None,
        }
    }

    /// Advance the recorder by one frame.
    ///
    /// - When `enabled` is false or `vehicle == 0`, closes any open file and returns it.
    /// - When `vehicle` changes, closes the previous file; the next one opens on the first
    ///   active frame.
    /// - `build_metadata` is called once per file, when its metadata is written.
    #[allow(clippy::too_many_arguments)]
    pub fn tick<F>(
        &mut self,
        enabled: bool,
        vehicle: usize,
        rate_hz: u16,
        frame: &Frame,
        metadata_ready: bool,
        out_dir: &Path,
        now: Instant,
        build_metadata: F,
    ) -> Option<FinishedDump>
    where
        F: FnOnce(u64) -> CarMetadata,
    {
        let rate_hz = rate_hz.clamp(1, 240);
        if !enabled || vehicle == 0 {
            return self.stop();
        }

        let mut finished = None;
        let current = match &self.state {
            State::Idle => None,
            State::Waiting { vehicle } | State::Failed { vehicle } => Some(*vehicle),
            State::Open(open) => Some(open.vehicle),
        };
        if current != Some(vehicle) {
            finished = self.stop();
            self.last_error = None;
            self.pacer.reset();
            self.state = State::Waiting { vehicle };
        }

        let due = frame.active && self.pacer.due(now, rate_hz);
        if due && matches!(self.state, State::Waiting { .. }) {
            self.open(vehicle, out_dir, now);
        }

        if let State::Open(open) = &mut self.state {
            if open.session.sink().stopped() {
                // The writer thread hit a write error.
                let State::Open(open) = std::mem::replace(&mut self.state, State::Idle) else {
                    unreachable!()
                };
                let done = finish(*open);
                self.last_error = Some(done.error.clone().unwrap_or_else(|| "write".into()));
                self.state = State::Failed { vehicle };
                return finished.or(Some(done));
            }
            if due {
                open.session.sink().write(&open.frame, frame);
                open.frames += 1;
                self.frames_taken += 1;
            }
            if !open.meta_written
                && (metadata_ready || now.saturating_duration_since(open.opened_at) >= SETTLE_WAIT)
            {
                open.meta_written = true;
                let unix = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                let meta = CarMetadata {
                    rate_hz,
                    ..build_metadata(unix)
                };
                open.session.sink().meta(meta.to_json());
            }
        }

        finished
    }

    fn open(&mut self, vehicle: usize, out_dir: &Path, now: Instant) {
        let unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        self.file_seq = self.file_seq.wrapping_add(1);
        let path = unique_path(out_dir, unix, self.file_seq);
        match Session::create(&path) {
            Ok(session) => {
                let frame = session.sink().register(&Frame::schema());
                self.last_error = None;
                self.state = State::Open(Box::new(Open {
                    vehicle,
                    session,
                    frame,
                    opened_at: now,
                    meta_written: false,
                    frames: 0,
                }));
            }
            Err(e) => {
                self.last_error = Some(format!("open: {e}"));
                self.state = State::Failed { vehicle };
            }
        }
    }

    /// Short status text for the overlay when recording or on error; `None` when idle.
    pub fn status_line(&self) -> Option<String> {
        match &self.state {
            State::Idle | State::Waiting { .. } | State::Failed { .. } => {
                self.last_error.as_ref().map(|e| format!("err: {e}"))
            }
            State::Open(open) => {
                let name = open
                    .session
                    .path()
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("telemetry.drvp");
                let dropped = open.session.sink().dropped();
                Some(if dropped > 0 {
                    format!("{name} ({} frames, {dropped} dropped)", open.frames)
                } else {
                    format!("{name} ({} frames)", open.frames)
                })
            }
        }
    }
}

fn finish(open: Open) -> FinishedDump {
    let path = open.session.path().to_owned();
    let (totals, error) = open.session.close();
    FinishedDump {
        path,
        frames: open.frames,
        totals,
        error: error.map(|e| format!("write: {e}")),
    }
}

fn unique_path(out_dir: &Path, unix: u64, seq: u32) -> PathBuf {
    let base = out_dir.join(format!("telemetry-{unix}.drvp"));
    if !base.exists() {
        base
    } else {
        out_dir.join(format!("telemetry-{unix}-{seq}.drvp"))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use dryverpunk_record::drvp::{block, read};

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "dryverpunk_recorder_test_{name}_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn driving() -> Frame {
        Frame {
            active: true,
            speed: 15.0,
            gear: 2,
            ..Frame::default()
        }
    }

    fn meta(unix: u64) -> CarMetadata {
        CarMetadata {
            started_unix: unix,
            vehicle_name: "Quadra".into(),
            ..CarMetadata::default()
        }
    }

    fn frame_cols() -> Vec<block::Col> {
        let tys: Vec<_> = Frame::schema().channels.into_iter().map(|c| c.ty).collect();
        block::columns(&tys)
    }

    #[test]
    fn records_frames_and_metadata_and_stops_on_vehicle_exit() {
        let dir = temp_dir("basic");
        let mut rec = Recorder::new();
        let t0 = Instant::now();
        let frame = driving();
        for (ms, ready) in [(0, false), (20, true), (25, true), (45, true)] {
            let at = t0 + Duration::from_millis(ms);
            assert!(
                rec.tick(true, 1, 60, &frame, ready, &dir, at, meta)
                    .is_none()
            );
        }
        let done = rec
            .tick(
                true,
                0,
                60,
                &frame,
                false,
                &dir,
                t0 + Duration::from_millis(60),
                meta,
            )
            .expect("recording closed on exit");
        // 0 ms, 20 ms and 45 ms are due at 60 Hz; 25 ms isn't.
        assert_eq!(done.frames, 3);
        assert!(done.error.is_none());

        let raw = fs::read(&done.path).unwrap();
        assert_eq!(raw.len() as u64, done.totals.bytes);
        let file = read::File::parse(&raw).unwrap();
        assert!(file.complete);
        let meta = file.meta.clone().unwrap();
        assert!(meta.contains("\"name\":\"Quadra\""), "{meta}");
        assert!(meta.contains("\"rate_hz\":60"), "{meta}");
        assert!(
            file.schemas
                .iter()
                .any(|s| s.contains("\"name\":\"frame\""))
        );
        assert_eq!(file.rows(1, &frame_cols()).len(), 3);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn metadata_waits_for_the_car_until_the_settle_time() {
        let dir = temp_dir("settle");
        let mut rec = Recorder::new();
        let t0 = Instant::now();
        let mut built = 0;
        for ms in (0..600).step_by(20) {
            let at = t0 + Duration::from_millis(ms);
            rec.tick(true, 1, 60, &driving(), false, &dir, at, |u| {
                built += 1;
                assert!(ms >= 500, "built at {ms} ms");
                meta(u)
            });
        }
        assert_eq!(built, 1);
        assert!(rec.stop().is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn switching_vehicles_closes_first_and_starts_second() {
        let dir = temp_dir("switch");
        let mut rec = Recorder::new();
        let t0 = Instant::now();
        let frame = driving();
        assert!(
            rec.tick(true, 10, 60, &frame, true, &dir, t0, meta)
                .is_none()
        );
        let first = rec
            .tick(
                true,
                20,
                60,
                &frame,
                true,
                &dir,
                t0 + Duration::from_millis(25),
                meta,
            )
            .expect("first car closed");
        assert_eq!(first.frames, 1);
        let second = rec.stop().expect("second car closed");
        assert_eq!(second.frames, 1);
        assert_ne!(first.path, second.path);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn paused_frames_are_not_recorded() {
        let dir = temp_dir("paused");
        let mut rec = Recorder::new();
        let t0 = Instant::now();
        rec.tick(true, 1, 60, &driving(), true, &dir, t0, meta);
        for ms in (20..2000).step_by(20) {
            let at = t0 + Duration::from_millis(ms);
            rec.tick(true, 1, 60, &Frame::default(), true, &dir, at, meta);
        }
        let done = rec.stop().expect("closed");
        assert_eq!(done.frames, 1);
        assert!(done.error.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_file_is_opened_before_the_first_active_frame() {
        let dir = temp_dir("pending_paused");
        let mut rec = Recorder::new();
        let t0 = Instant::now();
        for ms in (0..2000).step_by(20) {
            let at = t0 + Duration::from_millis(ms);
            rec.tick(true, 1, 60, &Frame::default(), false, &dir, at, meta);
        }
        assert!(rec.sink().is_none());
        assert!(rec.stop().is_none());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_open_is_not_retried_for_the_same_vehicle() {
        let dir = temp_dir("failed");
        let blocked = dir.join("not_a_dir");
        fs::write(&blocked, b"x").unwrap();
        let mut rec = Recorder::new();
        let t0 = Instant::now();
        let frame = driving();
        let mut opens = 0;
        for ms in (0..1000).step_by(20) {
            let at = t0 + Duration::from_millis(ms);
            let done = rec.tick(
                true,
                1,
                60,
                &frame,
                true,
                &blocked.join("sub"),
                at,
                |unix| {
                    opens += 1;
                    meta(unix)
                },
            );
            assert!(done.is_none());
            assert!(
                rec.status_line()
                    .is_some_and(|s| s.starts_with("err: open"))
            );
        }
        assert_eq!(opens, 0);
        assert!(matches!(rec.state, State::Failed { vehicle: 1 }));

        rec.tick(
            true,
            2,
            60,
            &frame,
            true,
            &dir,
            t0 + Duration::from_secs(2),
            meta,
        );
        assert!(rec.last_error().is_none());
        assert!(rec.stop().is_some());
        let _ = fs::remove_dir_all(&dir);
    }
}
