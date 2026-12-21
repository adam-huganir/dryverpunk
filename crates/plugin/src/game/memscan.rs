//! Memory scan recorder (docs/internals/memory-scan.md): find game state that scripts can't see, such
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
//! File (next to the telemetry recordings): `memscan-<time>.drvp`. Its meta chunk lists the
//! regions; each `memscan` event is one frame.
//!
//! Poke: hold values at region paths while recording or not, to test candidates, or watch a
//! path's current value; several at once, since some state needs more than one field set
//! together. Pasted as text lines, `path;kind[;value]` (see [`parse_pokes`]), and printed back
//! in the same form so a test can be repeated by pasting it again. A write to the wrong place
//! can crash the game.

use std::path::Path;
use std::time::{Duration, Instant};

use dryverpunk_record::drvp::{Handle, Schema, Session, Ty};
use serde_json::json;

use super::mem::{block, looks_like_pointer, read, resolve, write};
use super::offsets::{PHYSICS_BEFORE_DATA, PHYSICS_DATA};
use dryverpunk_plumbing::paths::out_dir;

/// Bytes copied from the root (the vehicle object) and from each pointer target.
const ROOT_SIZE: usize = 0x1000;
const CHILD_SIZE: usize = 0x400;
/// Pointer levels followed below the root.
const MAX_DEPTH: usize = 2;

/// Children copied larger than `CHILD_SIZE`, by path from the vehicle: known big objects
/// whose interesting fields lie further in. The first is the wheeled physics (drive model
/// parameters near `MAX_WHEEL_TURN`, wheel runtime data from `WHEELS`).
const LARGE_CHILDREN: [(&[usize], usize); 1] = [(&[PHYSICS_DATA - PHYSICS_BEFORE_DATA], 0x1000)];
/// Cap on regions, to bound the frame size.
const MAX_REGIONS: usize = 400;
/// Time between frames.
const INTERVAL: Duration = Duration::from_millis(100);

/// Reference values recorded with each frame, in this order.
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
    session: Session,
    frames_stream: Handle,
    last: Option<Instant>,
    frames: u32,
    name: String,
}

/// One event per frame: the [`REFS`], then per region a valid byte and its bytes (zeros if
/// unreadable).
fn frame_schema() -> Schema {
    let mut schema = Schema::events("memscan", "One memory scan frame");
    for name in REFS {
        schema.add(name, Ty::F32, "", "Reference value");
    }
    schema.add(
        "regions",
        Ty::Bytes,
        "",
        "Per region in the meta's order: a valid byte, then its bytes",
    );
    schema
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
    /// Search blocks once for a value; `size` bytes from each block's start.
    Find {
        scope: Scope,
        kind: Kind,
        value: String,
        size: usize,
    },
    /// Search blocks once for places where at least `min` of several f32 `values` lie within
    /// `window` bytes of each other: how a struct holding known values (a TweakDB preset
    /// copied into the engine) shows up.
    FindSet {
        scope: Scope,
        values: Vec<f32>,
        size: usize,
        window: usize,
        min: usize,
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

/// Which blocks a find searches.
#[derive(Clone, Debug, PartialEq)]
pub enum Scope {
    /// The block a path points to (every offset followed as a pointer; empty = the vehicle).
    Path(Vec<usize>),
    /// Every block the vehicle object points to (`*`).
    Children,
    /// Those, and every block they point to in their first 0x400 bytes (`**`).
    Grandchildren,
}

fn parse_scope(text: &str) -> Result<Scope, String> {
    Ok(match text {
        "*" => Scope::Children,
        "**" => Scope::Grandchildren,
        "vehicle" | "" => Scope::Path(Vec::new()),
        p => Scope::Path(parse_path(p)?),
    })
}

fn parse_hex(text: &str) -> Result<usize, String> {
    usize::from_str_radix(text.trim_start_matches("0x"), 16)
        .map_err(|_| format!("bad size {text:?}"))
}

/// `find path;kind;value[;size]`: path `*` for every block the vehicle points to, `**` for
/// those and the blocks they point to, `vehicle` for the vehicle object itself; size in hex,
/// default 0x2000.
fn parse_find(rest: &str) -> Result<PokeCommand, String> {
    let parts: Vec<&str> = rest.split(';').map(str::trim).collect();
    if !(3..=4).contains(&parts.len()) {
        return Err("expected find path;kind;value[;size]".into());
    }
    let scope = parse_scope(parts[0])?;
    let kind = Kind::parse(parts[1]).ok_or("bad kind")?;
    kind.encode(parts[2])
        .ok_or_else(|| format!("bad {} value", kind.name()))?;
    let size = parts.get(3).map_or(Ok(0x2000), |t| parse_hex(t))?;
    Ok(PokeCommand::Find {
        scope,
        kind,
        value: parts[2].to_string(),
        size: size.min(0x10000),
    })
}

/// `findset path;v1,v2,...[;size[;window[;min]]]`: f32 values; size and window in hex
/// (defaults 0x2000 and 0x140), min (default 3) is how many different values must fall in one
/// window.
fn parse_findset(rest: &str) -> Result<PokeCommand, String> {
    let parts: Vec<&str> = rest.split(';').map(str::trim).collect();
    if !(2..=5).contains(&parts.len()) {
        return Err("expected findset path;v1,v2,...[;size[;window[;min]]]".into());
    }
    let scope = parse_scope(parts[0])?;
    let values = parts[1]
        .split(',')
        .map(|v| {
            v.trim()
                .parse::<f32>()
                .map_err(|_| format!("bad value {v:?}"))
        })
        .collect::<Result<Vec<f32>, String>>()?;
    let size = parts.get(2).map_or(Ok(0x2000), |t| parse_hex(t))?;
    let window = parts.get(3).map_or(Ok(0x140), |t| parse_hex(t))?;
    let min = match parts.get(4) {
        Some(t) => t.parse::<usize>().map_err(|_| format!("bad min {t:?}"))?,
        None => 3,
    };
    if values.len() < 2 || min < 2 {
        return Err("findset needs at least 2 values and min 2".into());
    }
    Ok(PokeCommand::FindSet {
        scope,
        values,
        size: size.min(0x10000),
        window,
        min,
    })
}

/// The blocks a scope covers, as paths from the vehicle (deduplicated by address).
fn scope_blocks(vehicle: usize, scope: &Scope) -> Vec<Vec<usize>> {
    let pointers_in = |addr: usize, len: usize| -> Vec<(usize, usize)> {
        let mut buf = vec![0u8; len];
        if !read(addr, &mut buf) {
            return Vec::new();
        }
        buf.as_chunks::<8>()
            .0
            .iter()
            .enumerate()
            .map(|(i, &b)| (i * 8, usize::from_le_bytes(b)))
            .filter(|&(_, v)| looks_like_pointer(v))
            .collect()
    };
    match scope {
        Scope::Path(p) => vec![p.clone()],
        Scope::Children | Scope::Grandchildren => {
            let mut seen = std::collections::HashSet::from([vehicle]);
            let mut out = Vec::new();
            for (o, v) in pointers_in(vehicle, 0x1000) {
                if seen.insert(v) {
                    out.push((vec![o], v));
                }
            }
            if *scope == Scope::Grandchildren {
                let children: Vec<(Vec<usize>, usize)> = out.clone();
                for (path, addr) in children {
                    for (o, v) in pointers_in(addr, 0x400) {
                        if seen.insert(v) {
                            let mut child = path.clone();
                            child.push(o);
                            out.push((child, v));
                        }
                    }
                }
            }
            out.into_iter().map(|(p, _)| p).collect()
        }
    }
}

/// Windows (start offsets) in `size` bytes at `addr` where at least `min` different
/// `values` (f32, within 1e-4 relative) lie within `window` bytes; each with the matched
/// (offset, value) pairs. Overlapping windows are merged into the first.
fn find_set_in(
    addr: usize,
    size: usize,
    values: &[f32],
    window: usize,
    min: usize,
) -> Vec<Vec<(usize, f32)>> {
    let mut hits: Vec<(usize, usize)> = Vec::new(); // (offset, value index)
    for page in (0..size).step_by(0x1000) {
        let mut buf = vec![0u8; 0x1000.min(size - page)];
        if !read(addr + page, &mut buf) {
            continue;
        }
        for (i, &chunk) in buf.as_chunks::<4>().0.iter().enumerate() {
            let v = f32::from_le_bytes(chunk);
            if let Some(k) = values
                .iter()
                .position(|t| (v - t).abs() <= 1e-4 * t.abs().max(1e-3))
            {
                hits.push((page + i * 4, k));
            }
        }
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < hits.len() {
        let start = hits[i].0;
        let group: Vec<(usize, usize)> = hits[i..]
            .iter()
            .take_while(|(o, _)| *o < start + window)
            .copied()
            .collect();
        let distinct = group
            .iter()
            .map(|&(_, k)| k)
            .collect::<std::collections::HashSet<_>>()
            .len();
        if distinct >= min {
            out.push(group.iter().map(|&(o, k)| (o, values[k])).collect());
            i += group.len();
        } else {
            i += 1;
        }
    }
    out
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
/// `path;kind[;value]`, for example `0xbc8 0x1c4;i32;1`. Without a value it is a watch.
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
        if let Some(rest) = line.strip_prefix("findset ") {
            out.push(parse_findset(rest).map_err(err)?);
            continue;
        }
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

impl Memscan {
    /// Start (scanning regions under `vehicle`) or stop a recording.
    pub fn toggle(&mut self, vehicle: usize) {
        if let Some(rec) = self.recording.take() {
            let (_, error) = rec.session.close();
            self.message = match error {
                None => format!(
                    "saved {} ({} frames, {} regions)",
                    rec.name,
                    rec.frames,
                    rec.regions.len()
                ),
                Some(e) => format!("{} failed: {e}", rec.name),
            };
            return;
        }
        if vehicle == 0 {
            self.message = "get in a car to record".into();
            return;
        }
        self.start(vehicle, &out_dir());
    }

    /// Scan the regions under `vehicle` and open `memscan-<time>.drvp` in `dir`.
    fn start(&mut self, vehicle: usize, dir: &Path) {
        let regions = discover(vehicle);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let name = format!("memscan-{stamp}.drvp");
        let session = match Session::create(&dir.join(&name)) {
            Ok(session) => session,
            Err(e) => {
                self.message = format!("could not write {}: {e}", dir.display());
                return;
            }
        };
        let regions_meta: Vec<_> = regions
            .iter()
            .map(|r| {
                json!({
                    "path": r.path,
                    "name": path_text(&r.path),
                    "addr": format!("{:#x}", r.addr),
                    "size": r.size,
                })
            })
            .collect();
        session.sink().meta(&json!({
            "memscan": {
                "interval_ms": INTERVAL.as_millis(),
                "refs": REFS,
                "regions": regions_meta,
            }
        }));
        let frames_stream = session.sink().register(&frame_schema());
        let frame_bytes = regions.iter().map(|r| 1 + r.size).sum::<usize>();
        self.message = format!(
            "recording {name}: {} regions, {} KB per frame",
            regions.len(),
            frame_bytes / 1024
        );
        self.recording = Some(Recording {
            regions,
            session,
            frames_stream,
            last: None,
            frames: 0,
            name,
        });
    }

    /// Whether a recording is running.
    pub fn recording(&self) -> bool {
        self.recording.is_some()
    }

    /// Debug tools off: stop any recording and drop every poke, watch and queued find.
    pub fn off(&mut self) {
        if self.recording.is_some() {
            self.toggle(0);
        }
        if !self.pokes.is_empty() || !self.finds.is_empty() || !self.found.is_empty() {
            self.apply_commands(vec![PokeCommand::Clear]);
        }
    }

    /// Record a frame if one is due. Regions are re-read at the address found at the start;
    /// the analysis can check a pointer moved by its valid byte.
    pub fn tick(&mut self, refs: &[f32; REFS.len()]) {
        let Some(rec) = &mut self.recording else {
            return;
        };
        if rec.last.is_some_and(|t| t.elapsed() < INTERVAL) {
            return;
        }
        rec.last = Some(Instant::now());
        let mut memory = Vec::new();
        for region in &rec.regions {
            let start = memory.len() + 1;
            memory.push(0);
            memory.resize(start + region.size, 0);
            if read(region.addr, &mut memory[start..]) {
                memory[start - 1] = 1;
            } else {
                memory[start..].fill(0);
            }
        }
        let sink = rec.session.sink();
        if sink.stopped() {
            self.message = format!("{}: the writer stopped", rec.name);
            self.recording = None;
            return;
        }
        sink.event(&rec.frames_stream, |w| {
            for value in refs {
                w.f32(*value);
            }
            w.bytes(&memory);
        });
        rec.frames += 1;
    }

    /// Apply parsed poke commands: `Clear` drops all, including queued finds; `Set` adds a hold or watch, replacing
    /// any at the same path.
    pub fn apply_commands(&mut self, commands: Vec<PokeCommand>) {
        for c in commands {
            match c {
                PokeCommand::Clear => {
                    self.pokes.clear();
                    self.found.clear();
                    self.finds.clear();
                }
                find @ (PokeCommand::Find { .. } | PokeCommand::FindSet { .. }) => {
                    if self.finds.is_empty() {
                        self.found.clear();
                    }
                    self.finds.push(find);
                }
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
        let path_line = |p: &[usize], off: usize| {
            let mut full = p.to_vec();
            full.push(off);
            full.iter()
                .map(|o| format!("{o:#x}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let scope_text = |scope: &Scope| match scope {
            Scope::Children => "*".to_string(),
            Scope::Grandchildren => "**".to_string(),
            Scope::Path(p) => path_text(p),
        };
        let mut lines = Vec::new();
        let (head, blocks) = match find {
            PokeCommand::Find {
                scope,
                kind,
                value,
                size,
            } => {
                let blocks = scope_blocks(vehicle, scope);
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
                        lines.push(format!(
                            "{};{}   # then {}, {}",
                            path_line(p, off),
                            kind.name(),
                            next[0],
                            next[1]
                        ));
                    }
                }
                (
                    format!("find {} = {value}", scope_text(scope)),
                    blocks.len(),
                )
            }
            PokeCommand::FindSet {
                scope,
                values,
                size,
                window,
                min,
            } => {
                let blocks = scope_blocks(vehicle, scope);
                let mut groups = Vec::new();
                for p in &blocks {
                    let Some(addr) = block(vehicle, p) else {
                        continue;
                    };
                    for group in find_set_in(addr, *size, values, *window, *min) {
                        groups.push((p.clone(), group));
                    }
                }
                // Most distinct values first.
                groups.sort_by_key(|(_, g)| {
                    std::cmp::Reverse(
                        g.iter()
                            .map(|(_, v)| v.to_bits())
                            .collect::<std::collections::HashSet<_>>()
                            .len(),
                    )
                });
                for (p, group) in &groups {
                    let matched: Vec<String> =
                        group.iter().map(|(o, v)| format!("+{o:#x}={v}")).collect();
                    lines.push(format!(
                        "{};f32   # {} values: {}",
                        path_line(p, group[0].0),
                        group.len(),
                        matched.join(" ")
                    ));
                }
                (
                    format!(
                        "findset {} ({} values, min {min})",
                        scope_text(scope),
                        values.len()
                    ),
                    blocks.len(),
                )
            }
            _ => return,
        };
        let shown = lines.len().min(30);
        self.found += &format!(
            "\n  {head} in {blocks} block(s): {} hit(s){}\n{}",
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
    fn records_frames_into_a_drvp() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/memscan-test");
        let _ = std::fs::remove_dir_all(&dir);
        let mut vehicle = vec![0u8; ROOT_SIZE];
        let mut scan = Memscan::default();
        for gear in 1..=3u8 {
            vehicle[0x10] = gear;
            if scan.recording.is_none() {
                scan.start(vehicle.as_ptr() as usize, &dir);
            }
            scan.tick(&[f32::from(gear), 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
            std::thread::sleep(INTERVAL);
        }
        scan.toggle(0);
        assert!(scan.message.starts_with("saved"), "{}", scan.message);

        let path = std::fs::read_dir(&dir)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let file =
            dryverpunk_record::drvp::read::File::parse(&std::fs::read(path).unwrap()).unwrap();
        assert!(file.complete);
        assert!(file.meta.is_some_and(|meta| meta.contains("\"regions\"")));
        assert_eq!(file.events.len(), 3);
    }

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
                scope: Scope::Path(vec![0x2d0]),
                kind: Kind::F32,
                value: "45".into(),
                size: 0x2000
            }]
        );
        assert_eq!(
            parse_pokes("find *;f32;45;1000").unwrap(),
            vec![PokeCommand::Find {
                scope: Scope::Children,
                kind: Kind::F32,
                value: "45".into(),
                size: 0x1000
            }]
        );
        assert!(parse_pokes("find 0x2d0;f32").is_err());
    }

    #[test]
    fn parses_findset() {
        assert_eq!(
            parse_pokes("findset **;0.35,0.2,1.15;1000;100;2").unwrap(),
            vec![PokeCommand::FindSet {
                scope: Scope::Grandchildren,
                values: vec![0.35, 0.2, 1.15],
                size: 0x1000,
                window: 0x100,
                min: 2,
            }]
        );
        assert!(parse_pokes("findset *;0.35").is_err());
        assert!(parse_pokes("findset *;a,b").is_err());
    }

    #[test]
    fn finds_value_sets_in_memory() {
        let mut buf = [0f32; 256];
        // A "struct" with three of the values close together, and stray single matches.
        buf[100] = 0.35;
        buf[103] = 1.15;
        buf[110] = 0.2;
        buf[10] = 0.35;
        buf[200] = 1.15;
        let groups = find_set_in(buf.as_ptr() as usize, 1024, &[0.35, 0.2, 1.15], 0x40, 3);
        assert_eq!(groups.len(), 1);
        assert_eq!(
            groups[0].iter().map(|(o, _)| *o).collect::<Vec<_>>(),
            vec![400, 412, 440]
        );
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
