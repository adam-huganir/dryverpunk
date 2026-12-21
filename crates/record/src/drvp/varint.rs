//! LEB128 numbers.

pub fn put(buf: &mut Vec<u8>, mut v: u64) {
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

/// The number at the start of `data`, and the bytes it took.
pub fn read(data: &[u8]) -> Option<(u64, usize)> {
    let mut v = 0u64;
    for (i, &b) in data.iter().enumerate().take(10) {
        v |= u64::from(b & 0x7F) << (7 * i);
        if b & 0x80 == 0 {
            return Some((v, i + 1));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn round_trips() {
        let mut b = Vec::new();
        super::put(&mut b, 300);
        assert_eq!(b, [0xAC, 0x02]);
        assert_eq!(super::read(&b), Some((300, 2)));
    }
}
