//! A minimal `.drvp` reader: the chunks of a file, with blocks decoded to raw rows once the
//! caller gives their columns. The full decoder is `scripts/drvp_decode.py`; this one is for
//! tests and probes.

use std::collections::HashMap;

use super::block::{self, Col, read_varint};
use super::writer::STRINGS_STREAM;
use super::{FILE_MAGIC, VERSION, chunk};

/// A parsed file.
#[derive(Debug, Default)]
pub struct File {
    pub meta: Option<String>,
    /// Schema JSON, in file order.
    pub schemas: Vec<String>,
    /// Block payloads, in file order.
    pub blocks: Vec<Vec<u8>>,
    /// Events: stream id, time (µs), fields.
    pub events: Vec<(u32, u64, Vec<u8>)>,
    pub end: Option<String>,
    /// Whether the file ended with its end chunk (else it was cut short).
    pub complete: bool,
}

impl File {
    /// Parse `bytes`, stopping at the first chunk that isn't whole. `None` if the header is
    /// wrong.
    pub fn parse(bytes: &[u8]) -> Option<File> {
        if bytes.get(..4)? != FILE_MAGIC
            || u16::from_le_bytes(bytes.get(4..6)?.try_into().ok()?) != VERSION
        {
            return None;
        }
        let mut file = File::default();
        let mut pos = 6;
        while pos < bytes.len() {
            let kind = bytes[pos];
            let Some((len, n)) = read_varint(&bytes[pos + 1..]) else {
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
            match kind {
                chunk::META => file.meta = Some(String::from_utf8_lossy(payload).into_owned()),
                chunk::SCHEMA => file
                    .schemas
                    .push(String::from_utf8_lossy(payload).into_owned()),
                chunk::BLOCK => file.blocks.push(payload.to_vec()),
                chunk::EVENT => {
                    let Some((id, a)) = read_varint(payload) else {
                        continue;
                    };
                    let Some((t, b)) = read_varint(&payload[a..]) else {
                        continue;
                    };
                    file.events.push((id as u32, t, payload[a + b..].to_vec()));
                }
                chunk::END => {
                    file.end = Some(String::from_utf8_lossy(payload).into_owned());
                    file.complete = true;
                }
                _ => {}
            }
        }
        Some(file)
    }

    /// Every row of stream `id` (columns `cols`), the time first.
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
            if let Some((len, n)) = read_varint(&fields[2..])
                && let Some(text) = fields.get(2 + n..2 + n + len as usize)
            {
                out.insert(sid, String::from_utf8_lossy(text).into_owned());
            }
        }
        out
    }
}
