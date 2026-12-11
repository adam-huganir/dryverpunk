//! A minimal zip writer for bug report bundles: each file deflated (or stored when deflate
//! doesn't make it smaller, as for an already compressed `.drvp`), UTF-8 names, no zip64
//! (each file and the archive under 4 GiB).

use std::io::{self, Write};

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
/// Version needed to extract: 2.0 (deflate).
const VERSION: u16 = 20;
/// General purpose flag: names are UTF-8.
const UTF8: u16 = 1 << 11;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;

/// CRC-32 (IEEE), as zip uses.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// MS-DOS `(time, date)` for `unix` seconds (UTC), as zip headers hold them; 1980-01-01 for
/// earlier times.
pub fn dos_time(unix: u64) -> (u16, u16) {
    let days = (unix / 86_400) as i64;
    let secs = unix % 86_400;
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    if year < 1980 {
        return (0, (1 << 5) | 1);
    }
    let time = ((secs / 3600) << 11) | (((secs / 60) % 60) << 5) | ((secs % 60) / 2);
    let date = (((year - 1980) as u64) << 9) | ((month as u64) << 5) | day as u64;
    (time as u16, date as u16)
}

/// Write a zip of `files` (`(name, contents)`) to `out`, dated `unix` seconds.
pub fn write(out: &mut impl Write, files: &[(&str, &[u8])], unix: u64) -> io::Result<()> {
    let (time, date) = dos_time(unix);
    let too_big = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "zip without zip64: under 4 GiB",
        )
    };
    let mut offset = 0u32;
    let mut central = Vec::new();
    for (name, data) in files {
        let deflated = miniz_oxide::deflate::compress_to_vec(data, 6);
        let (method, body) = if deflated.len() < data.len() {
            (DEFLATED, deflated.as_slice())
        } else {
            (STORED, *data)
        };
        let crc = crc32(data);
        let size = u32::try_from(data.len()).map_err(|_| too_big())?;
        let packed = u32::try_from(body.len()).map_err(|_| too_big())?;
        let name_len = u16::try_from(name.len()).map_err(|_| too_big())?;
        let mut header = Vec::with_capacity(30 + name.len());
        header.extend(LOCAL.to_le_bytes());
        for v in [VERSION, UTF8, method, time, date] {
            header.extend(v.to_le_bytes());
        }
        for v in [crc, packed, size] {
            header.extend(v.to_le_bytes());
        }
        header.extend(name_len.to_le_bytes());
        header.extend(0u16.to_le_bytes());
        header.extend(name.as_bytes());

        central.extend(CENTRAL.to_le_bytes());
        for v in [VERSION, VERSION, UTF8, method, time, date] {
            central.extend(v.to_le_bytes());
        }
        for v in [crc, packed, size] {
            central.extend(v.to_le_bytes());
        }
        // Name length, extra, comment, disk, internal attributes.
        for v in [name_len, 0, 0, 0, 0] {
            central.extend(v.to_le_bytes());
        }
        // External attributes, then where the local header is.
        central.extend(0u32.to_le_bytes());
        central.extend(offset.to_le_bytes());
        central.extend(name.as_bytes());

        out.write_all(&header)?;
        out.write_all(body)?;
        offset = u32::try_from(header.len() + body.len())
            .ok()
            .and_then(|n| offset.checked_add(n))
            .ok_or_else(too_big)?;
    }
    let count = u16::try_from(files.len()).map_err(|_| too_big())?;
    let central_len = u32::try_from(central.len()).map_err(|_| too_big())?;
    out.write_all(&central)?;
    let mut end = Vec::with_capacity(22);
    end.extend(END.to_le_bytes());
    // This disk, the central directory's disk, entries here, entries in all.
    for v in [0, 0, count, count] {
        end.extend(v.to_le_bytes());
    }
    end.extend(central_len.to_le_bytes());
    end.extend(offset.to_le_bytes());
    end.extend(0u16.to_le_bytes());
    out.write_all(&end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16_at(b: &[u8], i: usize) -> u16 {
        u16::from_le_bytes([b[i], b[i + 1]])
    }
    fn u32_at(b: &[u8], i: usize) -> u32 {
        u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
    }

    #[test]
    fn crc_and_dates_match_known_values() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
        // 2026-12-10 22:00:34 UTC.
        let (time, date) = dos_time(1_796_940_034);
        assert_eq!(date >> 9, 2026 - 1980);
        assert_eq!((date >> 5) & 0xF, 12);
        assert_eq!(date & 0x1F, 10);
        assert_eq!(
            (time >> 11, (time >> 5) & 0x3F, (time & 0x1F) * 2),
            (22, 0, 34)
        );
        assert_eq!(dos_time(0), (0, (1 << 5) | 1));
    }

    #[test]
    fn reads_back_through_the_central_directory() {
        let text = "a log line\n".repeat(200);
        // Already compressed, like a `.drvp`: deflate can't shrink it again.
        let noise = miniz_oxide::deflate::compress_to_vec(text.as_bytes(), 10);
        let files: [(&str, &[u8]); 2] = [
            ("plugin.log", text.as_bytes()),
            ("telemetry-1.drvp", &noise),
        ];
        let mut zip = Vec::new();
        write(&mut zip, &files, 1_796_940_034).unwrap();

        let end = zip.len() - 22;
        assert_eq!(u32_at(&zip, end), END);
        assert_eq!(u16_at(&zip, end + 10), 2);
        let mut at = u32_at(&zip, end + 16) as usize;
        for (name, data) in files {
            assert_eq!(u32_at(&zip, at), CENTRAL);
            let method = u16_at(&zip, at + 10);
            let (crc, packed) = (u32_at(&zip, at + 16), u32_at(&zip, at + 20) as usize);
            let name_len = u16_at(&zip, at + 28) as usize;
            assert_eq!(&zip[at + 46..at + 46 + name_len], name.as_bytes());
            let local = u32_at(&zip, at + 42) as usize;
            assert_eq!(u32_at(&zip, local), LOCAL);
            let start = local + 30 + u16_at(&zip, local + 26) as usize;
            let body = &zip[start..start + packed];
            let unpacked = match method {
                DEFLATED => miniz_oxide::inflate::decompress_to_vec(body).unwrap(),
                _ => body.to_vec(),
            };
            assert_eq!(unpacked, data);
            assert_eq!(crc, crc32(data));
            at += 46 + name_len;
        }
        // Text shrinks; the compressed data doesn't, so it is stored.
        let methods: Vec<u16> = {
            let first = u32_at(&zip, end + 16) as usize;
            let second = first + 46 + "plugin.log".len();
            vec![u16_at(&zip, first + 10), u16_at(&zip, second + 10)]
        };
        assert_eq!(methods, [DEFLATED, STORED]);
    }
}
