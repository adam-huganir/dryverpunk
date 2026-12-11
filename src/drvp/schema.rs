//! Channel types and stream schemas. A schema is written into the file as JSON, so a reader
//! needs nothing else to decode a stream (`docs/design/drvp-format.md`).

use std::fmt::Write as _;

use super::json;

/// How one channel's value is stored.
///
/// In a row every type has a fixed width; [`Ty::Str`] is a `u16` id into the file's string
/// table there. In an event [`Ty::Str`] and [`Ty::Bytes`] are written inline (a LEB128 length,
/// then the bytes).
#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    /// `0`/`1`; one byte in a row, packed to a bit per row in a block.
    Bool,
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    U64,
    F32,
    /// A float stored in a `u8`: `raw / scale + offset`. `255` is NaN.
    Q8 {
        scale: f32,
        offset: f32,
    },
    /// A float stored in a `u16`: `raw / scale + offset`. `65535` is NaN.
    Q16 {
        scale: f32,
        offset: f32,
    },
    /// A float stored in an `i16`: `raw / scale`. `-32768` is NaN.
    Qs16 {
        scale: f32,
    },
    /// A `u8` naming one of `labels`.
    Enum(Vec<String>),
    /// A `u16` bitmask; bit `i` is `labels[i]` ("" for an unused bit).
    Bits16(Vec<String>),
    /// A `u32` bitmask; bit `i` is `labels[i]`.
    Bits32(Vec<String>),
    /// Text: a `u16` string id in a row, inline in an event.
    Str,
    /// Inline bytes; events only.
    Bytes,
}

/// A `u8` float from `lo` to `hi` (`254` steps).
pub fn q8(lo: f32, hi: f32) -> Ty {
    Ty::Q8 {
        scale: 254.0 / (hi - lo),
        offset: lo,
    }
}

/// A `u16` float from `lo` to `hi` (`65534` steps).
pub fn q16(lo: f32, hi: f32) -> Ty {
    Ty::Q16 {
        scale: 65534.0 / (hi - lo),
        offset: lo,
    }
}

/// An `i16` float from `-limit` to `limit` (`32767` steps each way).
pub fn qs16(limit: f32) -> Ty {
    Ty::Qs16 {
        scale: 32767.0 / limit,
    }
}

/// A `u16` float in steps of `step` from `0`.
pub fn q16_step(step: f32) -> Ty {
    Ty::Q16 {
        scale: 1.0 / step,
        offset: 0.0,
    }
}

fn labels<S: AsRef<str>>(names: &[S]) -> Vec<String> {
    names.iter().map(|s| s.as_ref().to_owned()).collect()
}

pub fn enumeration<S: AsRef<str>>(names: &[S]) -> Ty {
    Ty::Enum(labels(names))
}

pub fn bits16<S: AsRef<str>>(names: &[S]) -> Ty {
    Ty::Bits16(labels(names))
}

pub fn bits32<S: AsRef<str>>(names: &[S]) -> Ty {
    Ty::Bits32(labels(names))
}

impl Ty {
    /// Bytes in a row. `0` for [`Ty::Bytes`], which a row can't hold.
    pub fn width(&self) -> usize {
        match self {
            Ty::Bool | Ty::U8 | Ty::I8 | Ty::Q8 { .. } | Ty::Enum(_) => 1,
            Ty::U16 | Ty::I16 | Ty::Q16 { .. } | Ty::Qs16 { .. } | Ty::Bits16(_) | Ty::Str => 2,
            Ty::U32 | Ty::I32 | Ty::F32 | Ty::Bits32(_) => 4,
            Ty::U64 => 8,
            Ty::Bytes => 0,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Ty::Bool => "bool",
            Ty::U8 => "u8",
            Ty::I8 => "i8",
            Ty::U16 => "u16",
            Ty::I16 => "i16",
            Ty::U32 => "u32",
            Ty::I32 => "i32",
            Ty::U64 => "u64",
            Ty::F32 => "f32",
            Ty::Q8 { .. } => "q8",
            Ty::Q16 { .. } => "q16",
            Ty::Qs16 { .. } => "qs16",
            Ty::Enum(_) => "enum",
            Ty::Bits16(_) => "bits16",
            Ty::Bits32(_) => "bits32",
            Ty::Str => "str",
            Ty::Bytes => "bytes",
        }
    }

    fn write_json(&self, s: &mut String) {
        let _ = write!(s, "\"type\":\"{}\"", self.name());
        match self {
            Ty::Q8 { scale, offset } | Ty::Q16 { scale, offset } => {
                let _ = write!(
                    s,
                    ",\"scale\":{},\"offset\":{}",
                    json::f32(*scale),
                    json::f32(*offset)
                );
            }
            Ty::Qs16 { scale } => {
                let _ = write!(s, ",\"scale\":{}", json::f32(*scale));
            }
            Ty::Enum(l) | Ty::Bits16(l) | Ty::Bits32(l) => {
                let _ = write!(s, ",\"labels\":{}", json::str_slice(l));
            }
            _ => {}
        }
    }
}

/// One named, typed value of a stream.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub name: String,
    pub ty: Ty,
    pub unit: String,
    pub desc: String,
}

/// Whether a stream is rows (fixed width, written in compressed blocks) or events (one
/// chunk each, fields may vary in size).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Rows,
    Events,
}

/// A stream's name, kind and channels. Every row of a row stream also starts with the time
/// the writer adds (`t_us`, a `u64` of microseconds since the file opened), which isn't
/// listed here.
#[derive(Clone, Debug, PartialEq)]
pub struct Schema {
    pub name: String,
    pub kind: Kind,
    pub desc: String,
    pub channels: Vec<Channel>,
}

impl Schema {
    pub fn rows(name: &str, desc: &str) -> Self {
        Self {
            name: name.into(),
            kind: Kind::Rows,
            desc: desc.into(),
            channels: Vec::new(),
        }
    }

    pub fn events(name: &str, desc: &str) -> Self {
        Self {
            kind: Kind::Events,
            ..Self::rows(name, desc)
        }
    }

    /// Add a channel.
    pub fn add(&mut self, name: &str, ty: Ty, unit: &str, desc: &str) -> &mut Self {
        debug_assert!(
            self.kind == Kind::Events || ty != Ty::Bytes,
            "a row can't hold bytes"
        );
        self.channels.push(Channel {
            name: name.into(),
            ty,
            unit: unit.into(),
            desc: desc.into(),
        });
        self
    }

    /// Add `count` channels of the same type, named `name` + `_` + each of `elems` (or the
    /// index when `elems` is empty).
    pub fn add_array(
        &mut self,
        name: &str,
        count: usize,
        elems: &[&str],
        ty: Ty,
        unit: &str,
        desc: &str,
    ) -> &mut Self {
        if count == 1 && elems.is_empty() {
            return self.add(name, ty, unit, desc);
        }
        for i in 0..count {
            let suffix = elems.get(i).map_or_else(|| i.to_string(), |e| (*e).into());
            self.add(&format!("{name}_{suffix}"), ty.clone(), unit, desc);
        }
        self
    }

    /// Bytes in a row, not counting the time.
    pub fn row_len(&self) -> usize {
        self.channels.iter().map(|c| c.ty.width()).sum()
    }

    /// The schema chunk's JSON, for stream `id`.
    pub fn to_json(&self, id: u32) -> String {
        let mut s = String::with_capacity(64 + self.channels.len() * 64);
        let _ = write!(
            s,
            "{{\"id\":{id},\"name\":{},\"kind\":\"{}\",\"desc\":{},\"channels\":[",
            json::str(&self.name),
            match self.kind {
                Kind::Rows => "rows",
                Kind::Events => "events",
            },
            json::str(&self.desc),
        );
        for (i, c) in self.channels.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(s, "{{\"name\":{},", json::str(&c.name));
            c.ty.write_json(&mut s);
            if !c.unit.is_empty() {
                let _ = write!(s, ",\"unit\":{}", json::str(&c.unit));
            }
            if !c.desc.is_empty() {
                let _ = write!(s, ",\"desc\":{}", json::str(&c.desc));
            }
            s.push('}');
        }
        s.push_str("]}");
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrays_expand_with_suffixes() {
        let mut s = Schema::rows("t", "");
        s.add_array("susp", 4, &["fl", "fr", "rl", "rr"], q16(0.0, 1.0), "m", "")
            .add_array("ax", 2, &[], Ty::I16, "", "")
            .add("on", Ty::Bool, "", "");
        let names: Vec<_> = s.channels.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "susp_fl", "susp_fr", "susp_rl", "susp_rr", "ax_0", "ax_1", "on"
            ]
        );
        assert_eq!(s.row_len(), 4 * 2 + 2 * 2 + 1);
        let j = s.to_json(3);
        assert!(j.starts_with("{\"id\":3,\"name\":\"t\",\"kind\":\"rows\""));
        assert!(j.contains("\"type\":\"q16\",\"scale\":65534,\"offset\":0,\"unit\":\"m\""));
    }
}
