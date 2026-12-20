//! A block: a run of one row stream's rows, stored by column and compressed.
//!
//! Payload: LEB128 stream id, LEB128 row count, then zlib-compressed columns. Each column (the
//! row time first, then the schema's channels in order) is coded against the row before it
//! (the row before the first is all zeros):
//! - `bool`: XOR with the previous value, packed 8 rows a byte, least significant bit first;
//! - `f32`: XOR of the bit pattern, then split into byte planes;
//! - every other type: wrapping subtraction as an unsigned integer of its width, then split
//!   into byte planes (all rows' byte 0, then all rows' byte 1, ...).
//!
//! Each block decodes on its own.

use miniz_oxide::deflate::compress_to_vec_zlib;
use miniz_oxide::inflate::decompress_to_vec_zlib;

use super::row::put_varint;
use super::schema::Ty;

/// How a column is coded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Col {
    Bool,
    /// Bit-pattern XOR over this many bytes.
    Xor(usize),
    /// Wrapping subtraction over this many bytes.
    Sub(usize),
}

impl Col {
    pub fn of(ty: &Ty) -> Col {
        match ty {
            Ty::Bool => Col::Bool,
            Ty::F32 => Col::Xor(4),
            ty => Col::Sub(ty.width()),
        }
    }

    pub fn width(self) -> usize {
        match self {
            Col::Bool => 1,
            Col::Xor(w) | Col::Sub(w) => w,
        }
    }
}

/// The columns of a row stream with `tys` channels: the `u64` time first.
pub fn columns(tys: &[Ty]) -> Vec<Col> {
    std::iter::once(Col::Sub(8))
        .chain(tys.iter().map(Col::of))
        .collect()
}

fn read_le(bytes: &[u8]) -> u64 {
    let mut b = [0u8; 8];
    b[..bytes.len()].copy_from_slice(bytes);
    u64::from_le_bytes(b)
}

fn mask(width: usize) -> u64 {
    if width >= 8 {
        u64::MAX
    } else {
        (1u64 << (width * 8)) - 1
    }
}

/// Lay out `rows` (each `row_len` bytes, columns `cols`) by column, coded as the module docs
/// say, before compression.
pub fn transpose(cols: &[Col], row_len: usize, rows: &[u8]) -> Vec<u8> {
    let n = rows.len() / row_len;
    let mut out = Vec::with_capacity(rows.len());
    let mut offset = 0;
    for &col in cols {
        let w = col.width();
        let value = |r: usize| read_le(&rows[r * row_len + offset..r * row_len + offset + w]);
        match col {
            Col::Bool => {
                let mut prev = 0;
                let mut packed = vec![0u8; n.div_ceil(8)];
                for r in 0..n {
                    let v = u8::from(value(r) != 0);
                    packed[r / 8] |= (v ^ prev) << (r % 8);
                    prev = v;
                }
                out.extend_from_slice(&packed);
            }
            Col::Xor(_) | Col::Sub(_) => {
                let mut prev = 0u64;
                let deltas: Vec<u64> = (0..n)
                    .map(|r| {
                        let v = value(r);
                        let d = match col {
                            Col::Xor(_) => v ^ prev,
                            _ => v.wrapping_sub(prev) & mask(w),
                        };
                        prev = v;
                        d
                    })
                    .collect();
                for b in 0..w {
                    out.extend(deltas.iter().map(|d| (d >> (b * 8)) as u8));
                }
            }
        }
        offset += w;
    }
    out
}

/// Undo [`transpose`]: `n` rows of `row_len` bytes.
pub fn untranspose(cols: &[Col], row_len: usize, n: usize, data: &[u8]) -> Option<Vec<u8>> {
    let mut rows = vec![0u8; n * row_len];
    let mut pos = 0;
    let mut offset = 0;
    for &col in cols {
        let w = col.width();
        match col {
            Col::Bool => {
                let packed = data.get(pos..pos + n.div_ceil(8))?;
                let mut prev = 0;
                for r in 0..n {
                    let v = prev ^ ((packed[r / 8] >> (r % 8)) & 1);
                    rows[r * row_len + offset] = v;
                    prev = v;
                }
                pos += packed.len();
            }
            Col::Xor(_) | Col::Sub(_) => {
                let planes = data.get(pos..pos + n * w)?;
                let mut prev = 0u64;
                for r in 0..n {
                    let mut d = 0u64;
                    for b in 0..w {
                        d |= u64::from(planes[b * n + r]) << (b * 8);
                    }
                    let v = match col {
                        Col::Xor(_) => d ^ prev,
                        _ => d.wrapping_add(prev) & mask(w),
                    };
                    rows[r * row_len + offset..r * row_len + offset + w]
                        .copy_from_slice(&v.to_le_bytes()[..w]);
                    prev = v;
                }
                pos += n * w;
            }
        }
        offset += w;
    }
    Some(rows)
}

/// A block chunk's payload for `rows` of stream `id`.
pub fn encode(id: u32, cols: &[Col], row_len: usize, rows: &[u8], level: u8) -> Vec<u8> {
    let n = rows.len() / row_len;
    let mut out = Vec::new();
    put_varint(&mut out, u64::from(id));
    put_varint(&mut out, n as u64);
    out.extend_from_slice(&compress_to_vec_zlib(
        &transpose(cols, row_len, rows),
        level,
    ));
    out
}

/// Read a LEB128 number from the start of `data`, returning it and the bytes it took.
pub fn read_varint(data: &[u8]) -> Option<(u64, usize)> {
    let mut v = 0u64;
    for (i, &b) in data.iter().enumerate().take(10) {
        v |= u64::from(b & 0x7F) << (7 * i);
        if b & 0x80 == 0 {
            return Some((v, i + 1));
        }
    }
    None
}

/// The stream id of a block payload, and its rows once `cols_of` gives that stream's columns.
pub fn decode(payload: &[u8], cols_of: impl FnOnce(u32) -> Option<Vec<Col>>) -> Option<Decoded> {
    let (id, a) = read_varint(payload)?;
    let (n, b) = read_varint(&payload[a..])?;
    let id = u32::try_from(id).ok()?;
    let cols = cols_of(id)?;
    let row_len = cols.iter().map(|c| c.width()).sum();
    let data = decompress_to_vec_zlib(&payload[a + b..]).ok()?;
    let rows = untranspose(&cols, row_len, n as usize, &data)?;
    Some(Decoded { id, row_len, rows })
}

/// A decoded block.
#[derive(Debug)]
pub struct Decoded {
    pub id: u32,
    pub row_len: usize,
    pub rows: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_every_column_kind() {
        let cols = [
            Col::Sub(8),
            Col::Bool,
            Col::Xor(4),
            Col::Sub(2),
            Col::Sub(1),
        ];
        let row_len = 8 + 1 + 4 + 2 + 1;
        let mut rows = Vec::new();
        for r in 0..37u32 {
            rows.extend_from_slice(&(u64::from(r) * 16_667).to_le_bytes());
            rows.push(u8::from(r % 3 == 0));
            rows.extend_from_slice(&(r as f32 * -0.37).to_le_bytes());
            rows.extend_from_slice(&(65535u16.wrapping_sub(r as u16 * 999)).to_le_bytes());
            rows.push(if r % 2 == 0 { 0 } else { 255 });
        }
        let payload = encode(5, &cols, row_len, &rows, 3);
        let d = decode(&payload, |id| (id == 5).then(|| cols.to_vec())).unwrap();
        assert_eq!(d.id, 5);
        assert_eq!(d.rows, rows);
    }

    #[test]
    fn steady_values_compress_to_almost_nothing() {
        let cols = [Col::Sub(8), Col::Xor(4), Col::Sub(2)];
        let mut rows = Vec::new();
        for r in 0..1000u64 {
            rows.extend_from_slice(&(r * 8333).to_le_bytes());
            rows.extend_from_slice(&12.5f32.to_le_bytes());
            rows.extend_from_slice(&7u16.to_le_bytes());
        }
        let payload = encode(1, &cols, 14, &rows, 3);
        assert!(payload.len() < 200, "{} bytes", payload.len());
    }

    #[test]
    fn varints() {
        let mut b = Vec::new();
        put_varint(&mut b, 300);
        assert_eq!(b, [0xAC, 0x02]);
        assert_eq!(read_varint(&b), Some((300, 2)));
    }
}
