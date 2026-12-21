//! What producers hold: cheap to clone, usable from any thread. Rows are built on the
//! caller's thread and queued for the writer thread.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::Serialize;

use super::block::{self, Col};
use super::fields::{FieldWriter, Mode};
use super::schema::{Kind, Schema, Ty};
use super::stream::Stream;
use super::strings::Strings;
use super::varint;

/// Most bytes queued before new rows and events are dropped.
pub const QUEUE_LIMIT: usize = 16 << 20;

pub(crate) enum Msg {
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

pub(crate) struct Shared {
    pub(crate) tx: Sender<Msg>,
    pub(crate) start: Instant,
    pub(crate) queued: AtomicUsize,
    pub(crate) dropped: AtomicU64,
    pub(crate) next_id: AtomicU32,
    pub(crate) strings: Mutex<Strings>,
    pub(crate) stopped: AtomicBool,
}

impl Shared {
    pub(crate) fn now_us(&self) -> u64 {
        u64::try_from(self.start.elapsed().as_micros()).unwrap_or(u64::MAX)
    }
}

/// A registered stream.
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

    /// The stream's block columns, for reading its rows back.
    pub fn columns(&self) -> Vec<Col> {
        block::columns(&self.tys)
    }
}

/// Registers streams and sends rows and events to an open [`Session`](super::Session).
#[derive(Clone)]
pub struct Sink {
    pub(crate) shared: Arc<Shared>,
}

impl std::fmt::Debug for Sink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sink").finish_non_exhaustive()
    }
}

impl Sink {
    /// Microseconds since the file opened.
    pub fn now_us(&self) -> u64 {
        self.shared.now_us()
    }

    /// Rows and events dropped because the writer fell behind.
    pub fn dropped(&self) -> u64 {
        self.shared.dropped.load(Ordering::Relaxed)
    }

    /// The writer thread has stopped: closed, or a write failed.
    pub fn stopped(&self) -> bool {
        self.shared.stopped.load(Ordering::Relaxed)
    }

    /// Its schema is written before any of its rows or events.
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

    /// One row, stamped now: `f` writes every channel in order.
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
        // Padded, so the block stays aligned.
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

    pub fn write<S: Stream>(&self, handle: &Handle, value: &S) {
        self.row(handle, |w| value.write(w));
    }

    /// One event, stamped now: `f` writes every field in order.
    pub fn event(&self, handle: &Handle, f: impl FnOnce(&mut FieldWriter<'_>)) {
        debug_assert_eq!(handle.kind, Kind::Events);
        if !self.room() {
            return;
        }
        let mut bytes = Vec::with_capacity(32);
        varint::put(&mut bytes, u64::from(handle.id));
        varint::put(&mut bytes, self.now_us());
        let mut w = FieldWriter::new(&handle.tys, &mut bytes, Mode::Event, None);
        f(&mut w);
        debug_assert_eq!(w.written(), handle.tys.len(), "every field written");
        let len = bytes.len();
        self.send(Msg::Event(bytes), len);
    }

    /// The file's metadata, as JSON. Only the first is written.
    pub fn meta(&self, meta: &impl Serialize) {
        if let Ok(json) = serde_json::to_string(meta) {
            let _ = self.shared.tx.send(Msg::Meta(json));
        }
    }
}
