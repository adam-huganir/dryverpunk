use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use super::sink::{Msg, Shared, Sink};
use super::strings::Strings;
use super::writer::Writer;
use super::{Error, FILE_MAGIC, STRINGS_STREAM, VERSION};

/// What a closed file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// Per stream name, in registration order.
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

/// An open `.drvp` file and its writer thread.
pub struct Session {
    sink: Sink,
    path: PathBuf,
    thread: Option<JoinHandle<(Totals, Option<Error>)>>,
}

impl Session {
    /// Creates the file and its folder.
    pub fn create(path: &Path) -> Result<Session, Error> {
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

    /// Writes what is queued, ends the file and waits for the writer thread.
    pub fn close(mut self) -> (Totals, Option<Error>) {
        self.finish()
    }

    fn finish(&mut self) -> (Totals, Option<Error>) {
        let _ = self.sink.shared.tx.send(Msg::Close);
        match self.thread.take().map(JoinHandle::join) {
            Some(Ok(done)) => done,
            Some(Err(_)) => (Totals::default(), Some(Error::WriterPanicked)),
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
