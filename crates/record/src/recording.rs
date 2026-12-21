//! When a drive's `.drvp` file opens and closes. The streams' owners fill it, told by each
//! tick's [`Step`].
//!
//! A file opens on the first paced active tick of a drive and closes when the drive ends or
//! changes, recording turns off, or [`Recording::stop`]. The metadata is due once per file,
//! when it's ready or [`SETTLE_WAIT`] after the file opened. After a failed open or write
//! nothing more is recorded for that drive, and the error stays on the status line.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use dryverpunk_logic::time::Pacer;

use serde::Serialize;

use crate::drvp::{Meta, Session, Sink, Totals};

/// Longest wait for the metadata to be ready before it's due anyway.
pub const SETTLE_WAIT: Duration = Duration::from_millis(500);

/// A closed file.
#[derive(Clone, Debug)]
pub struct Finished {
    pub path: PathBuf,
    /// Paced rows due while it was open.
    pub rows: u64,
    pub totals: Totals,
    /// Why it ended early (a failed write); `None` when it was saved whole.
    pub error: Option<String>,
}

/// This tick's state, for [`Recording::tick`].
#[derive(Clone, Copy, Debug)]
pub struct Tick {
    pub enabled: bool,
    /// What's recorded (the player's car); 0 for nothing. A change starts a new file.
    pub drive: usize,
    pub rate_hz: u16,
    /// Driving now: the file opens on the first such row.
    pub active: bool,
    pub meta_ready: bool,
    pub now: Instant,
}

/// What happened this tick, for the streams' owners, in this order.
#[derive(Default)]
pub struct Step<'a> {
    pub closed: Option<Finished>,
    /// A new file: register streams.
    pub opened: Option<&'a Sink>,
    /// A row is due: each row stream writes one.
    pub row: Option<&'a Sink>,
    /// The metadata is due, once per file. It holds the `recording` section; owners add
    /// theirs and write it.
    pub meta: Option<Meta<'a>>,
}

/// The `recording` section of the metadata.
#[derive(Serialize)]
struct RecordingMeta {
    dryverpunk_version: &'static str,
    started_unix: u64,
    rate_hz: u16,
}

struct Open {
    drive: usize,
    session: Session,
    opened_at: Instant,
    opened_unix: u64,
    meta_written: bool,
    rows: u64,
}

enum State {
    Idle,
    /// Waiting for the drive's first active row to open the file.
    Waiting {
        drive: usize,
    },
    Open(Box<Open>),
    /// Opening or writing failed; nothing more until the drive changes.
    Failed {
        drive: usize,
    },
}

/// Opens and closes a `.drvp` file per drive, `<prefix>-<unix>.drvp` in its folder.
pub struct Recording {
    state: State,
    pacer: Pacer,
    dir: PathBuf,
    prefix: &'static str,
    version: &'static str,
    file_seq: u32,
    last_error: Option<String>,
    rows_taken: u64,
}

impl Recording {
    /// `version` is the mod's, for the `recording` section.
    pub fn new(dir: PathBuf, prefix: &'static str, version: &'static str) -> Self {
        Self {
            state: State::Idle,
            pacer: Pacer::default(),
            dir,
            prefix,
            version,
            file_seq: 0,
            last_error: None,
            rows_taken: 0,
        }
    }

    /// Rows due since it was made. A caller that latches short events into its rows clears
    /// them once this moves.
    pub fn rows_taken(&self) -> u64 {
        self.rows_taken
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// The open file's sink.
    pub fn sink(&self) -> Option<&Sink> {
        match &self.state {
            State::Open(open) => Some(open.session.sink()),
            _ => None,
        }
    }

    /// Close any open file.
    pub fn stop(&mut self) -> Option<Finished> {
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

    pub fn tick(&mut self, tick: Tick) -> Step<'_> {
        if !tick.enabled || tick.drive == 0 {
            return Step {
                closed: self.stop(),
                ..Step::default()
            };
        }

        let mut closed = None;
        let current = match &self.state {
            State::Idle => None,
            State::Waiting { drive } | State::Failed { drive } => Some(*drive),
            State::Open(open) => Some(open.drive),
        };
        if current != Some(tick.drive) {
            closed = self.stop();
            self.last_error = None;
            self.pacer.reset();
            self.state = State::Waiting { drive: tick.drive };
        }

        let due = tick.active && self.pacer.due(tick.now, tick.rate_hz);
        let mut opened = false;
        if due && matches!(self.state, State::Waiting { .. }) {
            opened = self.open(tick.drive, tick.now);
        }

        let (mut row, mut meta) = (false, None);
        if let State::Open(open) = &mut self.state {
            if open.session.sink().stopped() {
                // The writer thread hit a write error.
                let State::Open(open) = std::mem::replace(&mut self.state, State::Idle) else {
                    unreachable!()
                };
                let done = finish(*open);
                self.last_error = Some(done.error.clone().unwrap_or_else(|| "write".into()));
                self.state = State::Failed { drive: tick.drive };
                return Step {
                    closed: closed.or(Some(done)),
                    ..Step::default()
                };
            }
            if due {
                open.rows += 1;
                self.rows_taken += 1;
                row = true;
            }
            if !open.meta_written
                && (tick.meta_ready
                    || tick.now.saturating_duration_since(open.opened_at) >= SETTLE_WAIT)
            {
                open.meta_written = true;
                meta = Some(RecordingMeta {
                    dryverpunk_version: self.version,
                    started_unix: open.opened_unix,
                    rate_hz: tick.rate_hz,
                });
            }
        }

        let sink = self.sink();
        Step {
            closed,
            opened: sink.filter(|_| opened),
            row: sink.filter(|_| row),
            meta: sink.zip(meta).map(|(sink, recording)| {
                let mut meta = Meta::new(sink);
                meta.section("recording", &recording);
                meta
            }),
        }
    }

    /// Whether the file opened.
    fn open(&mut self, drive: usize, now: Instant) -> bool {
        let unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        self.file_seq = self.file_seq.wrapping_add(1);
        let path = unique_path(&self.dir, self.prefix, unix, self.file_seq);
        match Session::create(&path) {
            Ok(session) => {
                self.last_error = None;
                self.state = State::Open(Box::new(Open {
                    drive,
                    session,
                    opened_at: now,
                    opened_unix: unix,
                    meta_written: false,
                    rows: 0,
                }));
                true
            }
            Err(e) => {
                self.last_error = Some(format!("open: {e}"));
                self.state = State::Failed { drive };
                false
            }
        }
    }

    /// Short status text while recording or after an error; `None` when idle.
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
                    .unwrap_or(self.prefix);
                let dropped = open.session.sink().dropped();
                Some(if dropped > 0 {
                    format!("{name} ({} frames, {dropped} dropped)", open.rows)
                } else {
                    format!("{name} ({} frames)", open.rows)
                })
            }
        }
    }
}

fn finish(open: Open) -> Finished {
    let path = open.session.path().to_owned();
    let (totals, error) = open.session.close();
    Finished {
        path,
        rows: open.rows,
        totals,
        error: error.map(|e| format!("write: {e}")),
    }
}

fn unique_path(dir: &Path, prefix: &str, unix: u64, seq: u32) -> PathBuf {
    let base = dir.join(format!("{prefix}-{unix}.drvp"));
    if base.exists() {
        dir.join(format!("{prefix}-{unix}-{seq}.drvp"))
    } else {
        base
    }
}
