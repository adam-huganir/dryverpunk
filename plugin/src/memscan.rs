//! Memory scan recorder (docs/tools/memscan.md): find game state that scripts can't see, such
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
//! Poke: hold one value at a region path while recording or not, to test a candidate (see
//! [`set_poke`]). Exploratory: a write to the wrong place can crash the game.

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

fn read(addr: usize, buf: &mut [u8]) -> bool {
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

fn write(addr: usize, bytes: &[u8]) -> bool {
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
fn looks_like_pointer(v: usize) -> bool {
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
                regions.push(Region {
                    path: child,
                    addr: v,
                    size: CHILD_SIZE,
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

/// A held value: write `bytes` at the address `path` resolves to (from the vehicle), every tick.
struct Poke {
    path: Vec<usize>,
    bytes: Vec<u8>,
    writes: u32,
    failures: u32,
}

#[derive(Default)]
pub struct Memscan {
    recording: Option<Recording>,
    poke: Option<Poke>,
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

    /// Hold `bytes` at `path` (offsets from the vehicle, as the analysis prints them), or
    /// clear the poke with an empty path.
    pub fn set_poke(&mut self, path: Vec<usize>, bytes: Vec<u8>) {
        self.poke = (!path.is_empty() && !bytes.is_empty()).then_some(Poke {
            path,
            bytes,
            writes: 0,
            failures: 0,
        });
    }

    /// Apply the poke to the current vehicle (game thread), if one is set.
    pub fn apply_poke(&mut self, vehicle: usize) {
        let Some(poke) = &mut self.poke else { return };
        if vehicle == 0 {
            return;
        }
        match resolve(vehicle, &poke.path) {
            Some(addr) if write(addr, &poke.bytes) => poke.writes += 1,
            _ => poke.failures += 1,
        }
    }

    pub fn status(&self) -> String {
        let rec = match &self.recording {
            Some(r) => format!("recording {} frames", r.frames),
            None => "idle".into(),
        };
        let poke = match &self.poke {
            Some(p) => format!(
                "  poke {} = {:02x?} ({} writes, {} failed)",
                path_text(&p.path),
                p.bytes,
                p.writes,
                p.failures
            ),
            None => String::new(),
        };
        format!("memscan {rec}{poke}  {}", self.message)
    }
}
