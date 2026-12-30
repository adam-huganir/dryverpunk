//! A minimal reader, for tests, probes and the overlay. The full decoder is
//! `scripts/drvp_decode.py`.

use std::collections::HashMap;

use super::block::{self, Col};
use super::{Chunk, FILE_MAGIC, STRINGS_STREAM, VERSION, varint};

/// A file that can't be read.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("not a .drvp recording")]
    NotDrvp,
    #[error(".drvp v{0}, not v{VERSION}")]
    Version(u16),
}

/// A parsed file.
#[derive(Debug, Default)]
pub struct File {
    pub meta: Option<String>,
    /// Schema JSON, in file order.
    pub schemas: Vec<String>,
    /// Block payloads, in file order.
    pub blocks: Vec<Vec<u8>>,
    /// Stream id, time (µs), fields.
    pub events: Vec<(u32, u64, Vec<u8>)>,
    pub end: Option<String>,
    /// Ended with its end chunk; else it was cut short.
    pub complete: bool,
}

impl File {
    /// Read up to the first chunk that isn't whole.
    pub fn parse(bytes: &[u8]) -> Result<File, Error> {
        if bytes.get(..4) != Some(&FILE_MAGIC[..]) {
            return Err(Error::NotDrvp);
        }
        let version = bytes
            .get(4..6)
            .map(|v| u16::from_le_bytes([v[0], v[1]]))
            .ok_or(Error::NotDrvp)?;
        if version != VERSION {
            return Err(Error::Version(version));
        }
        let mut file = File::default();
        let mut pos = 6;
        while pos < bytes.len() {
            let kind = bytes[pos];
            let Some((len, n)) = varint::read(&bytes[pos + 1..]) else {
                break;
            };
            let start = pos + 1 + n;
            let Some(payload) = usize::try_from(len)
                .ok()
                .and_then(|len| bytes.get(start..start.checked_add(len)?))
            else {
                break;
            };
            pos = start + payload.len();
            file.add(Chunk::from_u8(kind), payload);
        }
        Ok(file)
    }

    fn add(&mut self, kind: Option<Chunk>, payload: &[u8]) {
        let text = || String::from_utf8_lossy(payload).into_owned();
        match kind {
            Some(Chunk::Meta) => self.meta = Some(text()),
            Some(Chunk::Schema) => self.schemas.push(text()),
            Some(Chunk::Block) => self.blocks.push(payload.to_vec()),
            Some(Chunk::Event) => {
                if let Some((id, a)) = varint::read(payload)
                    && let Some((t, b)) = varint::read(&payload[a..])
                {
                    self.events.push((id as u32, t, payload[a + b..].to_vec()));
                }
            }
            Some(Chunk::End) => {
                self.end = Some(text());
                self.complete = true;
            }
            None => {}
        }
    }

    /// Every row of stream `id`, the time first.
    pub fn rows(&self, id: u32, cols: &[Col]) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        for payload in &self.blocks {
            if let Some(d) = block::decode(payload, |b| (b == id).then(|| cols.to_vec())) {
                out.extend(d.rows.chunks(d.row_len).map(<[u8]>::to_vec));
            }
        }
        out
    }

    /// The string table rows refer to.
    pub fn strings(&self) -> HashMap<u16, String> {
        let mut out = HashMap::from([(0, String::new())]);
        for (id, _, fields) in &self.events {
            if *id != STRINGS_STREAM || fields.len() < 2 {
                continue;
            }
            let sid = u16::from_le_bytes([fields[0], fields[1]]);
            if let Some((len, n)) = varint::read(&fields[2..])
                && let Some(text) = fields.get(2 + n..2 + n + len as usize)
            {
                out.insert(sid, String::from_utf8_lossy(text).into_owned());
            }
        }
        out
    }
}
