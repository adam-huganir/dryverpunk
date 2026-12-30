//! The strip chart: the last seconds of the delivered force and the force groups, the vibrations
//! stacked under them, impacts marked, and a key in fixed rows beside it.

use std::fmt::Write;

use super::groups::{FORCE_GROUPS, PLAYING, VIB_GROUPS};
use super::svg::polyline;
use super::{INK, LABEL, MUTED, Moment, RED};
use crate::recording::Frame;

/// Seconds shown.
const SPAN: f64 = 8.0;
/// Most points per line.
const POINTS: usize = 200;
const W: f32 = 530.0;
/// The force axis: zero, and the height of ±1.
const ZERO: f32 = 98.0;
const UNIT: f32 = 76.0;
/// The vibration row's centre line, and the most it spreads either side.
const VIB_Y: f32 = 214.0;
const VIB_MAX: f32 = 26.0;
const KEY_X: f32 = 546.0;
/// Room an "Impact" label needs.
const LABEL_GAP: f32 = 60.0;

pub fn draw(s: &mut String, m: &Moment, x: f32, y: f32) {
    let _ = write!(s, r#"<g transform="translate({x} {y})">"#);
    for (gy, color, opacity) in [
        (22.0, RED, 0.35),
        (174.0, RED, 0.35),
        (ZERO, "#ffffff", 0.22),
    ] {
        let dash = if gy == ZERO {
            ""
        } else {
            r#" stroke-dasharray="4 6""#
        };
        let _ = write!(
            s,
            r#"<line x1="0" y1="{gy}" x2="{W}" y2="{gy}" stroke="{color}" stroke-opacity="{opacity}"{dash}/>"#
        );
    }

    let frames = m.timeline.history(m.t, SPAN, POINTS);
    let xs = |f: &Frame| ((f.t - (m.t - SPAN)) / SPAN) as f32 * W;
    let ys = |v: f32| ZERO - v.clamp(-1.2, 1.2) * UNIT;

    // Impacts: a line each; a label only where it doesn't run into the previous one.
    let mut last_label = f32::NEG_INFINITY;
    for hit in m
        .timeline
        .hits
        .iter()
        .filter(|h| h.t <= m.t && m.t - h.t < SPAN)
    {
        let hx = ((hit.t - (m.t - SPAN)) / SPAN) as f32 * W;
        let _ = write!(
            s,
            r##"<line x1="{hx:.1}" y1="16" x2="{hx:.1}" y2="236" stroke="#ff9f1c" stroke-opacity="0.7" stroke-width="1.5" stroke-dasharray="3 5"/>"##
        );
        if hx - last_label >= LABEL_GAP {
            last_label = hx;
            let (tx, anchor) = if hx > W - LABEL_GAP {
                (hx - 6.0, "end")
            } else {
                (hx + 6.0, "start")
            };
            let _ = write!(
                s,
                r##"<text x="{tx:.1}" y="12" font-size="13" fill="#ff9f1c" text-anchor="{anchor}" stroke="#0a0c14" stroke-width="4" paint-order="stroke">Impact</text>"##
            );
        }
    }

    if frames.len() >= 2 {
        let delivered = polyline(frames.iter().map(|f| (xs(f), ys(f.delivered))));
        let (first, last) = (xs(frames[0]), xs(frames[frames.len() - 1]));
        let _ = write!(
            s,
            r##"<path d="{delivered} L {last:.1} {ZERO} L {first:.1} {ZERO} Z" fill="#ffffff" fill-opacity="0.1"/>"##
        );
        for g in &FORCE_GROUPS {
            let d = active_runs(&frames, xs, |f| (g.sum)(&f.forces), ys);
            if !d.is_empty() {
                let _ = write!(
                    s,
                    r#"<path d="{d}" fill="none" stroke="{}" stroke-opacity="0.9" stroke-width="2"/>"#,
                    g.color
                );
            }
        }
        let _ = write!(
            s,
            r#"<path d="{delivered}" fill="none" stroke="{INK}" stroke-width="3.5" stroke-linejoin="round"/>"#
        );
        clip_marks(s, &frames, &xs, &ys);
        vibration_row(s, &frames, &xs);
    }

    let _ = write!(
        s,
        r#"<g font-size="13" fill="{MUTED}"><text x="0" y="262">{}8 s</text><text x="{W}" y="262" text-anchor="end">now</text></g>"#,
        '\u{2212}'
    );
    key(s, m);
    s.push_str("</g>");
}

/// A line through the frames where `value` isn't zero, broken where it is, so an idle group
/// doesn't draw over the zero line.
fn active_runs(
    frames: &[&Frame],
    xs: impl Fn(&Frame) -> f32,
    value: impl Fn(&Frame) -> f32,
    ys: impl Fn(f32) -> f32,
) -> String {
    let mut d = String::new();
    let mut inside = false;
    for (i, f) in frames.iter().enumerate() {
        let near_active = |j: usize| frames.get(j).is_some_and(|g| value(g).abs() > 0.005);
        // A run includes the zero frames either side, so it starts and ends on the axis.
        if near_active(i) || (i > 0 && near_active(i - 1)) || near_active(i + 1) {
            let _ = write!(
                d,
                "{}{:.1} {:.1}",
                if inside { " L " } else { " M " },
                xs(f),
                ys(value(f))
            );
            inside = true;
        } else {
            inside = false;
        }
    }
    d.trim().to_owned()
}

/// Red over the delivered line wherever it clipped.
fn clip_marks(
    s: &mut String,
    frames: &[&Frame],
    xs: &impl Fn(&Frame) -> f32,
    ys: &impl Fn(f32) -> f32,
) {
    let mut d = String::new();
    let mut inside = false;
    for f in frames {
        if f.clipped {
            let _ = write!(
                d,
                "{}{:.1} {:.1}",
                if inside { " L " } else { " M " },
                xs(f),
                ys(f.delivered)
            );
            inside = true;
        } else {
            inside = false;
        }
    }
    if !d.is_empty() {
        let _ = write!(
            s,
            r#"<path d="{}" fill="none" stroke="{RED}" stroke-width="6" stroke-linecap="round"/>"#,
            d.trim()
        );
    }
}

/// The vibrations stacked outward from a centre line, one layer per group as played, over a faint
/// band of the total asked for.
fn vibration_row(s: &mut String, frames: &[&Frame], xs: &impl Fn(&Frame) -> f32) {
    let _ = write!(
        s,
        r##"<line x1="0" y1="{VIB_Y}" x2="{W}" y2="{VIB_Y}" stroke="#ffffff" stroke-opacity="0.08"/>"##
    );
    let scale = |v: f32| v.clamp(0.0, 1.0).sqrt() * 9.0;
    let band = |lo: &[f32], hi: &[f32]| -> String {
        let mut d = String::new();
        for sign in [-1.0f32, 1.0] {
            let up = polyline(
                frames
                    .iter()
                    .zip(hi)
                    .map(|(f, h)| (xs(f), VIB_Y + sign * h)),
            );
            let back: Vec<String> = frames
                .iter()
                .zip(lo)
                .rev()
                .map(|(f, l)| format!("L {:.1} {:.1}", xs(f), VIB_Y + sign * l))
                .collect();
            let _ = write!(d, "{up} {} Z ", back.join(" "));
        }
        d
    };
    let zeros = vec![0.0; frames.len()];
    let requested: Vec<f32> = frames
        .iter()
        .map(|f| {
            let total: f32 = VIB_GROUPS
                .iter()
                .map(|g| g.level(f))
                .map(|l| scale(l.requested.max(l.played)))
                .sum();
            total.min(VIB_MAX)
        })
        .collect();
    let _ = write!(
        s,
        r##"<path d="{}" fill="#ffffff" fill-opacity="0.08"/>"##,
        band(&zeros, &requested)
    );
    let mut cum = zeros.clone();
    for g in &VIB_GROUPS {
        let lo = cum.clone();
        for (c, f) in cum.iter_mut().zip(frames) {
            *c = (*c + scale(g.level(f).played)).min(VIB_MAX);
        }
        if cum.iter().zip(&lo).any(|(a, b)| a > b) {
            let _ = write!(
                s,
                r#"<path d="{}" fill="{}" fill-opacity="0.85"/>"#,
                band(&lo, &cum),
                g.color
            );
        }
    }
}

/// The key, in fixed rows: the force groups, then the vibration groups; a row dims while its part
/// is idle. The vibration heading shows how much asked-for strength isn't playing.
fn key(s: &mut String, m: &Moment) {
    let f = m.frame;
    let row = |i: usize| 6.0 + i as f32 * 21.0;
    let text = |s: &mut String, i: usize, color: &str, name: &str, on: bool| {
        let y = row(i);
        let _ = write!(
            s,
            r#"<g opacity="{}"><rect x="{KEY_X}" y="{}" width="12" height="4" rx="2" fill="{color}"/><text x="{}" y="{}" font-size="13" fill="{LABEL}">{name}</text></g>"#,
            if on { 1.0 } else { 0.35 },
            y + 8.0,
            KEY_X + 20.0,
            y + 14.0
        );
    };
    let _ = write!(
        s,
        r#"<text x="{KEY_X}" y="{}" font-size="12" fill="{MUTED}">Force</text>"#,
        row(0) + 13.0
    );
    text(s, 1, INK, "Delivered", true);
    for (i, g) in FORCE_GROUPS.iter().enumerate() {
        text(s, i + 2, g.color, g.name, (g.sum)(&f.forces).abs() > 0.02);
    }
    let levels: Vec<_> = VIB_GROUPS.iter().map(|g| g.level(f)).collect();
    let req: f32 = levels.iter().map(|l| l.requested.max(l.played)).sum();
    let played: f32 = levels.iter().map(|l| l.played).sum();
    let lost = if req > 0.02 && played < req * 0.98 {
        format!(
            r##"<tspan dx="6" fill="#ff8a96">{}{}%</tspan>"##,
            '\u{2212}',
            ((1.0 - played / req) * 100.0).round()
        )
    } else {
        String::new()
    };
    let _ = write!(
        s,
        r#"<text x="{KEY_X}" y="{}" font-size="12" fill="{MUTED}">Vibration{lost}</text>"#,
        row(6) + 19.0
    );
    for (i, (g, l)) in VIB_GROUPS.iter().zip(&levels).enumerate() {
        let i = i + 7;
        let y = row(i) + 6.0;
        let on = l.played >= PLAYING;
        let _ = write!(
            s,
            r#"<g opacity="{}"><rect x="{KEY_X}" y="{}" width="12" height="8" rx="2" fill="{}"/><text x="{}" y="{}" font-size="13" fill="{LABEL}">{}</text></g>"#,
            if on { 1.0 } else { 0.35 },
            y + 6.0,
            g.color,
            KEY_X + 20.0,
            y + 14.0,
            g.name
        );
    }
}
