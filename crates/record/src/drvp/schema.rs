//! Channel types and stream schemas, written into the file as JSON.

use serde::{Deserialize, Serialize};

/// How one channel's value is stored. Fixed width in a row; in an event text and bytes go
/// inline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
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
    Enum {
        labels: Vec<String>,
    },
    /// A `u16` bitmask; bit `i` is `labels[i]` ("" for an unused bit).
    Bits16 {
        labels: Vec<String>,
    },
    /// A `u32` bitmask; bit `i` is `labels[i]`.
    Bits32 {
        labels: Vec<String>,
    },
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
    Ty::Enum {
        labels: labels(names),
    }
}

pub fn bits16<S: AsRef<str>>(names: &[S]) -> Ty {
    Ty::Bits16 {
        labels: labels(names),
    }
}

pub fn bits32<S: AsRef<str>>(names: &[S]) -> Ty {
    Ty::Bits32 {
        labels: labels(names),
    }
}

impl Ty {
    /// Bytes in a row. `0` for [`Ty::Bytes`], which a row can't hold.
    pub fn width(&self) -> usize {
        match self {
            Ty::Bool | Ty::U8 | Ty::I8 | Ty::Q8 { .. } | Ty::Enum { .. } => 1,
            Ty::U16 | Ty::I16 | Ty::Q16 { .. } | Ty::Qs16 { .. } | Ty::Bits16 { .. } | Ty::Str => 2,
            Ty::U32 | Ty::I32 | Ty::F32 | Ty::Bits32 { .. } => 4,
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
            Ty::Enum { .. } => "enum",
            Ty::Bits16 { .. } => "bits16",
            Ty::Bits32 { .. } => "bits32",
            Ty::Str => "str",
            Ty::Bytes => "bytes",
        }
    }
}

/// One named, typed value of a stream.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Channel {
    pub name: String,
    #[serde(flatten)]
    pub ty: Ty,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub desc: String,
}

/// Rows go in compressed blocks; events one chunk each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Rows,
    Events,
}

/// A stream's name, kind and channels. Each row also starts with the writer's `t_us`
/// (`u64`), not listed here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Schema {
    pub name: String,
    pub kind: Kind,
    #[serde(default)]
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

    /// Add `count` channels named `name_<elem>`, or `name_<index>` without `elems`.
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
        let chunk = SchemaChunk { id, schema: self };
        serde_json::to_string(&chunk).expect("a schema serializes")
    }

    /// A schema chunk's stream id and schema.
    pub fn from_json(json: &str) -> Result<(u32, Schema), serde_json::Error> {
        let chunk: SchemaChunk<Schema> = serde_json::from_str(json)?;
        Ok((chunk.id, chunk.schema))
    }
}

#[derive(Serialize, Deserialize)]
struct SchemaChunk<S> {
    id: u32,
    #[serde(flatten)]
    schema: S,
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
        assert!(j.starts_with(r#"{"id":3,"name":"t","kind":"rows""#), "{j}");
        assert!(
            j.contains(r#""type":"q16","scale":65534.0,"offset":0.0,"unit":"m""#),
            "{j}"
        );
        assert_eq!(Schema::from_json(&j).unwrap(), (3, s));
    }
}
