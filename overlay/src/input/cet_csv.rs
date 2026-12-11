//! The CET mod's telemetry CSV (`telemetry-<date>-<time>.csv`, `cet/dryverpunk/csv_recorder.lua`).
//! Columns are found by name, so a CSV from an older or newer build loads with whatever it has; a
//! missing column reads as zero.
//!
//! The CSV records only the vibration cue that played, so here each cue's `played` is the playing
//! cue's strength or zero, and its frequency is the last one it played at (a default before that).

use std::collections::HashMap;
use std::path::Path;

use crate::recording::{Cue, Frame, Meta, Recording};

/// `ffb cue` numbers (`ffb::Cue`), 0 for none.
fn cue_from_number(n: f32) -> Option<Cue> {
    match n.round() as i32 {
        1 => Some(Cue::FrontSlip),
        2 => Some(Cue::RearSlide),
        3 => Some(Cue::Wheelspin),
        4 => Some(Cue::Thump),
        5 => Some(Cue::Stall),
        6 => Some(Cue::Limiter),
        7 => Some(Cue::Road),
        8 => Some(Cue::Shift),
        9 => Some(Cue::Engine),
        _ => None,
    }
}

/// A cue's frequency before the recording has played it (the model's fixed frequencies, or a
/// middle value for the ones that vary).
fn default_hz(cue: Cue) -> f32 {
    match cue {
        Cue::FrontSlip => 40.0,
        Cue::RearSlide => 15.0,
        Cue::Wheelspin => 25.0,
        Cue::Thump => 10.0,
        Cue::Road => 30.0,
        Cue::Stall => 10.0,
        Cue::Engine => 40.0,
        Cue::Limiter => 18.0,
        Cue::Shift => 12.0,
    }
}

pub fn load(path: &Path) -> Result<Recording, String> {
    let err = |e: csv::Error| format!("{}: {e}", path.display());
    let mut reader = csv::Reader::from_path(path).map_err(err)?;
    let columns: HashMap<String, usize> = reader
        .headers()
        .map_err(err)?
        .iter()
        .enumerate()
        .map(|(i, h)| (h.to_owned(), i))
        .collect();
    if !columns.contains_key("time") {
        return Err(format!(
            "{}: no `time` column; not a telemetry CSV",
            path.display()
        ));
    }

    let mut meta = Meta::default();
    let mut frames = Vec::new();
    let mut last_hz: Vec<f32> = Cue::ALL.iter().map(|&c| default_hz(c)).collect();
    let mut t0 = None;
    for row in reader.records() {
        let row = row.map_err(err)?;
        let num = |name: &str| -> f32 {
            columns
                .get(name)
                .and_then(|&i| row.get(i))
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(0.0)
        };
        let time = f64::from(num("time"));
        let t0 = *t0.get_or_insert(time);
        if meta.steer_range_deg == Meta::default().steer_range_deg && num("steer range deg") > 0.0 {
            meta.steer_range_deg = num("steer range deg");
        }

        let mut f = Frame {
            t: time - t0,
            gate_open: num("ffb gate") == 0.0,
            speed_kmh: num("|v|") * 3.6,
            rpm: num("bb RPMValue"),
            gear: num("plugin gear").round() as i32,
            rim_deg: num("rim deg"),
            delivered: num("ffb out"),
            clipped: num("ffb clipped") > 0.5,
            ..Frame::default()
        };
        let fo = &mut f.forces;
        fo.aligning = num("ffb aligning");
        fo.counter_steer = num("ffb counter");
        fo.pull = num("ffb pull");
        fo.heave = num("ffb heave");
        fo.torque_steer = num("ffb torque steer");
        fo.centering = num("ffb centering");
        fo.speed_damper = num("ffb speed damper");
        fo.soft_lock = num("ffb soft lock");
        fo.impact = num("ffb impact");
        // `ffb requested` is the tire forces; the device-stage parts are added after it.
        f.requested =
            num("ffb requested") + fo.centering + fo.speed_damper + fo.soft_lock + fo.impact;
        f.conditions.spring = num("ffb spring");
        f.conditions.damper = num("ffb damper");
        f.conditions.friction = num("ffb friction");

        let v = &mut f.vibrations;
        v.road.requested = num("ffb road");
        v.thump.requested = num("ffb thump");
        v.engine.requested = num("ffb engine");
        v.shift.requested = num("ffb shift");
        v.limiter.requested = num("ffb limiter");
        if let Some(playing) = cue_from_number(num("ffb cue")) {
            let p = v.get_mut(playing);
            p.played = num("ffb vibration");
            p.requested = p.requested.max(p.played);
            let hz = num("ffb vibration hz");
            if hz > 0.0 {
                last_hz[Cue::ALL.iter().position(|&c| c == playing).unwrap_or(0)] = hz;
            }
        }
        for (cue, &hz) in Cue::ALL.iter().zip(&last_hz) {
            v.get_mut(*cue).hz = hz;
        }
        frames.push(f);
    }
    Ok(Recording { meta, frames })
}
