//! Writing a row's or event's fields in schema order.

use std::sync::Mutex;

use super::schema::Ty;
use super::strings::{STR_OVERFLOW, Strings};
use super::varint;

/// Whether text goes inline (events) or as string ids (rows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Row,
    Event,
}

/// Writes each next channel, converting the value to its type: floats into integer or
/// quantized channels round and saturate; NaN becomes the channel's NaN (`0` for integers).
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

    /// Text into a number channel writes its number, if it is one.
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

fn put_bytes(buf: &mut Vec<u8>, v: &[u8]) {
    varint::put(buf, v.len() as u64);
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
        _ => put_int(buf, ty, if v.is_nan() { 0 } else { v.round() as i64 }),
    }
}

fn put_int(buf: &mut Vec<u8>, ty: &Ty, v: i64) {
    fn sat<T: TryFrom<i64> + Copy>(v: i64, min: T, max: T) -> T {
        T::try_from(v).unwrap_or(if v < 0 { min } else { max })
    }
    match ty {
        Ty::Bool => buf.push(u8::from(v != 0)),
        Ty::U8 | Ty::Enum { .. } => buf.push(sat(v, u8::MIN, u8::MAX)),
        Ty::I8 => buf.extend_from_slice(&sat(v, i8::MIN, i8::MAX).to_le_bytes()),
        Ty::U16 | Ty::Bits16 { .. } | Ty::Str => {
            buf.extend_from_slice(&sat(v, u16::MIN, u16::MAX).to_le_bytes());
        }
        Ty::I16 => buf.extend_from_slice(&sat(v, i16::MIN, i16::MAX).to_le_bytes()),
        Ty::U32 | Ty::Bits32 { .. } => {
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

#[cfg(test)]
mod tests {
    use super::super::schema::{q8, q16, qs16};
    use super::*;

    fn write(tys: &[Ty], mode: Mode, f: impl FnOnce(&mut FieldWriter<'_>)) -> Vec<u8> {
        let mut buf = Vec::new();
        let strings = Mutex::new(Strings::default());
        f(&mut FieldWriter::new(tys, &mut buf, mode, Some(&strings)));
        buf
    }

    #[test]
    fn quantizes_saturates_and_keeps_nan() {
        let one = |ty: Ty, v: f32| write(&[ty], Mode::Row, |w| w.f32(v));
        assert_eq!(one(q16(0.0, 1.0), 0.5), 32767u16.to_le_bytes());
        assert_eq!(one(q16(0.0, 1.0), 2.0), 65534u16.to_le_bytes());
        assert_eq!(one(q16(0.0, 1.0), f32::NAN), [0xFF, 0xFF]);
        assert_eq!(one(qs16(1.0), -3.0), (-32767i16).to_le_bytes());
        assert_eq!(one(qs16(1.0), f32::NAN), i16::MIN.to_le_bytes());
        assert_eq!(one(q8(0.0, 1.0), 1.0), [254]);
        assert_eq!(one(Ty::U16, 70000.0), [0xFF, 0xFF]);
        assert_eq!(one(Ty::Bool, 0.3), [0]);
        assert_eq!(write(&[Ty::I8], Mode::Row, |w| w.int(-1000)), [0x80]);
    }

    #[test]
    fn row_text_is_interned_and_event_text_inline() {
        let row = write(&[Ty::Str, Ty::Str, Ty::Str], Mode::Row, |w| {
            w.str("asphalt");
            w.str("");
            w.str("asphalt");
        });
        assert_eq!(row, [1, 0, 0, 0, 1, 0]);
        let event = write(&[Ty::Str, Ty::U8], Mode::Event, |w| {
            w.str("hi");
            w.int(7);
        });
        assert_eq!(event, [2, b'h', b'i', 7]);
    }
}
