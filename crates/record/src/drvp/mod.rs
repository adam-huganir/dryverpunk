//! `.drvp`, the debug recording format: a header and a run of chunks holding any number of
//! streams, each described by a JSON schema in the file. Row streams go in compressed column
//! blocks; event streams in one chunk per event.
//!
//! Write with a [`Session`] and its [`Sink`]; declare a row stream with [`drvp_stream!`](crate::drvp_stream).

pub mod block;
mod error;
mod fields;
pub mod json;
mod meta;
pub mod read;
mod schema;
mod session;
mod sink;
mod stream;
mod strings;
pub mod varint;
mod writer;

pub use error::Error;
pub use fields::FieldWriter;
pub use meta::Meta;
pub use schema::{Channel, Kind, Schema, Ty, bits16, bits32, enumeration, q8, q16, q16_step, qs16};
pub use session::{Session, Totals};
pub use sink::{Handle, QUEUE_LIMIT, Sink};
pub use stream::{Put, Stream, doc_text};
pub use strings::{STR_OVERFLOW, Strings};
pub use writer::{BLOCK_ROWS, BLOCK_TIME};

pub const FILE_MAGIC: [u8; 4] = *b"DRVP";
pub const VERSION: u16 = 3;

/// The built-in stream that defines row strings: `id` (`u16`), `text`.
pub const STRINGS_STREAM: u32 = 0;

/// Element names for per-wheel arrays.
pub const WHEELS: [&str; 4] = ["fl", "fr", "rl", "rr"];
/// Element names for `[right, up, forward]` vectors.
pub const RUF: [&str; 3] = ["right", "up", "forward"];
/// Element names for `[x, y, z]` vectors.
pub const XYZ: [&str; 3] = ["x", "y", "z"];

/// A chunk's kind byte.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chunk {
    /// The file's metadata: one JSON object.
    Meta = 1,
    /// One stream's schema: JSON.
    Schema = 2,
    /// A block of one row stream's rows.
    Block = 3,
    /// One event: stream id, time (µs), fields.
    Event = 4,
    /// The file's totals (JSON); a file without it was cut short.
    End = 5,
}

impl Chunk {
    pub fn from_u8(kind: u8) -> Option<Chunk> {
        Some(match kind {
            1 => Chunk::Meta,
            2 => Chunk::Schema,
            3 => Chunk::Block,
            4 => Chunk::Event,
            5 => Chunk::End,
            _ => return None,
        })
    }
}
