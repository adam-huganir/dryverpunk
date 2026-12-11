//! `.drvp` v3: Dryverpunk's debug recording format (`docs/design/drvp-format.md`).
//!
//! A file is a header (`"DRVP"`, `u16` version) and a run of chunks (`u8` kind, LEB128
//! length, payload). It holds any number of streams, each described by a JSON schema chunk in
//! the file: row streams (fixed-width rows at their own rate, stored in compressed column
//! blocks, see [`block`]) and event streams (one chunk per event, fields of any size). A
//! reader skips chunk kinds it doesn't know, and a file cut short reads up to its last whole
//! chunk.
//!
//! Write with a [`Session`] and its [`Sink`]; declare a row stream with
//! [`drvp_stream!`](crate::drvp_stream).

pub mod block;
pub mod json;
pub mod read;
mod row;
mod schema;
mod writer;

pub use row::{FieldWriter, Put, STR_OVERFLOW, Stream, Strings, doc_text};
pub use schema::{Channel, Kind, Schema, Ty, bits16, bits32, enumeration, q8, q16, q16_step, qs16};
pub use writer::{
    BLOCK_ROWS, BLOCK_TIME, Handle, QUEUE_LIMIT, STRINGS_STREAM, Session, Sink, Totals,
};

/// File magic.
pub const FILE_MAGIC: [u8; 4] = *b"DRVP";
/// Format version.
pub const VERSION: u16 = 3;

/// Chunk kinds.
pub mod chunk {
    /// The file's metadata: one JSON object.
    pub const META: u8 = 1;
    /// One stream's schema: JSON.
    pub const SCHEMA: u8 = 2;
    /// A block of one row stream's rows.
    pub const BLOCK: u8 = 3;
    /// One event: LEB128 stream id, LEB128 time (µs), fields.
    pub const EVENT: u8 = 4;
    /// The file's totals (JSON); written last, so a file without it was cut short.
    pub const END: u8 = 5;
}

/// Element names for per-wheel arrays.
pub const WHEELS: [&str; 4] = ["fl", "fr", "rl", "rr"];
/// Element names for `[right, up, forward]` vectors.
pub const RUF: [&str; 3] = ["right", "up", "forward"];
/// Element names for `[x, y, z]` vectors.
pub const XYZ: [&str; 3] = ["x", "y", "z"];

#[cfg(test)]
mod tests {
    use super::*;

    crate::drvp_stream! {
        /// A test stream.
        pub struct Demo: "demo" {
            /// Speed,
            /// forward.
            speed: f32 = Ty::F32, "m/s";
            /// Compression.
            susp: [f32; 4] = q16(0.0, 0.5), "m", WHEELS;
            gear: i8 = Ty::I8, "";
            raw: [[i16; 2]; 2] = Ty::I16, "";
            on: bool = Ty::Bool, "";
        }
    }

    #[test]
    fn macro_builds_schema_and_writes_in_order() {
        let s = Demo::schema();
        assert_eq!(s.name, "demo");
        assert_eq!(s.desc, "A test stream.");
        let names: Vec<_> = s.channels.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "speed", "susp_fl", "susp_fr", "susp_rl", "susp_rr", "gear", "raw_0", "raw_1",
                "raw_2", "raw_3", "on"
            ]
        );
        assert_eq!(s.channels[0].desc, "Speed, forward.");
        let tys: Vec<Ty> = s.channels.iter().map(|c| c.ty.clone()).collect();
        let mut buf = Vec::new();
        let d = Demo {
            speed: 1.0,
            susp: [0.0, 0.25, 0.5, f32::NAN],
            gear: -1,
            raw: [[1, 2], [3, 4]],
            on: true,
        };
        let mut w = FieldWriter::new(&tys, &mut buf, row::Mode::Row, None);
        d.write(&mut w);
        assert_eq!(w.written(), tys.len());
        assert_eq!(buf.len(), s.row_len());
        assert_eq!(&buf[4..6], &0u16.to_le_bytes());
        assert_eq!(&buf[10..12], &u16::MAX.to_le_bytes());
        assert_eq!(buf[12] as i8, -1);
        assert_eq!(*buf.last().unwrap(), 1);
    }
}
