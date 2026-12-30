//! The writer thread: groups rows into blocks, compresses and writes them.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use super::block::{self, Col};
use super::schema::{Schema, Ty};
use super::session::Totals;
use super::sink::{Msg, Shared};
use serde::Serialize;

use super::{Chunk, Error, FILE_MAGIC, STRINGS_STREAM, json, varint};

/// Most time a row waits before its block is written.
pub const BLOCK_TIME: Duration = Duration::from_secs(1);
/// Most rows in a block.
pub const BLOCK_ROWS: usize = 4096;
/// Deflate level (`0..=10`); low, so a block costs the thread little.
const LEVEL: u8 = 3;

struct Buffered {
    name: String,
    cols: Vec<Col>,
    row_len: usize,
    data: Vec<u8>,
    rows: u64,
}

pub(crate) struct Writer {
    out: BufWriter<File>,
    shared: Arc<Shared>,
    streams: HashMap<u32, Buffered>,
    /// Registration order, for the totals.
    order: Vec<u32>,
    events: u64,
    bytes: u64,
    meta_written: bool,
    error: Option<io::Error>,
}

impl Writer {
    pub(crate) fn new(out: BufWriter<File>, shared: Arc<Shared>) -> Self {
        Self {
            out,
            shared,
            streams: HashMap::new(),
            order: Vec::new(),
            events: 0,
            bytes: (FILE_MAGIC.len() + 2) as u64,
            meta_written: false,
            error: None,
        }
    }

    pub(crate) fn run(mut self, rx: &Receiver<Msg>) -> (Totals, Option<Error>) {
        let mut strings = Schema::events("strings", "Row text: each new string's id");
        strings
            .add("id", Ty::U16, "", "")
            .add("text", Ty::Str, "", "");
        self.chunk(Chunk::Schema, strings.to_json(STRINGS_STREAM).as_bytes());

        let mut last_flush = Instant::now();
        loop {
            match rx.recv_timeout(BLOCK_TIME / 4) {
                Ok(Msg::Close) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(msg) => self.handle(msg),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if last_flush.elapsed() >= BLOCK_TIME {
                last_flush = Instant::now();
                self.flush_all();
                self.flush_file();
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
        self.chunk(Chunk::End, end_json(&totals).as_bytes());
        self.flush_file();
        self.shared.stopped.store(true, Ordering::Relaxed);
        let totals = Totals {
            bytes: self.bytes,
            ..totals
        };
        (totals, self.error.map(Error::Io))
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

    fn flush_file(&mut self) {
        if self.error.is_none()
            && let Err(e) = self.out.flush()
        {
            self.fail(e);
        }
    }

    fn chunk(&mut self, kind: Chunk, payload: &[u8]) {
        if self.error.is_some() {
            return;
        }
        let mut head = vec![kind as u8];
        varint::put(&mut head, payload.len() as u64);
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
                self.chunk(Chunk::Schema, json.as_bytes());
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
                self.chunk(Chunk::Event, &bytes);
                self.events += 1;
            }
            Msg::Meta(json) => {
                if !self.meta_written {
                    self.meta_written = true;
                    self.chunk(Chunk::Meta, json.as_bytes());
                }
            }
            Msg::Close => {}
        }
    }

    /// Before the rows that refer to them.
    fn write_strings(&mut self) {
        let pending = self
            .shared
            .strings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take_pending();
        let t = self.shared.now_us();
        for (id, text) in pending {
            let mut b = Vec::with_capacity(text.len() + 8);
            varint::put(&mut b, u64::from(STRINGS_STREAM));
            varint::put(&mut b, t);
            b.extend_from_slice(&id.to_le_bytes());
            varint::put(&mut b, text.len() as u64);
            b.extend_from_slice(text.as_bytes());
            self.chunk(Chunk::Event, &b);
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
        self.chunk(Chunk::Block, &payload);
    }

    fn flush_all(&mut self) {
        for id in self.order.clone() {
            self.flush_stream(id);
        }
    }
}

/// The end chunk: rows per stream, events and dropped.
#[derive(Serialize)]
struct End<'a> {
    #[serde(serialize_with = "json::ordered_map")]
    rows: &'a [(String, u64)],
    events: u64,
    dropped: u64,
}

fn end_json(totals: &Totals) -> String {
    let end = End {
        rows: &totals.rows,
        events: totals.events,
        dropped: totals.dropped,
    };
    serde_json::to_string(&end).expect("totals serialize")
}
