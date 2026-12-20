//! The plugin's `.drvp` recording (v3, `docs/design/drvp-format.md`): the overlay's values come
//! from the `frame` stream, the mark key's presses from the `marker` events.
//!
//! Chunks and blocks are decoded by the core crate's reader (`dryverpunk::drvp`); this module
//! turns the file's schemas into values. Channels are found by name, so a file without one
//! reads it as zero (NaN, "not read", too). Times are seconds since the file opened.
//!
//! Vibrations: a cue's requested strength is `ffb_<cue>`, its played strength `ffb_played_<cue>`
//! and its frequency `ffb_hz_<cue>`, where `<cue>` is the cue's name in the plugin's `ffb::Cue`.
//! A cue whose frequency reads zero keeps the last one it had.

use std::collections::HashMap;
use std::path::Path;

use dryverpunk_core::drvp::Ty;
use dryverpunk_core::drvp::block::{self, read_varint};
use dryverpunk_core::drvp::read::File;
use serde::Deserialize;

use crate::recording::{Cue, Frame, Meta, Recording};

/// The marker label of the mark key, pressed to line a recording up with footage.
const MARK_KEY: &str = "mark_key";

/// Each cue and its name in the plugin's `ffb::Cue`.
const CUE_LABELS: [(Cue, &str); 13] = [
    (Cue::FrontSlip, "front_buzz"),
    (Cue::RearSlide, "rear_rumble"),
    (Cue::Wheelspin, "wheelspin"),
    (Cue::Thump, "thump"),
    (Cue::Stall, "stall"),
    (Cue::Limiter, "limiter"),
    (Cue::Road, "road"),
    (Cue::Shift, "shift"),
    (Cue::Engine, "engine"),
    (Cue::Crank, "crank"),
    (Cue::Brake, "brake"),
    (Cue::Lockup, "lockup"),
    (Cue::Grind, "grind"),
];

#[derive(Deserialize)]
struct SchemaJson {
    id: u32,
    name: String,
    channels: Vec<ChannelJson>,
}

#[derive(Deserialize)]
struct ChannelJson {
    name: String,
    #[serde(rename = "type")]
    ty: String,
    #[serde(default)]
    scale: f32,
    #[serde(default)]
    offset: f32,
    #[serde(default)]
    labels: Vec<String>,
}

impl ChannelJson {
    fn ty(&self) -> Result<Ty, String> {
        let (scale, offset) = (self.scale, self.offset);
        Ok(match self.ty.as_str() {
            "bool" => Ty::Bool,
            "u8" => Ty::U8,
            "i8" => Ty::I8,
            "u16" => Ty::U16,
            "i16" => Ty::I16,
            "u32" => Ty::U32,
            "i32" => Ty::I32,
            "u64" => Ty::U64,
            "f32" => Ty::F32,
            "q8" => Ty::Q8 { scale, offset },
            "q16" => Ty::Q16 { scale, offset },
            "qs16" => Ty::Qs16 { scale },
            "enum" => Ty::Enum(self.labels.clone()),
            "bits16" => Ty::Bits16(self.labels.clone()),
            "bits32" => Ty::Bits32(self.labels.clone()),
            "str" => Ty::Str,
            "bytes" => Ty::Bytes,
            other => return Err(format!("channel `{}`: unknown type `{other}`", self.name)),
        })
    }
}

/// A stream's channels: name, type, and where each sits in a decoded row (after the time).
struct Stream {
    id: u32,
    channels: Vec<(String, Ty, usize)>,
}

impl Stream {
    fn parse(json: &str) -> Result<(String, Stream), String> {
        let s: SchemaJson = serde_json::from_str(json).map_err(|e| format!("schema: {e}"))?;
        let mut at = 8;
        let mut channels = Vec::with_capacity(s.channels.len());
        for c in &s.channels {
            let ty = c.ty()?;
            let width = ty.width();
            channels.push((c.name.clone(), ty, at));
            at += width;
        }
        Ok((s.name, Stream { id: s.id, channels }))
    }

    fn tys(&self) -> Vec<Ty> {
        self.channels.iter().map(|(_, ty, _)| ty.clone()).collect()
    }

    fn channel(&self, name: &str) -> Option<(&Ty, usize)> {
        self.channels
            .iter()
            .find(|(n, _, _)| n == name)
            .map(|(_, ty, at)| (ty, *at))
    }
}

/// Reads one channel's number from a `frame` row.
type Number = Box<dyn Fn(&[u8]) -> f32>;
/// Reads one enum channel's label from a `frame` row.
type Label = Box<dyn Fn(&[u8]) -> Option<String>>;

fn le<const N: usize>(row: &[u8], at: usize) -> [u8; N] {
    row.get(at..at + N)
        .and_then(|b| b.try_into().ok())
        .unwrap_or([0; N])
}

/// A channel's value in a row: a number, NaN for a quantized type's "not read", and an enum's
/// or bitmask's raw value.
fn value(ty: &Ty, row: &[u8], at: usize) -> f32 {
    match ty {
        Ty::Bool | Ty::U8 | Ty::Enum(_) => f32::from(le::<1>(row, at)[0]),
        Ty::I8 => f32::from(le::<1>(row, at)[0] as i8),
        Ty::U16 | Ty::Bits16(_) | Ty::Str => f32::from(u16::from_le_bytes(le(row, at))),
        Ty::I16 => f32::from(i16::from_le_bytes(le(row, at))),
        Ty::U32 | Ty::Bits32(_) => u32::from_le_bytes(le(row, at)) as f32,
        Ty::I32 => i32::from_le_bytes(le(row, at)) as f32,
        Ty::U64 => u64::from_le_bytes(le(row, at)) as f32,
        Ty::F32 => f32::from_le_bytes(le(row, at)),
        Ty::Q8 { scale, offset } => match le::<1>(row, at)[0] {
            u8::MAX => f32::NAN,
            raw => f32::from(raw) / scale + offset,
        },
        Ty::Q16 { scale, offset } => match u16::from_le_bytes(le(row, at)) {
            u16::MAX => f32::NAN,
            raw => f32::from(raw) / scale + offset,
        },
        Ty::Qs16 { scale } => match i16::from_le_bytes(le(row, at)) {
            i16::MIN => f32::NAN,
            raw => f32::from(raw) / scale,
        },
        Ty::Bytes => f32::NAN,
    }
}

/// The text of an event's `str` channel `name`: event fields are packed in schema order, text
/// and bytes inline after a LEB128 length.
fn event_str(stream: &Stream, fields: &[u8], name: &str) -> Option<String> {
    let mut pos = 0;
    for (n, ty, _) in &stream.channels {
        let len = match ty {
            Ty::Str | Ty::Bytes => {
                let (len, used) = read_varint(fields.get(pos..)?)?;
                pos += used;
                usize::try_from(len).ok()?
            }
            ty => ty.width(),
        };
        let bytes = fields.get(pos..pos + len)?;
        if n == name {
            return matches!(ty, Ty::Str).then(|| String::from_utf8_lossy(bytes).into_owned());
        }
        pos += len;
    }
    None
}

pub fn load(path: &Path) -> Result<Recording, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    read(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn read(bytes: &[u8]) -> Result<Recording, String> {
    let file = File::parse(bytes).ok_or("not a .drvp v3 recording")?;
    let mut streams = HashMap::new();
    for json in &file.schemas {
        let (name, stream) = Stream::parse(json)?;
        streams.insert(name, stream);
    }
    let frame = streams
        .get("frame")
        .ok_or("no `frame` stream (a recording from before .drvp v3?)")?;
    let rows = file.rows(frame.id, &block::columns(&frame.tys()));

    // Readers for this file's channels; a missing channel reads as zero.
    let num = |name: &str| -> Number {
        match frame.channel(name) {
            Some((ty, at)) => {
                let ty = ty.clone();
                Box::new(move |row| {
                    Some(value(&ty, row, at))
                        .filter(|v| v.is_finite())
                        .unwrap_or(0.0)
                })
            }
            None => Box::new(|_| 0.0),
        }
    };
    let label = |name: &str| -> Label {
        match frame.channel(name) {
            Some((Ty::Enum(labels), at)) => {
                let labels = labels.clone();
                Box::new(move |row| labels.get(usize::from(le::<1>(row, at)[0])).cloned())
            }
            _ => Box::new(|_| None),
        }
    };
    let gate = label("ffb_gate");
    // A gear label ("N", "R", "3"); older files have the number (−1 N, 0 R).
    let gear_named = label("gear");
    let [
        speed,
        rpm,
        gear,
        rim,
        delivered,
        clipped,
        unclipped,
        steer_range,
    ] = [
        "speed",
        "rpm",
        "gear",
        "steer_deg",
        "ffb_force",
        "ffb_clipped",
        "ffb_unclipped",
        "steer_range_deg",
    ]
    .map(num);
    let [
        aligning,
        counter,
        pull,
        wobble,
        heave,
        torque_steer,
        centering,
        speed_damper,
        soft_lock,
        impact,
    ] = [
        "ffb_aligning",
        "ffb_counter_steer",
        "ffb_pull",
        "ffb_wobble",
        "ffb_heave",
        "ffb_torque_steer",
        "ffb_centering",
        "ffb_speed_damper",
        "ffb_soft_lock",
        "ffb_impact",
    ]
    .map(num);
    let [spring, damper, friction] = ["ffb_spring", "ffb_damper", "ffb_friction"].map(num);
    let cues: Vec<_> = CUE_LABELS
        .iter()
        .map(|&(c, l)| {
            (
                c,
                num(&format!("ffb_{l}")),
                num(&format!("ffb_played_{l}")),
                num(&format!("ffb_hz_{l}")),
            )
        })
        .collect();

    let mut meta = Meta::default();
    let mut last_hz: HashMap<Cue, f32> = Cue::ALL.iter().map(|&c| (c, c.default_hz())).collect();
    let mut frames = Vec::with_capacity(rows.len());
    for row in &rows {
        let t = u64::from_le_bytes(le(row, 0)) as f64 / 1e6;
        if meta.steer_range_deg == Meta::default().steer_range_deg && steer_range(row) > 0.0 {
            meta.steer_range_deg = steer_range(row);
        }
        let mut f = Frame {
            t,
            gate_open: gate(row).as_deref() == Some("open"),
            speed_kmh: speed(row).abs() * 3.6,
            rpm: rpm(row),
            gear: match gear_named(row).as_deref() {
                Some("N") => -1,
                Some("R") => 0,
                Some(n) => n.parse().unwrap_or(-2),
                None => gear(row).round() as i32,
            },
            rim_deg: rim(row),
            delivered: delivered(row),
            clipped: clipped(row) > 0.5,
            ..Frame::default()
        };
        let fo = &mut f.forces;
        fo.aligning = aligning(row);
        fo.counter_steer = counter(row);
        fo.pull = pull(row);
        fo.wobble = wobble(row);
        fo.heave = heave(row);
        fo.torque_steer = torque_steer(row);
        fo.centering = centering(row);
        fo.speed_damper = speed_damper(row);
        fo.soft_lock = soft_lock(row);
        fo.impact = impact(row);
        f.requested = unclipped(row);
        f.conditions.spring = spring(row);
        f.conditions.damper = damper(row);
        f.conditions.friction = friction(row);

        for (c, req, played, hz) in &cues {
            if hz(row) > 0.0 {
                last_hz.insert(*c, hz(row));
            }
            let v = f.vibrations.get_mut(*c);
            v.requested = req(row);
            v.played = played(row);
            v.hz = last_hz[c];
        }
        frames.push(f);
    }

    if let Some(marker) = streams.get("marker") {
        meta.marks = file
            .events
            .iter()
            .filter(|(id, _, fields)| {
                *id == marker.id && event_str(marker, fields, "label").as_deref() == Some(MARK_KEY)
            })
            .map(|(_, t, _)| *t as f64 / 1e6)
            .collect();
    }
    Ok(Recording { meta, frames })
}

#[cfg(test)]
mod tests {
    use dryverpunk_core::drvp::{Schema, Session};
    use dryverpunk_core::telemetry_export::Frame as DrvpFrame;
    use dryverpunk_core::telemetry_export::frame::gear_code;

    use super::*;

    /// Writes a recording through the plugin's own writer and `frame` stream, then reads it.
    #[test]
    fn reads_the_plugins_frame_stream_and_marks() {
        let path = std::env::temp_dir().join(format!("overlay-{}.drvp", std::process::id()));
        let session = Session::create(&path).unwrap();
        let sink = session.sink().clone();
        let frames = sink.register_stream::<DrvpFrame>();
        let mut marker = Schema::events("marker", "");
        marker.add("label", Ty::Str, "", "");
        let marker = sink.register(&marker);

        for i in 0..3 {
            sink.write(
                &frames,
                &DrvpFrame {
                    speed: -10.0,
                    gear: gear_code(Some(if i == 2 { -1 } else { 3 })),
                    steer_deg: 90.0,
                    steer_range_deg: 900.0,
                    ffb_force: 0.5,
                    ffb_clipped: i == 1,
                    ffb_unclipped: 1.25,
                    ffb_impact: 0.5,
                    ffb_road: 0.4,
                    ffb_thump: 0.2,
                    // `CueLevels` order: front_buzz, rear_rumble, wheelspin, thump, road, ...
                    ffb_played: [
                        0.0, 0.0, 0.0, 0.0, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
                    ],
                    ffb_hz: [
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                        if i == 2 { 0.0 } else { 33.0 },
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                    ],
                    ffb_spring: f32::NAN,
                    ..DrvpFrame::default()
                },
            );
            if i == 1 {
                sink.event(&marker, |w| w.str("ffb_kill_key"));
                sink.event(&marker, |w| w.str(MARK_KEY));
            }
        }
        let (_, err) = session.close();
        assert!(err.is_none());
        let rec = read(&std::fs::read(&path).unwrap()).unwrap();
        let _ = std::fs::remove_file(&path);

        assert_eq!(rec.frames.len(), 3);
        assert_eq!(rec.meta.steer_range_deg, 900.0);
        assert!(rec.frames.windows(2).all(|w| w[0].t <= w[1].t));
        let f = &rec.frames[1];
        assert!((f.speed_kmh - 36.0).abs() < 1e-3);
        assert_eq!((f.gear, rec.frames[2].gear), (3, -1));
        assert_eq!(f.rim_deg, 90.0);
        assert!((f.delivered - 0.5).abs() < 1e-3 && f.clipped && !rec.frames[0].clipped);
        assert!((f.requested - 1.25).abs() < 1e-3);
        assert_eq!(f.conditions.spring, 0.0, "NaN reads as zero");
        // Each cue by its name: road plays at its frequency, thump is asked for but squeezed out.
        let road = f.vibrations.get(Cue::Road);
        assert!((road.requested - 0.4).abs() < 1e-3 && (road.played - 0.3).abs() < 1e-3);
        assert!((road.hz - 33.0).abs() < 0.1);
        let thump = f.vibrations.get(Cue::Thump);
        assert!((thump.requested - 0.2).abs() < 1e-3 && thump.played == 0.0);
        assert_eq!(thump.hz, Cue::Thump.default_hz());
        // A frequency that reads zero keeps the last one.
        assert!((rec.frames[2].vibrations.get(Cue::Road).hz - 33.0).abs() < 0.1);
        // Only the mark key's marker counts, at its own time.
        assert_eq!(rec.meta.marks.len(), 1);
        assert!(rec.meta.marks[0] >= rec.frames[0].t);
    }

    #[test]
    fn rejects_other_files() {
        assert!(read(b"DRVL\x02\x00").is_err());
        assert!(
            read(b"DRVP\x03\x00")
                .unwrap_err()
                .contains("no `frame` stream")
        );
    }
}
