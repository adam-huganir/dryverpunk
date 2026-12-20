//! A `.drvp` file being written: a [`Session`] owns the file and a writer thread; [`Sink`]
//! handles (cheap to clone, usable from any thread) register streams and send rows and events.
//!
//! Producers never touch the disk or the compressor: a row is built on the caller's thread
//! and queued, and the writer thread groups rows into blocks (one per stream at least each
//! [`BLOCK_TIME`] or [`BLOCK_ROWS`]), compresses them and writes them. When more than
//! [`QUEUE_LIMIT`] bytes are waiting, rows and events are dropped and counted instead.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::block::{self, Col};
use super::row::{FieldWriter, Mode, Stream, Strings, put_varint};
use super::schema::{Kind, Schema, Ty};
use super::{FILE_MAGIC, VERSION, chunk};

/// Most time a row waits before its block is written.
pub const BLOCK_TIME: Duration = Duration::from_secs(1);
/// Most rows in a block.
pub const BLOCK_ROWS: usize = 4096;
/// Most bytes queued for the writer thread before new rows and events are dropped.
pub const QUEUE_LIMIT: usize = 16 << 20;
/// Deflate level (`0..=10`): low, so a block costs the writer thread little.
const LEVEL: u8 = 3;

/// The built-in stream that defines row strings: `id` (`u16`), `text`.
pub const STRINGS_STREAM: u32 = 0;

enum Msg {
    Schema {
        id: u32,
        json: String,
        cols: Option<Vec<Col>>,
        name: String,
    },
    Row {
        id: u32,
        bytes: Vec<u8>,
    },
    Event(Vec<u8>),
    Meta(String),
    Close,
}

struct Shared {
    tx: Sender<Msg>,
    start: Instant,
    queued: AtomicUsize,
    dropped: AtomicU64,
    next_id: AtomicU32,
    strings: Mutex<Strings>,
    /// Set when the writer thread stops (an error or close): nothing more is sent.
    stopped: AtomicBool,
}

/// A registered stream: what [`Sink::row`] and [`Sink::event`] need to write to it.
#[derive(Clone, Debug)]
pub struct Handle {
    id: u32,
    kind: Kind,
    tys: Arc<[Ty]>,
}

impl Handle {
    pub fn id(&self) -> u32 {
        self.id
    }
}

/// Sends streams, rows and events to an open [`Session`].
#[derive(Clone)]
pub struct Sink {
    shared: Arc<Shared>,
}

impl std::fmt::Debug for Sink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sink").finish_non_exhaustive()
    }
}

impl Sink {
    /// Microseconds since the file opened.
    pub fn now_us(&self) -> u64 {
        u64::try_from(self.shared.start.elapsed().as_micros()).unwrap_or(u64::MAX)
    }

    /// Rows and events dropped because the writer thread fell behind.
    pub fn dropped(&self) -> u64 {
        self.shared.dropped.load(Ordering::Relaxed)
    }

    /// Whether the writer thread has stopped (closed, or a write failed).
    pub fn stopped(&self) -> bool {
        self.shared.stopped.load(Ordering::Relaxed)
    }

    /// Add a stream to the file. Its schema is written before any of its rows or events.
    pub fn register(&self, schema: &Schema) -> Handle {
        let id = self.shared.next_id.fetch_add(1, Ordering::Relaxed);
        let tys: Arc<[Ty]> = schema.channels.iter().map(|c| c.ty.clone()).collect();
        let cols = (schema.kind == Kind::Rows).then(|| block::columns(&tys));
        let _ = self.shared.tx.send(Msg::Schema {
            id,
            json: schema.to_json(id),
            cols,
            name: schema.name.clone(),
        });
        Handle {
            id,
            kind: schema.kind,
            tys,
        }
    }

    /// Register a [`Stream`] type's schema.
    pub fn register_stream<S: Stream>(&self) -> Handle {
        self.register(&S::schema())
    }

    fn room(&self) -> bool {
        if self.stopped() {
            return false;
        }
        if self.shared.queued.load(Ordering::Relaxed) > QUEUE_LIMIT {
            self.shared.dropped.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        true
    }

    fn send(&self, msg: Msg, len: usize) {
        self.shared.queued.fetch_add(len, Ordering::Relaxed);
        if self.shared.tx.send(msg).is_err() {
            self.shared.queued.fetch_sub(len, Ordering::Relaxed);
        }
    }

    /// Write one row of `handle`'s stream, stamped now: `f` writes every channel in order.
    pub fn row(&self, handle: &Handle, f: impl FnOnce(&mut FieldWriter<'_>)) {
        debug_assert_eq!(handle.kind, Kind::Rows);
        if !self.room() {
            return;
        }
        let row_len: usize = handle.tys.iter().map(Ty::width).sum();
        let mut bytes = Vec::with_capacity(8 + row_len);
        bytes.extend_from_slice(&self.now_us().to_le_bytes());
        let mut w = FieldWriter::new(
            &handle.tys,
            &mut bytes,
            Mode::Row,
            Some(&self.shared.strings),
        );
        f(&mut w);
        debug_assert_eq!(w.written(), handle.tys.len(), "every channel written");
        // A row the closure left short is padded, so the block stays aligned.
        bytes.resize(8 + row_len, 0);
        let len = bytes.len();
        self.send(
            Msg::Row {
                id: handle.id,
                bytes,
            },
            len,
        );
    }

    /// Write one row of a [`Stream`].
    pub fn write<S: Stream>(&self, handle: &Handle, value: &S) {
        self.row(handle, |w| value.write(w));
    }

    /// Write one event of `handle`'s stream, stamped now: `f` writes every field in order.
    pub fn event(&self, handle: &Handle, f: impl FnOnce(&mut FieldWriter<'_>)) {
        debug_assert_eq!(handle.kind, Kind::Events);
        if !self.room() {
            return;
        }
        let mut bytes = Vec::with_capacity(32);
        put_varint(&mut bytes, u64::from(handle.id));
        put_varint(&mut bytes, self.now_us());
        let mut w = FieldWriter::new(&handle.tys, &mut bytes, Mode::Event, None);
        f(&mut w);
        debug_assert_eq!(w.written(), handle.tys.len(), "every field written");
        let len = bytes.len();
        self.send(Msg::Event(bytes), len);
    }

    /// Write the file's metadata (JSON). A file has at most one; later ones are ignored.
    pub fn meta(&self, json: String) {
        let _ = self.shared.tx.send(Msg::Meta(json));
    }
}

/// What a closed file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// Rows written per stream name, in registration order.
    pub rows: Vec<(String, u64)>,
    pub events: u64,
    pub dropped: u64,
    pub bytes: u64,
}

impl Totals {
    pub fn total_rows(&self) -> u64 {
        self.rows.iter().map(|(_, n)| n).sum()
    }
}

/// An open `.drvp` file.
pub struct Session {
    sink: Sink,
    path: PathBuf,
    thread: Option<JoinHandle<(Totals, Option<io::Error>)>>,
}

impl Session {
    /// Create the file at `path` (its folder too) and start its writer thread.
    pub fn create(path: &Path) -> io::Result<Session> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = BufWriter::new(File::create(path)?);
        out.write_all(&FILE_MAGIC)?;
        out.write_all(&VERSION.to_le_bytes())?;
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Shared {
            tx,
            start: Instant::now(),
            queued: AtomicUsize::new(0),
            dropped: AtomicU64::new(0),
            next_id: AtomicU32::new(STRINGS_STREAM + 1),
            strings: Mutex::new(Strings::default()),
            stopped: AtomicBool::new(false),
        });
        let sink = Sink {
            shared: Arc::clone(&shared),
        };
        let thread = thread::Builder::new()
            .name("dryverpunk drvp writer".into())
            .spawn(move || Writer::new(out, shared).run(&rx))?;
        Ok(Session {
            sink,
            path: path.to_owned(),
            thread: Some(thread),
        })
    }

    pub fn sink(&self) -> &Sink {
        &self.sink
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Write what is queued, end the file and wait for the writer thread.
    pub fn close(mut self) -> (Totals, Option<io::Error>) {
        self.finish()
    }

    fn finish(&mut self) -> (Totals, Option<io::Error>) {
        let _ = self.sink.shared.tx.send(Msg::Close);
        match self.thread.take().map(JoinHandle::join) {
            Some(Ok(done)) => done,
            Some(Err(_)) => (
                Totals::default(),
                Some(io::Error::other("drvp writer thread panicked")),
            ),
            None => (Totals::default(), None),
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.thread.is_some() {
            let _ = self.finish();
        }
    }
}

struct Buffered {
    name: String,
    cols: Vec<Col>,
    row_len: usize,
    data: Vec<u8>,
    rows: u64,
}

struct Writer {
    out: BufWriter<File>,
    shared: Arc<Shared>,
    streams: HashMap<u32, Buffered>,
    /// Registration order, for the totals.
    order: Vec<u32>,
    names: HashMap<u32, String>,
    events: u64,
    bytes: u64,
    meta_written: bool,
    error: Option<io::Error>,
}

impl Writer {
    fn new(out: BufWriter<File>, shared: Arc<Shared>) -> Self {
        Self {
            out,
            shared,
            streams: HashMap::new(),
            order: Vec::new(),
            names: HashMap::new(),
            events: 0,
            bytes: (FILE_MAGIC.len() + 2) as u64,
            meta_written: false,
            error: None,
        }
    }

    fn run(mut self, rx: &Receiver<Msg>) -> (Totals, Option<io::Error>) {
        let mut strings = Schema::events("strings", "Row text: each new string's id");
        strings
            .add("id", Ty::U16, "", "")
            .add("text", Ty::Str, "", "");
        self.chunk(chunk::SCHEMA, strings.to_json(STRINGS_STREAM).as_bytes());

        let mut last_flush = Instant::now();
        loop {
            let msg = rx.recv_timeout(BLOCK_TIME / 4);
            match msg {
                Ok(Msg::Close) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(msg) => self.handle(msg),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if last_flush.elapsed() >= BLOCK_TIME {
                last_flush = Instant::now();
                self.flush_all();
                if self.error.is_none()
                    && let Err(e) = self.out.flush()
                {
                    self.fail(e);
                }
            }
        }
        // Anything sent before the close.
        while let Ok(msg) = rx.try_recv() {
            if !matches!(msg, Msg::Close) {
                self.handle(msg);
            }
        }
        self.flush_all();
        let totals = self.totals();
        let end = format!(
            "{{\"rows\":{{{}}},\"events\":{},\"dropped\":{}}}",
            totals
                .rows
                .iter()
                .map(|(n, c)| format!("{}:{c}", super::json::str(n)))
                .collect::<Vec<_>>()
                .join(","),
            totals.events,
            totals.dropped,
        );
        self.chunk(chunk::END, end.as_bytes());
        if self.error.is_none()
            && let Err(e) = self.out.flush()
        {
            self.fail(e);
        }
        self.shared.stopped.store(true, Ordering::Relaxed);
        let totals = Totals {
            bytes: self.bytes,
            ..totals
        };
        (totals, self.error)
    }

    fn totals(&self) -> Totals {
        Totals {
            rows: self
                .order
                .iter()
                .filter_map(|id| self.streams.get(id).map(|s| (s.name.clone(), s.rows)))
                .collect(),
            events: self.events,
            dropped: self.shared.dropped.load(Ordering::Relaxed),
            bytes: self.bytes,
        }
    }

    fn fail(&mut self, e: io::Error) {
        self.shared.stopped.store(true, Ordering::Relaxed);
        self.error.get_or_insert(e);
    }

    fn chunk(&mut self, kind: u8, payload: &[u8]) {
        if self.error.is_some() {
            return;
        }
        let mut head = vec![kind];
        put_varint(&mut head, payload.len() as u64);
        let result = self
            .out
            .write_all(&head)
            .and_then(|()| self.out.write_all(payload));
        match result {
            Ok(()) => self.bytes += (head.len() + payload.len()) as u64,
            Err(e) => self.fail(e),
        }
    }

    fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::Schema {
                id,
                json,
                cols,
                name,
            } => {
                self.chunk(chunk::SCHEMA, json.as_bytes());
                self.names.insert(id, name.clone());
                if let Some(cols) = cols {
                    let row_len = cols.iter().map(|c| c.width()).sum();
                    self.order.push(id);
                    self.streams.insert(
                        id,
                        Buffered {
                            name,
                            cols,
                            row_len,
                            data: Vec::new(),
                            rows: 0,
                        },
                    );
                }
            }
            Msg::Row { id, bytes } => {
                self.shared.queued.fetch_sub(bytes.len(), Ordering::Relaxed);
                let full = match self.streams.get_mut(&id) {
                    Some(s) if bytes.len() == s.row_len => {
                        s.data.extend_from_slice(&bytes);
                        s.data.len() / s.row_len >= BLOCK_ROWS
                    }
                    _ => false,
                };
                if full {
                    self.flush_stream(id);
                }
            }
            Msg::Event(bytes) => {
                self.shared.queued.fetch_sub(bytes.len(), Ordering::Relaxed);
                // Strings an event's stream hasn't used are harmless; rows need theirs first.
                self.chunk(chunk::EVENT, &bytes);
                self.events += 1;
            }
            Msg::Meta(json) => {
                if !self.meta_written {
                    self.meta_written = true;
                    self.chunk(chunk::META, json.as_bytes());
                }
            }
            Msg::Close => {}
        }
    }

    /// Write the strings rows may refer to before the rows.
    fn write_strings(&mut self) {
        let pending = self
            .shared
            .strings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take_pending();
        let t = u64::try_from(self.shared.start.elapsed().as_micros()).unwrap_or(u64::MAX);
        for (id, text) in pending {
            let mut b = Vec::with_capacity(text.len() + 8);
            put_varint(&mut b, u64::from(STRINGS_STREAM));
            put_varint(&mut b, t);
            b.extend_from_slice(&id.to_le_bytes());
            put_varint(&mut b, text.len() as u64);
            b.extend_from_slice(text.as_bytes());
            self.chunk(chunk::EVENT, &b);
        }
    }

    fn flush_stream(&mut self, id: u32) {
        let Some(s) = self.streams.get_mut(&id) else {
            return;
        };
        if s.data.is_empty() {
            return;
        }
        let data = std::mem::take(&mut s.data);
        s.rows += (data.len() / s.row_len) as u64;
        let payload = block::encode(id, &s.cols, s.row_len, &data, LEVEL);
        self.write_strings();
        self.chunk(chunk::BLOCK, &payload);
    }

    fn flush_all(&mut self) {
        let ids = self.order.clone();
        for id in ids {
            self.flush_stream(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::read;
    use super::*;
    use crate::drvp::q16;

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "dryverpunk_drvp_{name}_{}.drvp",
            std::process::id()
        ))
    }

    #[test]
    fn writes_streams_events_and_strings_that_read_back() {
        let path = temp_path("session");
        let session = Session::create(&path).unwrap();
        let sink = session.sink().clone();

        let mut fast = Schema::rows("fast", "");
        fast.add("x", Ty::F32, "", "")
            .add("on", Ty::Bool, "", "")
            .add("surface", Ty::Str, "", "");
        let fast = sink.register(&fast);
        let mut slow = Schema::rows("slow", "");
        slow.add("q", q16(0.0, 1.0), "", "");
        let slow = sink.register(&slow);
        let mut log = Schema::events("log", "");
        log.add("level", Ty::U8, "", "").add("msg", Ty::Str, "", "");
        let log = sink.register(&log);

        let worker = {
            let sink = sink.clone();
            let fast = fast.clone();
            thread::spawn(move || {
                for i in 0..5000 {
                    sink.row(&fast, |w| {
                        w.f32(i as f32 * 0.5);
                        w.bool(i % 2 == 0);
                        w.str(if i < 10 { "asphalt" } else { "gravel" });
                    });
                }
            })
        };
        for i in 0..10 {
            sink.row(&slow, |w| w.f32(i as f32 / 10.0));
        }
        sink.event(&log, |w| {
            w.int(2);
            w.str("hello");
        });
        sink.meta("{\"a\":1}".into());
        worker.join().unwrap();
        let (totals, err) = session.close();
        assert!(err.is_none());
        assert_eq!(
            totals.rows,
            [("fast".to_owned(), 5000), ("slow".to_owned(), 10)]
        );
        assert_eq!(totals.events, 1);

        let file = read::File::parse(&std::fs::read(&path).unwrap()).unwrap();
        assert!(file.complete);
        assert_eq!(file.meta.as_deref(), Some("{\"a\":1}"));
        let fast_rows = file.rows(fast.id(), &block::columns(&fast.tys));
        assert_eq!(fast_rows.len(), 5000);
        let row = &fast_rows[4999];
        assert_eq!(f32::from_le_bytes(row[8..12].try_into().unwrap()), 2499.5);
        assert_eq!(row[12], 0);
        let gravel = u16::from_le_bytes(row[13..15].try_into().unwrap());
        assert_eq!(file.strings()[&gravel], "gravel");
        let times: Vec<u64> = fast_rows
            .iter()
            .map(|r| u64::from_le_bytes(r[..8].try_into().unwrap()))
            .collect();
        assert!(times.windows(2).all(|w| w[0] <= w[1]));
        let events: Vec<_> = file.events.iter().filter(|e| e.0 == log.id()).collect();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].2, [2, 5, b'h', b'e', b'l', b'l', b'o']);
        let _ = std::fs::remove_file(&path);
    }

    /// Writes `target/drvp-fixture.drvp`, which `scripts/drvp_decode.py --self-test` checks
    /// (`task check`): every channel type, strings and events.
    #[test]
    fn writes_the_decoder_fixture() {
        use crate::drvp::{bits16, enumeration, qs16};
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/drvp-fixture.drvp");
        let session = Session::create(&path).unwrap();
        let sink = session.sink().clone();
        let mut s = Schema::rows("fixture", "Every channel type");
        s.add("flag", Ty::Bool, "", "")
            .add("count", Ty::U8, "", "")
            .add("neg", Ty::I32, "", "")
            .add("big", Ty::U32, "", "")
            .add("x", Ty::F32, "m", "")
            .add("unit", q16(0.0, 1.0), "", "")
            .add("signed", qs16(1.0), "", "")
            .add("maybe", q16(0.0, 1.0), "", "")
            .add("mode", enumeration(&["a", "b", "c"]), "", "")
            .add(
                "mask",
                bits16(&[
                    "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p",
                ]),
                "",
                "",
            )
            .add("surface", Ty::Str, "", "");
        let h = sink.register(&s);
        let mut log = Schema::events("log", "");
        log.add("level", enumeration(&["info", "warn"]), "", "")
            .add("msg", Ty::Str, "", "");
        let log = sink.register(&log);
        sink.meta("{\"fixture\":true}".into());
        for i in 0..300i64 {
            sink.row(&h, |w| {
                w.bool(i % 3 == 0);
                w.int(i % 256);
                w.int(-i);
                w.int(i * 100_000);
                w.f32(i as f32 * 0.25);
                w.f32((i % 11) as f32 / 10.0);
                w.f32(if i % 2 == 1 { -0.5 } else { 0.5 });
                w.f32(if i % 7 == 0 { f32::NAN } else { 0.3 });
                w.int(i % 3);
                w.int(1 << (i % 16));
                w.str(if i < 150 { "asphalt" } else { "gravel" });
            });
            if i == 10 {
                sink.event(&log, |w| {
                    w.int(0);
                    w.str("hello");
                });
            }
        }
        sink.event(&log, |w| {
            w.int(1);
            w.str("w\u{f6}rld");
        });
        let (totals, err) = session.close();
        assert!(err.is_none());
        assert_eq!(totals.rows, [("fixture".to_owned(), 300)]);
    }

    #[test]
    fn a_cut_file_reads_to_its_last_whole_chunk() {
        let path = temp_path("cut");
        let session = Session::create(&path).unwrap();
        let mut s = Schema::rows("s", "");
        s.add("v", Ty::U16, "", "");
        let h = session.sink().register(&s);
        for i in 0..100 {
            session.sink().row(&h, |w| w.int(i));
        }
        let _ = session.close();
        let mut bytes = std::fs::read(&path).unwrap();
        // Cut into the end chunk; then, apart, add a chunk of an unknown kind.
        let full = read::File::parse(&bytes).unwrap();
        assert!(full.complete);
        bytes.truncate(bytes.len() - 30);
        let cut = read::File::parse(&bytes).unwrap();
        assert!(!cut.complete);

        let mut extra = std::fs::read(&path).unwrap();
        let mut unknown = vec![200u8];
        put_varint(&mut unknown, 3);
        unknown.extend_from_slice(&[1, 2, 3]);
        extra.splice(6..6, unknown);
        let skipped = read::File::parse(&extra).unwrap();
        assert!(skipped.complete);
        assert_eq!(skipped.rows(h.id(), &block::columns(&h.tys)).len(), 100);
        let _ = std::fs::remove_file(&path);
    }
}
