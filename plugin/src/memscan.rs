//! Memory scan recorder (docs/memory-scan.md): find game state that scripts can't see, such
//! as the transmission's gear, by recording raw memory around the player's car together with
//! values we already know, then ranking offsets against those values offline
//! (`scripts/memscan.py`).
//!
//! At the start of a recording the root block (the player vehicle object) is scanned for
//! pointers, and each pointer's target becomes a region, down to [`MAX_DEPTH`] levels. Every
//! [`INTERVAL`] the recorder copies all regions plus the reference values into one
//! fixed-size frame. Reads go through `ReadProcessMemory` on our own process, so a stale or
//! bad pointer fails the read instead of crashing the game; a failed region is stored as
//! zeros with its valid byte 0.
//!
//! Files (next to the CET mod's telemetry CSVs): `memscan-<time>.json` describes the regions
//! and the frame layout, `memscan-<time>.bin` holds the frames.
//!
//! Poke: hold values at region paths while recording or not, to test candidates, or watch a
//! path's current value; several at once, since some state needs more than one field set
//! together. Pasted as text lines, `path;kind[;value]` (see [`parse_pokes`]), and printed back
//! in the same form so a test can be repeated by pasting it again. Exploratory: a write to
//! the wrong place can crash the game.

use std::ffi::c_void;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows::Win32::System::Threading::GetCurrentProcess;

/// Bytes copied from the root (the vehicle object) and from each pointer target.
const ROOT_SIZE: usize = 0x1000;
const CHILD_SIZE: usize = 0x400;
/// Pointer levels followed below the root.
const MAX_DEPTH: usize = 2;

/// Children copied larger than `CHILD_SIZE`, by path from the vehicle: known big objects
/// whose interesting fields lie further in. `[vehicle+0x2D0]` is the wheeled physics (task
/// 10: drive model parameters near `0xC50`, wheel runtime data from about `0x5E0`).
const LARGE_CHILDREN: [(&[usize], usize); 1] = [(&[0x2D0], 0x1000)];
/// Cap on regions, to bound the frame size.
const MAX_REGIONS: usize = 400;
/// Time between frames.
const INTERVAL: Duration = Duration::from_millis(100);

/// Reference values recorded with each frame, in this order (see the JSON header).
pub const REFS: [&str; 8] = [
    "gear",
    "rpm",
    "speed",
    "throttle",
    "brake",
    "steer",
    "handbrake",
    "shifter",
];

/// One copied block: where it came from (byte offsets from the root through each pointer)
/// and its address when the recording started.
struct Region {
    path: Vec<usize>,
    addr: usize,
    size: usize,
}

pub(crate) fn read(addr: usize, buf: &mut [u8]) -> bool {
    let mut done = 0usize;
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            addr as *const c_void,
            buf.as_mut_ptr().cast(),
            buf.len(),
            Some(&mut done),
        )
    };
    ok.is_ok() && done == buf.len()
}

pub(crate) fn write(addr: usize, bytes: &[u8]) -> bool {
    let mut done = 0usize;
    let ok = unsafe {
        WriteProcessMemory(
            GetCurrentProcess(),
            addr as *const c_void,
            bytes.as_ptr().cast(),
            bytes.len(),
            Some(&mut done),
        )
    };
    ok.is_ok() && done == bytes.len()
}

/// A plausible heap pointer: user-space, 8-aligned, and the first 8 bytes behind it read.
pub(crate) fn looks_like_pointer(v: usize) -> bool {
    (0x1_0000..0x7FFF_0000_0000).contains(&v) && v.is_multiple_of(8) && read(v, &mut [0u8; 8])
}

/// Follow `path` from `root`: each step reads a pointer at that offset of the current block,
/// except the last, which is the offset within the final block.
fn resolve(root: usize, path: &[usize]) -> Option<usize> {
    let mut addr = root;
    for (i, &offset) in path.iter().enumerate() {
        if i + 1 == path.len() {
            return Some(addr + offset);
        }
        let mut p = [0u8; 8];
        if !read(addr + offset, &mut p) {
            return None;
        }
        addr = usize::from_le_bytes(p);
        if !looks_like_pointer(addr) {
            return None;
        }
    }
    Some(addr)
}

/// Discover the regions under `root`, breadth first, without visiting an address twice.
fn discover(root: usize) -> Vec<Region> {
    let mut regions = vec![Region {
        path: vec![],
        addr: root,
        size: ROOT_SIZE,
    }];
    let mut seen = std::collections::HashSet::from([root]);
    let mut level = vec![0usize];
    for _ in 0..MAX_DEPTH {
        let mut next = vec![];
        for &index in &level {
            let (base, size, path) = (
                regions[index].addr,
                regions[index].size,
                regions[index].path.clone(),
            );
            let mut block = vec![0u8; size];
            if !read(base, &mut block) {
                continue;
            }
            for offset in (0..size).step_by(8) {
                let v = usize::from_le_bytes(block[offset..offset + 8].try_into().unwrap());
                if regions.len() >= MAX_REGIONS {
                    return regions;
                }
                if seen.contains(&v) || !looks_like_pointer(v) {
                    continue;
                }
                seen.insert(v);
                let mut child = path.clone();
                child.push(offset);
                let size = LARGE_CHILDREN
                    .iter()
                    .find(|(p, _)| *p == child.as_slice())
                    .map_or(CHILD_SIZE, |&(_, s)| s);
                regions.push(Region {
                    path: child,
                    addr: v,
                    size,
                });
                next.push(regions.len() - 1);
            }
        }
        level = next;
    }
    regions
}

fn path_text(path: &[usize]) -> String {
    if path.is_empty() {
        return "vehicle".into();
    }
    let steps: Vec<String> = path.iter().map(|o| format!("+{o:#x}")).collect();
    format!("vehicle -> {}", steps.join(" -> "))
}

struct Recording {
    regions: Vec<Region>,
    out: BufWriter<File>,
    started: Instant,
    last: Option<Instant>,
    frames: u32,
    name: String,
}

/// A held value: write `bytes` at the address `path` resolves to (from the vehicle), every
/// tick; or, with no bytes, a watch that only reads it.
struct Poke {
    path: Vec<usize>,
    kind: Kind,
    bytes: Option<Vec<u8>>,
    /// The value as pasted, to print it back.
    text: String,
    /// The value read after the last write (or watch read).
    current: Option<String>,
    writes: u32,
    failures: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    I32,
    U32,
    I8,
    U8,
    I16,
    F32,
    U64,
}

impl Kind {
    fn parse(s: &str) -> Option<Kind> {
        Some(match &*s.trim().to_lowercase() {
            "i32" => Kind::I32,
            "u32" => Kind::U32,
            "i8" => Kind::I8,
            "u8" => Kind::U8,
            "i16" => Kind::I16,
            "f32" => Kind::F32,
            "u64" | "ptr" => Kind::U64,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Kind::I32 => "i32",
            Kind::U32 => "u32",
            Kind::I8 => "i8",
            Kind::U8 => "u8",
            Kind::I16 => "i16",
            Kind::F32 => "f32",
            Kind::U64 => "u64",
        }
    }

    fn size(self) -> usize {
        match self {
            Kind::I8 | Kind::U8 => 1,
            Kind::I16 => 2,
            Kind::I32 | Kind::U32 | Kind::F32 => 4,
            Kind::U64 => 8,
        }
    }

    /// Little-endian bytes for a value (decimal, or 0x hex for the integer kinds).
    fn encode(self, value: &str) -> Option<Vec<u8>> {
        let v = value.trim();
        if self == Kind::F32 {
            return v.parse::<f32>().ok().map(|f| f.to_le_bytes().to_vec());
        }
        let n: i128 = match v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
            Some(hex) => i128::from_str_radix(hex, 16).ok()?,
            None => v.parse().ok()?,
        };
        Some(match self {
            Kind::I32 => i32::try_from(n).ok()?.to_le_bytes().to_vec(),
            Kind::U32 => u32::try_from(n).ok()?.to_le_bytes().to_vec(),
            Kind::I8 => i8::try_from(n).ok()?.to_le_bytes().to_vec(),
            Kind::U8 => u8::try_from(n).ok()?.to_le_bytes().to_vec(),
            Kind::I16 => i16::try_from(n).ok()?.to_le_bytes().to_vec(),
            Kind::U64 => u64::try_from(n).ok()?.to_le_bytes().to_vec(),
            Kind::F32 => unreachable!(),
        })
    }

    /// The value in `b` (at least `size()` bytes).
    fn decode(self, b: &[u8; 8]) -> String {
        let [b0, b1, b2, b3, ..] = *b;
        let four = [b0, b1, b2, b3];
        match self {
            Kind::I32 => i32::from_le_bytes(four).to_string(),
            Kind::U32 => u32::from_le_bytes(four).to_string(),
            Kind::I8 => (b0 as i8).to_string(),
            Kind::U8 => b0.to_string(),
            Kind::I16 => i16::from_le_bytes([b0, b1]).to_string(),
            Kind::F32 => f32::from_le_bytes(four).to_string(),
            Kind::U64 => format!("{:#x}", u64::from_le_bytes(*b)),
        }
    }
}

/// One parsed poke line.
#[derive(Debug, PartialEq)]
pub enum PokeCommand {
    /// Drop every hold and watch.
    Clear,
    /// Search a block once for a value: the block `path` points to (every offset followed
    /// as a pointer; empty = the vehicle object), or with `None` every block the vehicle
    /// object points to. `size` bytes from the block's start.
    Find {
        path: Option<Vec<usize>>,
        kind: Kind,
        value: String,
        size: usize,
    },
    /// Hold `value` (with `Some`) or watch (with `None`) at `path`.
    Set {
        path: Vec<usize>,
        kind: Kind,
        value: Option<String>,
    },
}

/// A path of offsets from the vehicle, as the analysis prints them ("vehicle -> +0x5f8 ->
/// +0x3a4"), or plain ("0x5f8 0x3a4", "0x5f8,0x3a4"). Offsets are always hex here, so "0x"
/// is optional.
fn parse_path(text: &str) -> Result<Vec<usize>, String> {
    let path = text
        .split(|c: char| c == ',' || c == '>' || c.is_whitespace())
        .map(|s| s.trim().trim_start_matches('+').trim_end_matches('-'))
        .filter(|s| !s.is_empty() && *s != "vehicle")
        .map(|s| {
            let hex = s
                .strip_prefix("0x")
                .or_else(|| s.strip_prefix("0X"))
                .unwrap_or(s);
            usize::from_str_radix(hex, 16).map_err(|_| format!("bad offset {s:?}"))
        })
        .collect::<Result<Vec<usize>, String>>()?;
    if path.is_empty() {
        return Err("empty path".into());
    }
    Ok(path)
}

/// `find path;kind;value[;size]`: path `*` for every block the vehicle points to, `vehicle`
/// for the vehicle object itself; size in hex, default 0x2000.
fn parse_find(rest: &str) -> Result<PokeCommand, String> {
    let parts: Vec<&str> = rest.split(';').map(str::trim).collect();
    if !(3..=4).contains(&parts.len()) {
        return Err("expected find path;kind;value[;size]".into());
    }
    let path = match parts[0] {
        "*" => None,
        "vehicle" | "" => Some(Vec::new()),
        p => Some(parse_path(p)?),
    };
    let kind = Kind::parse(parts[1]).ok_or("bad kind")?;
    kind.encode(parts[2])
        .ok_or_else(|| format!("bad {} value", kind.name()))?;
    let size = match parts.get(3) {
        Some(t) => usize::from_str_radix(t.trim_start_matches("0x"), 16)
            .map_err(|_| format!("bad size {t:?}"))?,
        None => 0x2000,
    };
    Ok(PokeCommand::Find {
        path,
        kind,
        value: parts[2].to_string(),
        size: size.min(0x10000),
    })
}

/// Follow every offset in `path` from `root` as a pointer: the block it ends at.
fn block(root: usize, path: &[usize]) -> Option<usize> {
    let mut addr = root;
    for &offset in path {
        let mut p = [0u8; 8];
        if !read(addr + offset, &mut p) {
            return None;
        }
        addr = usize::from_le_bytes(p);
        if !looks_like_pointer(addr) {
            return None;
        }
    }
    Some(addr)
}

/// Offsets in `size` bytes at `addr` (aligned to the kind's size) holding `value`; floats
/// match within 1e-4 relative. Unreadable pages are skipped.
fn find_in(addr: usize, size: usize, kind: Kind, value: &str) -> Vec<usize> {
    let Some(want) = kind.encode(value) else {
        return Vec::new();
    };
    let target = value.trim().parse::<f32>().unwrap_or(f32::NAN);
    let step = kind.size();
    let mut hits = Vec::new();
    for page in (0..size).step_by(0x1000) {
        let mut buf = vec![0u8; 0x1000.min(size - page)];
        if !read(addr + page, &mut buf) {
            continue;
        }
        for (i, chunk) in buf.chunks_exact(step).enumerate() {
            let matched = if kind == Kind::F32 {
                let v = f32::from_le_bytes(chunk.try_into().unwrap_or_default());
                (v - target).abs() <= 1e-4 * target.abs().max(1.0)
            } else {
                chunk == want.as_slice()
            };
            if matched {
                hits.push(page + i * step);
            }
        }
    }
    hits
}

/// Parse pasted poke text: one command per line (or separated by `|`), each
/// `path;kind[;value]`, for example `0x5f8 0x3a4;i32;1`. Without a value it is a watch.
/// `clear` drops everything; blank lines and `#` comments are skipped. Kinds: i32, u32, i8,
/// u8, i16, f32, u64 (or ptr). Every line must parse, or nothing is applied.
pub fn parse_pokes(text: &str) -> Result<Vec<PokeCommand>, String> {
    let mut out = Vec::new();
    for (n, line) in text.split(['\n', '|']).enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.eq_ignore_ascii_case("clear") {
            out.push(PokeCommand::Clear);
            continue;
        }
        let err = |e: String| format!("line {}: {e} in {line:?}", n + 1);
        if let Some(rest) = line.strip_prefix("find ") {
            out.push(parse_find(rest).map_err(err)?);
            continue;
        }
        let parts: Vec<&str> = line.split(';').map(str::trim).collect();
        if !(2..=3).contains(&parts.len()) {
            return Err(err("expected path;kind[;value]".into()));
        }
        let path = parse_path(parts[0]).map_err(err)?;
        let kind = Kind::parse(parts[1])
            .ok_or_else(|| err("kind must be i32, u32, i8, u8, i16, f32 or u64".into()))?;
        let value = match parts.get(2).filter(|v| !v.is_empty()) {
            Some(v) => {
                kind.encode(v)
                    .ok_or_else(|| err(format!("bad {} value", kind.name())))?;
                Some(v.to_string())
            }
            None => None,
        };
        out.push(PokeCommand::Set { path, kind, value });
    }
    Ok(out)
}

#[derive(Default)]
pub struct Memscan {
    recording: Option<Recording>,
    pokes: Vec<Poke>,
    /// Find commands waiting for a vehicle, and the last results.
    finds: Vec<PokeCommand>,
    found: String,
    pub message: String,
}

/// The CET mod's folder (where the telemetry CSVs go), from the game exe's folder.
fn out_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.parent()
        .unwrap_or(std::path::Path::new("."))
        .join("plugins/cyber_engine_tweaks/mods/dryverpunk")
}

impl Memscan {
    /// Start (scanning regions under `vehicle`) or stop a recording.
    pub fn toggle(&mut self, vehicle: usize) {
        if let Some(rec) = self.recording.take() {
            self.message = format!(
                "saved {} ({} frames, {} regions)",
                rec.name,
                rec.frames,
                rec.regions.len()
            );
            return;
        }
        if vehicle == 0 {
            self.message = "get in a car to record".into();
            return;
        }
        let regions = discover(vehicle);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let name = format!("memscan-{stamp}");
        let dir = out_dir();
        let frame_bytes = 8 + REFS.len() * 4 + regions.iter().map(|r| 1 + r.size).sum::<usize>();
        let header = format!(
            "{{\"version\":1,\"interval_ms\":{},\"refs\":[{}],\"frame_bytes\":{},\"regions\":[{}]}}",
            INTERVAL.as_millis(),
            REFS.iter().map(|r| format!("\"{r}\"")).collect::<Vec<_>>().join(","),
            frame_bytes,
            regions
                .iter()
                .map(|r| format!(
                    "{{\"path\":[{}],\"name\":\"{}\",\"addr\":\"{:#x}\",\"size\":{}}}",
                    r.path.iter().map(|o| o.to_string()).collect::<Vec<_>>().join(","),
                    path_text(&r.path),
                    r.addr,
                    r.size
                ))
                .collect::<Vec<_>>()
                .join(",")
        );
        let opened = std::fs::write(dir.join(format!("{name}.json")), header)
            .and_then(|_| File::create(dir.join(format!("{name}.bin"))));
        match opened {
            Ok(file) => {
                self.message = format!(
                    "recording {name}: {} regions, {} KB per frame",
                    regions.len(),
                    frame_bytes / 1024
                );
                self.recording = Some(Recording {
                    regions,
                    out: BufWriter::new(file),
                    started: Instant::now(),
                    last: None,
                    frames: 0,
                    name,
                });
            }
            Err(e) => self.message = format!("could not write {}: {e}", dir.display()),
        }
    }

    /// Record a frame if one is due. Frame: f64 seconds, the [`REFS`] as f32, then per region
    /// a valid byte and its bytes (zeros if unreadable). Regions are re-read at the address
    /// found at the start; the analysis can check a pointer moved by its valid byte.
    pub fn tick(&mut self, refs: &[f32; REFS.len()]) {
        let Some(rec) = &mut self.recording else {
            return;
        };
        if rec.last.is_some_and(|t| t.elapsed() < INTERVAL) {
            return;
        }
        rec.last = Some(Instant::now());
        let mut frame = Vec::with_capacity(8 + refs.len() * 4);
        frame.extend_from_slice(&rec.started.elapsed().as_secs_f64().to_le_bytes());
        for r in refs {
            frame.extend_from_slice(&r.to_le_bytes());
        }
        for region in &rec.regions {
            let start = frame.len() + 1;
            frame.push(0);
            frame.resize(start + region.size, 0);
            if read(region.addr, &mut frame[start..]) {
                frame[start - 1] = 1;
            } else {
                frame[start..].fill(0);
            }
        }
        if let Err(e) = rec.out.write_all(&frame) {
            self.message = format!("write failed: {e}");
            self.recording = None;
            return;
        }
        rec.frames += 1;
    }

    /// Apply parsed poke commands: `Clear` drops all; `Set` adds a hold or watch, replacing
    /// any at the same path.
    pub fn apply_commands(&mut self, commands: Vec<PokeCommand>) {
        for c in commands {
            match c {
                PokeCommand::Clear => {
                    self.pokes.clear();
                    self.found.clear();
                }
                find @ PokeCommand::Find { .. } => self.finds.push(find),
                PokeCommand::Set { path, kind, value } => {
                    self.pokes.retain(|p| p.path != path);
                    self.pokes.push(Poke {
                        path,
                        kind,
                        bytes: value.as_deref().and_then(|v| kind.encode(v)),
                        text: value.unwrap_or_default(),
                        current: None,
                        writes: 0,
                        failures: 0,
                    });
                }
            }
        }
    }

    /// Apply the holds and read every poke back, on the current vehicle (game thread), in the
    /// order they were set.
    pub fn apply_poke(&mut self, vehicle: usize) {
        if vehicle == 0 {
            return;
        }
        for find in std::mem::take(&mut self.finds) {
            self.run_find(vehicle, &find);
        }
        for poke in &mut self.pokes {
            let Some(addr) = resolve(vehicle, &poke.path) else {
                poke.failures += 1;
                poke.current = None;
                continue;
            };
            if let Some(bytes) = &poke.bytes {
                if write(addr, bytes) {
                    poke.writes += 1;
                } else {
                    poke.failures += 1;
                }
            }
            let mut b = [0u8; 8];
            poke.current = read(addr, &mut b[..poke.kind.size()]).then(|| poke.kind.decode(&b));
        }
    }

    /// Run one find and add its results (as pasteable watch lines, with the two floats after
    /// each hit for context) to `found`.
    fn run_find(&mut self, vehicle: usize, find: &PokeCommand) {
        let PokeCommand::Find {
            path,
            kind,
            value,
            size,
        } = find
        else {
            return;
        };
        let blocks: Vec<Vec<usize>> = match path {
            Some(p) => vec![p.clone()],
            None => {
                // Every pointer in the vehicle object's first 0x1000 bytes, once per target.
                let mut seen = Vec::new();
                let mut out = Vec::new();
                for o in (0..0x1000).step_by(8) {
                    let mut b = [0u8; 8];
                    let v =
                        usize::from_le_bytes(if read(vehicle + o, &mut b) { b } else { [0; 8] });
                    if !seen.contains(&v) && looks_like_pointer(v) {
                        seen.push(v);
                        out.push(vec![o]);
                    }
                }
                out
            }
        };
        let mut lines = Vec::new();
        for p in &blocks {
            let Some(addr) = block(vehicle, p) else {
                continue;
            };
            for off in find_in(addr, *size, *kind, value) {
                let next = [4, 8].map(|d| {
                    let mut b = [0u8; 4];
                    if read(addr + off + d, &mut b) {
                        format!("{}", f32::from_le_bytes(b))
                    } else {
                        "?".into()
                    }
                });
                let mut full = p.clone();
                full.push(off);
                let path: Vec<String> = full.iter().map(|o| format!("{o:#x}")).collect();
                lines.push(format!(
                    "{};{}   # then {}, {}",
                    path.join(" "),
                    kind.name(),
                    next[0],
                    next[1]
                ));
            }
        }
        let shown = lines.len().min(30);
        self.found = format!(
            "\n  find {} = {value} in {} block(s): {} hit(s){}\n{}",
            match path {
                None => "*".to_string(),
                Some(p) => path_text(p),
            },
            blocks.len(),
            lines.len(),
            if lines.len() > shown {
                ", first 30"
            } else {
                ""
            },
            lines[..shown]
                .iter()
                .map(|l| format!("    {l}"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }

    /// The pokes as pasteable lines (`path;kind[;value]`), to repeat a test.
    pub fn poke_text(&self) -> String {
        self.pokes
            .iter()
            .map(|p| {
                let path: Vec<String> = p.path.iter().map(|o| format!("{o:#x}")).collect();
                let value = if p.bytes.is_some() {
                    format!(";{}", p.text)
                } else {
                    String::new()
                };
                format!("{};{}{value}", path.join(" "), p.kind.name())
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn status(&self) -> String {
        let rec = match &self.recording {
            Some(r) => format!("recording {} frames", r.frames),
            None => "idle".into(),
        };
        let poke: String = self
            .pokes
            .iter()
            .map(|p| {
                let now = p.current.as_deref().unwrap_or("unreadable");
                match &p.bytes {
                    Some(_) => format!(
                        "\n  hold {} {} = {} (now {now}; {} writes, {} failed)",
                        path_text(&p.path),
                        p.kind.name(),
                        p.text,
                        p.writes,
                        p.failures
                    ),
                    None => format!("\n  watch {} {} = {now}", path_text(&p.path), p.kind.name()),
                }
            })
            .collect();
        format!("memscan {rec}{poke}{}  {}", self.found, self.message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pasted_lines() {
        let c = parse_pokes("0x5f8 0x3a4;i32;1\nvehicle -> +0x5f8 -> +0x3a8; I32 ; -1 # neutral\n\n2d0 c10;f32|clear").unwrap();
        assert_eq!(
            c,
            vec![
                PokeCommand::Set {
                    path: vec![0x5f8, 0x3a4],
                    kind: Kind::I32,
                    value: Some("1".into())
                },
                PokeCommand::Set {
                    path: vec![0x5f8, 0x3a8],
                    kind: Kind::I32,
                    value: Some("-1".into())
                },
                PokeCommand::Set {
                    path: vec![0x2d0, 0xc10],
                    kind: Kind::F32,
                    value: None
                },
                PokeCommand::Clear,
            ]
        );
    }

    #[test]
    fn parses_find() {
        assert_eq!(
            parse_pokes("find 0x2d0;f32;45").unwrap(),
            vec![PokeCommand::Find {
                path: Some(vec![0x2d0]),
                kind: Kind::F32,
                value: "45".into(),
                size: 0x2000
            }]
        );
        assert_eq!(
            parse_pokes("find *;f32;45;1000").unwrap(),
            vec![PokeCommand::Find {
                path: None,
                kind: Kind::F32,
                value: "45".into(),
                size: 0x1000
            }]
        );
        assert!(parse_pokes("find 0x2d0;f32").is_err());
    }

    #[test]
    fn finds_values_in_memory() {
        let mut buf = [0f32; 64];
        buf[10] = 45.0;
        buf[11] = 120.0;
        buf[40] = 45.000_002;
        let hits = find_in(buf.as_ptr() as usize, 256, Kind::F32, "45");
        assert_eq!(hits, vec![40, 160]);
    }

    #[test]
    fn rejects_bad_lines() {
        assert!(parse_pokes("0x5f8;i33;1").is_err());
        assert!(parse_pokes("0x5f8;u8;300").is_err());
        assert!(parse_pokes("zz;i32;1").is_err());
        assert!(parse_pokes("0x5f8").is_err());
        assert!(parse_pokes(";i32;1").is_err());
    }

    #[test]
    fn encodes_values() {
        assert_eq!(Kind::I32.encode("-1"), Some(vec![0xff; 4]));
        assert_eq!(Kind::U8.encode("0x10"), Some(vec![0x10]));
        assert_eq!(Kind::F32.encode("1.5"), Some(1.5f32.to_le_bytes().to_vec()));
    }

    #[test]
    fn prints_back_pasteable() {
        let mut m = Memscan::default();
        m.apply_commands(parse_pokes("0x5f8 0x3a4;i32;1\n0x2d0 0xc10;f32").unwrap());
        assert_eq!(m.poke_text(), "0x5f8 0x3a4;i32;1\n0x2d0 0xc10;f32");
        assert_eq!(parse_pokes(&m.poke_text()).unwrap().len(), 2);
    }
}
