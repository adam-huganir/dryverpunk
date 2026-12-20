//! The wheel dial: the rim turning with the steering, the force by group on a ring outside it, the
//! delivered force as a pointer, and the vibrations as a ring around the centre readout. Drawn in a
//! 400-unit box and scaled to its place on the panel.

use std::fmt::Write;

use super::groups::{FORCE_GROUPS, PLAYING, VIB_GROUPS, VibLevel};
use super::svg::{arc, point, polyline};
use super::{INK, LABEL, MUTED, Moment, RED};

const C: f32 = 200.0;
/// Full force (±1) sweeps this far from 12 o'clock.
const FULL_DEG: f32 = 90.0;
const IMPACT: &str = "#ff9f1c";
const SHIFT: &str = "#ffe14d";

pub fn draw(s: &mut String, m: &Moment, x: f32, y: f32, size: f32) {
    let f = m.frame;
    let _ = write!(
        s,
        r#"<g transform="translate({x} {y}) scale({})" fill="none">"#,
        size / 400.0
    );

    if f.clipped {
        let _ = write!(
            s,
            r#"<circle cx="{C}" cy="{C}" r="188" stroke="{RED}" stroke-width="8" stroke-opacity="0.9"/>"#
        );
    }
    let _ = write!(
        s,
        r##"<path d="{}" stroke="#ffffff" stroke-opacity="0.1" stroke-width="4" stroke-linecap="round"/>"##,
        arc(C, C, 166.0, -FULL_DEG, FULL_DEG)
    );
    for deg in [-90.0, -45.0, 0.0, 45.0, 90.0] {
        let (x1, y1) = point(C, C, 160.0, deg);
        let (x2, y2) = point(C, C, 172.0, deg);
        let _ = write!(
            s,
            r##"<line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="#ffffff" stroke-opacity="0.35" stroke-width="2" stroke-linecap="round"/>"##
        );
    }

    // Force by group, stacked outward from 12 o'clock on each side.
    let _ = write!(
        s,
        r##"<path d="{}" stroke="#ffffff" stroke-opacity="0.05" stroke-width="16"/>"##,
        arc(C, C, 150.0, -FULL_DEG, FULL_DEG)
    );
    let (mut pos, mut neg) = (0.0f32, 0.0f32);
    for g in &FORCE_GROUPS {
        let sweep = (g.sum)(&f.forces) * FULL_DEG;
        let d = if sweep >= 0.0 {
            let d = arc(C, C, 150.0, pos, pos + sweep);
            pos += sweep;
            d
        } else {
            let d = arc(C, C, 150.0, neg, neg + sweep);
            neg += sweep;
            d
        };
        if !d.is_empty() {
            let _ = write!(
                s,
                r#"<path d="{d}" stroke="{}" stroke-width="16"/>"#,
                g.color
            );
        }
    }

    // The delivered force.
    let out_deg = f.delivered.clamp(-1.0, 1.0) * FULL_DEG;
    let out_color = if f.clipped { RED } else { INK };
    let d = arc(C, C, 166.0, 0.0, out_deg);
    if !d.is_empty() {
        let _ = write!(
            s,
            r#"<path d="{d}" stroke="{out_color}" stroke-width="6" stroke-linecap="round"/>"#
        );
    }
    let tip = point(C, C, 172.0, out_deg);
    let b1 = point(C, C, 186.0, out_deg - 5.0);
    let b2 = point(C, C, 186.0, out_deg + 5.0);
    let _ = write!(
        s,
        r#"<polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="{out_color}"/>"#,
        tip.0, tip.1, b1.0, b1.1, b2.0, b2.1
    );

    // An impact flashes on the side it pushes toward, fading over 0.9 s.
    if let Some(hit) = m
        .timeline
        .hits
        .iter()
        .rev()
        .find(|h| h.t <= m.t && m.t - h.t < 0.9)
    {
        let side = hit.force.signum() * 55.0;
        let _ = write!(
            s,
            r#"<path d="{}" stroke="{IMPACT}" stroke-width="12" stroke-linecap="round" stroke-opacity="{:.2}"/>"#,
            arc(C, C, 194.0, side - 22.0, side + 22.0),
            (-(m.t - hit.t) / 0.3).exp()
        );
    }

    // The soft-lock wall, where the rim's top marker reaches it.
    let half = m.timeline.recording.meta.steer_range_deg / 2.0;
    let lock_on = f.forces.soft_lock.abs() > 0.05;
    for deg in [half, -half] {
        let (x1, y1) = point(C, C, 128.0, deg);
        let (x2, y2) = point(C, C, 138.0, deg);
        let _ = write!(
            s,
            r#"<line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="{RED}" stroke-width="7" stroke-linecap="round" stroke-opacity="{}"/>"#,
            if lock_on { 1.0 } else { 0.4 }
        );
    }

    // The rim, thicker as the wheel's own spring, damper and friction get stronger.
    let c = &f.conditions;
    let stiff = ((c.spring + c.damper + c.friction) / 1.2).clamp(0.0, 1.0);
    let _ = write!(
        s,
        r##"<g transform="rotate({:.1} {C} {C})"><circle cx="{C}" cy="{C}" r="112" stroke="#2b3246" stroke-width="{:.1}"/><circle cx="{C}" cy="{C}" r="112" stroke="#ffffff" stroke-opacity="0.18" stroke-width="1.5"/><path d="M 146 206 L 92 212 M 254 206 L 308 212 M 200 256 L 200 306" stroke="#1d2332" stroke-width="18" stroke-linecap="round"/><rect x="194" y="78" width="12" height="26" rx="3" fill="#ffe14d"/></g>"##,
        f.rim_deg,
        8.0 + 18.0 * stiff
    );
    let _ = write!(s, r##"<circle cx="{C}" cy="{C}" r="66" fill="#0c0f19"/>"##);

    vibration_ring(s, m);

    let rim = f.rim_deg.round();
    let rim_text = if rim < 0.0 {
        format!("\u{2212}{}°", -rim)
    } else {
        format!("{rim}°")
    };
    let gear_color = if m.timeline.since_shift(m.t).is_some_and(|a| a < 0.5) {
        SHIFT
    } else {
        MUTED
    };
    let _ = write!(
        s,
        r#"<text x="{C}" y="206" font-size="38" fill="{INK}" text-anchor="middle">{rim_text}</text><text x="{C}" y="236" font-size="20" fill="{gear_color}" text-anchor="middle">{}</text>"#,
        gear_name(f.gear)
    );
    s.push_str("</g>");
}

fn gear_name(gear: i32) -> String {
    match gear {
        g if g < 0 => "N".into(),
        0 => "R".into(),
        1 => "1st".into(),
        2 => "2nd".into(),
        3 => "3rd".into(),
        g => format!("{g}th"),
    }
}

/// Square root for display, so weak vibrations still show.
fn disp(v: f32) -> f32 {
    v.clamp(0.0, 1.0).sqrt()
}

/// The vibrations as one ring: an arc per playing group, its length the group's share, the
/// ring's thickness the total played strength and its wobble the groups' sines added up. A faint
/// wider ring under it shows strength asked for but not played (masked, or squeezed out of the
/// headroom).
fn vibration_ring(s: &mut String, m: &Moment) {
    let levels: Vec<(&str, VibLevel)> = VIB_GROUPS
        .iter()
        .map(|g| (g.color, g.level(m.frame)))
        .collect();
    let req: f32 = levels.iter().map(|(_, l)| l.requested.max(l.played)).sum();
    let played: f32 = levels.iter().map(|(_, l)| l.played).sum();
    if req < PLAYING {
        return;
    }
    // Arcs share the ring by played strength, or by requested strength when nothing plays.
    let share = |l: &VibLevel| {
        if played >= PLAYING {
            disp(l.played)
        } else {
            disp(l.requested)
        }
    };
    let total: f32 = levels.iter().map(|(_, l)| share(l)).sum();
    let t = m.t as f32;
    let radius = |th: f32| -> f32 {
        let mut r = 80.0;
        for (_, l) in &levels {
            let lobes = (l.hz / 5.0).round().clamp(3.0, 14.0);
            r += disp(l.played)
                * 5.0
                * (lobes * th + (t * l.hz.min(60.0) * 0.9) % std::f32::consts::TAU).sin();
        }
        r.clamp(70.0, 94.0)
    };
    let mut segments = Vec::new();
    let mut from = 0.0f32;
    for (color, l) in &levels {
        let sh = share(l);
        if sh <= 0.0 {
            continue;
        }
        let span = sh / total * 360.0;
        let steps = ((span / 3.75).round() as usize).max(2);
        let d = polyline((0..=steps).map(|i| {
            let deg = from + span * i as f32 / steps as f32;
            let r = radius(deg.to_radians());
            point(C, C, r, deg)
        }));
        segments.push((*color, d));
        from += span;
    }
    let width = |v: f32| 3.0 + v.min(1.0) * 9.0;
    if req > played * 1.02 + 0.01 {
        for (color, d) in &segments {
            let _ = write!(
                s,
                r#"<path d="{d}" stroke="{color}" stroke-opacity="0.22" stroke-width="{:.1}"/>"#,
                width(req)
            );
        }
    }
    if played >= PLAYING {
        for (color, d) in &segments {
            let _ = write!(
                s,
                r#"<path d="{d}" stroke="{color}" stroke-width="{:.1}"/>"#,
                width(played)
            );
        }
    }
}

/// The vibration groups in fixed cells under the dial: name, and frequency while playing.
pub fn draw_cells(s: &mut String, m: &Moment, x: f32, y: f32, width: f32) {
    let cell = width / VIB_GROUPS.len() as f32;
    for (i, g) in VIB_GROUPS.iter().enumerate() {
        let l = g.level(m.frame);
        let on = l.played >= PLAYING;
        let cx = x + cell * (i as f32 + 0.5);
        let hz = if on {
            format!("{} Hz", l.hz.round())
        } else {
            "\u{2014}".into()
        };
        let _ = write!(
            s,
            r#"<g opacity="{}" text-anchor="middle" font-size="12"><text x="{cx:.1}" y="{:.1}" fill="{}">{}</text><text x="{cx:.1}" y="{:.1}" fill="{LABEL}">{hz}</text></g>"#,
            if on { 1.0 } else { 0.35 },
            y + 12.0,
            g.color,
            g.name,
            y + 28.0
        );
    }
}
