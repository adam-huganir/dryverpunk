//! Writing one row or event's fields in schema order, and the [`drvp_stream!`](crate::drvp_stream)
//! macro that declares a row stream as a plain struct.

use std::collections::HashMap;
use std::sync::Mutex;

use super::schema::Ty;

/// The file's string table: row [`Ty::Str`] columns hold ids into it. Id `0` is the empty
/// string; past `65534` strings every new one is id `65535` (`"?"`).
#[derive(Debug, Default)]
pub struct Strings {
    ids: HashMap<String, u16>,
    /// Strings not yet written to the file, with their id.
    pending: Vec<(u16, String)>,
}

/// The id given once the table is full.
pub const STR_OVERFLOW: u16 = u16::MAX;

impl Strings {
    pub fn id(&mut self, s: &str) -> u16 {
        if s.is_empty() {
            return 0;
        }
        if let Some(&id) = self.ids.get(s) {
            return id;
        }
        let next = self.ids.len() + 1;
        if next >= usize::from(STR_OVERFLOW) {
            return STR_OVERFLOW;
        }
        let id = next as u16;
        self.ids.insert(s.to_owned(), id);
        self.pending.push((id, s.to_owned()));
        id
    }

    pub fn take_pending(&mut self) -> Vec<(u16, String)> {
        std::mem::take(&mut self.pending)
    }
}

/// Whether text and bytes are written inline (events) or as string ids (rows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Row,
    Event,
}

/// Writes one row's or event's fields, in its schema's channel order. Each call writes the
/// next channel, converting the value to that channel's type: a float into an integer or
/// quantized channel is rounded and saturated; NaN becomes the channel's NaN value (`0` for
/// plain integers).
pub struct FieldWriter<'a> {
    tys: &'a [Ty],
    idx: usize,
    buf: &'a mut Vec<u8>,
    mode: Mode,
    strings: Option<&'a Mutex<Strings>>,
}

impl<'a> FieldWriter<'a> {
    pub(crate) fn new(
        tys: &'a [Ty],
        buf: &'a mut Vec<u8>,
        mode: Mode,
        strings: Option<&'a Mutex<Strings>>,
    ) -> Self {
        Self {
            tys,
            idx: 0,
            buf,
            mode,
            strings,
        }
    }

    /// Channels written so far.
    pub fn written(&self) -> usize {
        self.idx
    }

    fn next(&mut self) -> Option<&'a Ty> {
        let ty = self.tys.get(self.idx);
        debug_assert!(ty.is_some(), "more values than channels");
        self.idx += 1;
        ty
    }

    pub fn f32(&mut self, v: f32) {
        let Some(ty) = self.next() else { return };
        put_f32(self.buf, ty, v);
    }

    pub fn int(&mut self, v: i64) {
        let Some(ty) = self.next() else { return };
        put_int(self.buf, ty, v);
    }

    pub fn bool(&mut self, v: bool) {
        self.int(i64::from(v));
    }

    pub fn str(&mut self, v: &str) {
        let Some(ty) = self.next() else { return };
        match (ty, self.mode) {
            (Ty::Str | Ty::Bytes, Mode::Event) => put_bytes(self.buf, v.as_bytes()),
            (Ty::Str, Mode::Row) => {
                let id = self.strings.map_or(STR_OVERFLOW, |s| {
                    s.lock().unwrap_or_else(|e| e.into_inner()).id(v)
                });
                self.buf.extend_from_slice(&id.to_le_bytes());
            }
            // Text into a number channel: its number, if it is one.
            (ty, _) => put_f32(self.buf, ty, v.trim().parse().unwrap_or(f32::NAN)),
        }
    }

    pub fn bytes(&mut self, v: &[u8]) {
        let Some(ty) = self.next() else { return };
        match (ty, self.mode) {
            (Ty::Str | Ty::Bytes, Mode::Event) => put_bytes(self.buf, v),
            (ty, _) => put_int(self.buf, ty, 0),
        }
    }
}

pub(crate) fn put_varint(buf: &mut Vec<u8>, mut v: u64) {
    loop {
        let byte = (v & 0x7F) as u8;
        v >>= 7;
        if v == 0 {
            buf.push(byte);
            return;
        }
        buf.push(byte | 0x80);
    }
}

fn put_bytes(buf: &mut Vec<u8>, v: &[u8]) {
    put_varint(buf, v.len() as u64);
    buf.extend_from_slice(v);
}

fn quantize(v: f32, scale: f32, offset: f32, lo: f32, hi: f32) -> f32 {
    ((v - offset) * scale).round().clamp(lo, hi)
}

fn put_f32(buf: &mut Vec<u8>, ty: &Ty, v: f32) {
    match *ty {
        Ty::F32 => buf.extend_from_slice(&v.to_le_bytes()),
        Ty::Q8 { scale, offset } => buf.push(if v.is_nan() {
            u8::MAX
        } else {
            quantize(v, scale, offset, 0.0, 254.0) as u8
        }),
        Ty::Q16 { scale, offset } => {
            let raw = if v.is_nan() {
                u16::MAX
            } else {
                quantize(v, scale, offset, 0.0, 65534.0) as u16
            };
            buf.extend_from_slice(&raw.to_le_bytes());
        }
        Ty::Qs16 { scale } => {
            let raw = if v.is_nan() {
                i16::MIN
            } else {
                quantize(v, scale, 0.0, -32767.0, 32767.0) as i16
            };
            buf.extend_from_slice(&raw.to_le_bytes());
        }
        _ => {
            let n = if v.is_nan() {
                0
            } else {
                // `as` saturates, and the integer write saturates again to the width.
                v.round() as i64
            };
            put_int(buf, ty, n);
        }
    }
}

fn put_int(buf: &mut Vec<u8>, ty: &Ty, v: i64) {
    fn sat<T: TryFrom<i64> + Copy>(v: i64, min: T, max: T) -> T {
        T::try_from(v).unwrap_or(if v < 0 { min } else { max })
    }
    match ty {
        Ty::Bool => buf.push(u8::from(v != 0)),
        Ty::U8 | Ty::Enum(_) => buf.push(sat(v, u8::MIN, u8::MAX)),
        Ty::I8 => buf.extend_from_slice(&sat(v, i8::MIN, i8::MAX).to_le_bytes()),
        Ty::U16 | Ty::Bits16(_) | Ty::Str => {
            buf.extend_from_slice(&sat(v, u16::MIN, u16::MAX).to_le_bytes());
        }
        Ty::I16 => buf.extend_from_slice(&sat(v, i16::MIN, i16::MAX).to_le_bytes()),
        Ty::U32 | Ty::Bits32(_) => {
            buf.extend_from_slice(&sat(v, u32::MIN, u32::MAX).to_le_bytes());
        }
        Ty::I32 => buf.extend_from_slice(&sat(v, i32::MIN, i32::MAX).to_le_bytes()),
        Ty::U64 => buf.extend_from_slice(&(v.max(0) as u64).to_le_bytes()),
        Ty::F32 | Ty::Q8 { .. } | Ty::Q16 { .. } | Ty::Qs16 { .. } => {
            put_f32(buf, ty, v as f32);
        }
        Ty::Bytes => put_bytes(buf, &[]),
    }
}

/// A value a [`FieldWriter`] can write, filling [`Put::COUNT`] channels.
pub trait Put {
    const COUNT: usize;
    fn put(&self, w: &mut FieldWriter<'_>);
}

impl Put for f32 {
    const COUNT: usize = 1;
    fn put(&self, w: &mut FieldWriter<'_>) {
        w.f32(*self);
    }
}

impl Put for bool {
    const COUNT: usize = 1;
    fn put(&self, w: &mut FieldWriter<'_>) {
        w.bool(*self);
    }
}

impl Put for String {
    const COUNT: usize = 1;
    fn put(&self, w: &mut FieldWriter<'_>) {
        w.str(self);
    }
}

macro_rules! put_ints {
    ($($t:ty),*) => {$(
        impl Put for $t {
            const COUNT: usize = 1;
            fn put(&self, w: &mut FieldWriter<'_>) {
                w.int(i64::from(*self));
            }
        }
    )*};
}
put_ints!(u8, i8, u16, i16, u32, i32);

impl Put for u64 {
    const COUNT: usize = 1;
    fn put(&self, w: &mut FieldWriter<'_>) {
        w.int(i64::try_from(*self).unwrap_or(i64::MAX));
    }
}

impl<T: Put, const N: usize> Put for [T; N] {
    const COUNT: usize = N * T::COUNT;
    fn put(&self, w: &mut FieldWriter<'_>) {
        for v in self {
            v.put(w);
        }
    }
}

/// A row stream declared with [`drvp_stream!`](crate::drvp_stream).
pub trait Stream {
    fn schema() -> super::Schema;
    fn write(&self, w: &mut FieldWriter<'_>);
}

/// Doc comment lines as one description.
pub fn doc_text(lines: &[&str]) -> String {
    lines
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Declare a row stream as a struct. Each field is one line: its Rust type, its channel type,
/// its unit and, for an array, optionally the names of its elements; its doc comment is the
/// channel's description. The struct gets [`Stream`](crate::drvp::Stream), whose schema
/// lists the fields in order, so adding a channel is adding a field.
///
/// ```
/// use dryverpunk::drvp::{self, Stream, Ty};
/// dryverpunk::drvp_stream! {
///     /// Example.
///     pub struct Demo: "demo" {
///         /// Forward speed.
///         speed: f32 = Ty::F32, "m/s";
///         /// Spring compression.
///         susp: [f32; 4] = drvp::q16(0.0, 0.5), "m", drvp::WHEELS;
///     }
/// }
/// assert_eq!(Demo::schema().channels.len(), 5);
/// ```
#[macro_export]
macro_rules! drvp_stream {
    (
        $(#[doc = $sdoc:literal])*
        $vis:vis struct $name:ident : $sname:literal {
            $(
                $(#[doc = $doc:literal])*
                $field:ident : $rty:ty = $kind:expr, $unit:literal $(, $elems:expr)? ;
            )*
        }
    ) => {
        $(#[doc = $sdoc])*
        #[derive(Clone, Debug, Default, PartialEq)]
        $vis struct $name {
            $( $(#[doc = $doc])* pub $field: $rty, )*
        }

        impl $crate::drvp::Stream for $name {
            fn schema() -> $crate::drvp::Schema {
                let mut s = $crate::drvp::Schema::rows(
                    $sname,
                    &$crate::drvp::doc_text(&[$($sdoc),*]),
                );
                $(
                    s.add_array(
                        stringify!($field),
                        <$rty as $crate::drvp::Put>::COUNT,
                        $crate::drvp_stream!(@elems $($elems)?),
                        $kind,
                        $unit,
                        &$crate::drvp::doc_text(&[$($doc),*]),
                    );
                )*
                s
            }

            fn write(&self, w: &mut $crate::drvp::FieldWriter<'_>) {
                $( $crate::drvp::Put::put(&self.$field, w); )*
            }
        }
    };
    (@elems) => { &[] };
    (@elems $e:expr) => { &$e };
}

#[cfg(test)]
mod tests {
    use super::super::schema::{q8, q16, qs16};
    use super::*;

    fn write_one(ty: Ty, f: impl FnOnce(&mut FieldWriter<'_>)) -> Vec<u8> {
        let tys = [ty];
        let mut buf = Vec::new();
        let strings = Mutex::new(Strings::default());
        let mut w = FieldWriter::new(&tys, &mut buf, Mode::Row, Some(&strings));
        f(&mut w);
        buf
    }

    #[test]
    fn quantizes_saturates_and_keeps_nan() {
        assert_eq!(
            write_one(q16(0.0, 1.0), |w| w.f32(0.5)),
            32767u16.to_le_bytes()
        );
        assert_eq!(
            write_one(q16(0.0, 1.0), |w| w.f32(2.0)),
            65534u16.to_le_bytes()
        );
        assert_eq!(write_one(q16(0.0, 1.0), |w| w.f32(f32::NAN)), [0xFF, 0xFF]);
        assert_eq!(
            write_one(qs16(1.0), |w| w.f32(-3.0)),
            (-32767i16).to_le_bytes()
        );
        assert_eq!(
            write_one(qs16(1.0), |w| w.f32(f32::NAN)),
            i16::MIN.to_le_bytes()
        );
        assert_eq!(write_one(q8(0.0, 1.0), |w| w.f32(1.0)), [254]);
        assert_eq!(write_one(Ty::I8, |w| w.int(-1000)), [0x80]);
        assert_eq!(write_one(Ty::U16, |w| w.f32(70000.0)), [0xFF, 0xFF]);
        assert_eq!(write_one(Ty::Bool, |w| w.f32(0.3)), [0]);
    }

    #[test]
    fn row_strings_are_interned() {
        let tys = [Ty::Str, Ty::Str, Ty::Str];
        let mut buf = Vec::new();
        let strings = Mutex::new(Strings::default());
        let mut w = FieldWriter::new(&tys, &mut buf, Mode::Row, Some(&strings));
        w.str("asphalt");
        w.str("");
        w.str("asphalt");
        assert_eq!(buf, [1, 0, 0, 0, 1, 0]);
        assert_eq!(
            strings.lock().unwrap().take_pending(),
            [(1, "asphalt".to_owned())]
        );
    }

    #[test]
    fn event_text_is_inline() {
        let tys = [Ty::Str, Ty::U8];
        let mut buf = Vec::new();
        let mut w = FieldWriter::new(&tys, &mut buf, Mode::Event, None);
        w.str("hi");
        w.int(7);
        assert_eq!(buf, [2, b'h', b'i', 7]);
    }
}
