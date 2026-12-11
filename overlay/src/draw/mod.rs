//! One video frame of the overlay as SVG: a panel with the wheel dial, the vibration labels under
//! it and, optionally, the strip chart of the last seconds with its key. The look follows the
//! "Compact overlay" mock-up ([FFB overlay](../../../docs/design/ffb/overlay.md)).

mod dial;
mod groups;
mod strip;
mod svg;

use std::fmt::Write;

use crate::recording::Frame;
use crate::timeline::Timeline;

/// The panel's size in SVG units, which are pixels at 1080p.
pub const PANEL_H: f32 = 300.0;
const WIDE_W: f32 = 958.0;
const NARROW_W: f32 = 280.0;

pub const FONT: &str = "'Chakra Petch', Inter, 'Segoe UI', Arial, sans-serif";
pub const INK: &str = "#ffffff";
pub const LABEL: &str = "#c4cbd9";
pub const MUTED: &str = "#9aa4b8";
pub const RED: &str = "#ff4d5e";

#[derive(Clone, Copy)]
pub struct Layout {
    pub strip: bool,
}

impl Layout {
    pub fn width(&self) -> f32 {
        if self.strip { WIDE_W } else { NARROW_W }
    }
}

/// Everything about the moment being drawn that isn't in the frame itself.
pub struct Moment<'a> {
    pub timeline: &'a Timeline,
    pub frame: &'a Frame,
    /// Recording time, seconds (the frame's `t`).
    pub t: f64,
}

/// The overlay at one moment, as a complete SVG document `layout.width()` × [`PANEL_H`] units.
pub fn frame_svg(layout: Layout, m: &Moment) -> String {
    let w = layout.width();
    let mut s = String::with_capacity(48 * 1024);
    let _ = write!(
        s,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{PANEL_H}" viewBox="0 0 {w} {PANEL_H}" font-family="{FONT}" font-weight="600">"#
    );
    let _ = write!(
        s,
        r##"<rect x="0.5" y="0.5" width="{}" height="{}" rx="20" fill="#080a12" fill-opacity="0.78" stroke="#ffffff" stroke-opacity="0.1"/>"##,
        w - 1.0,
        PANEL_H - 1.0
    );
    dial::draw(&mut s, m, 28.0, 16.0, 224.0);
    dial::draw_cells(&mut s, m, 20.0, 246.0, 240.0);
    if layout.strip {
        strip::draw(&mut s, m, 280.0, 16.0);
    }
    s.push_str("</svg>");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recording::{Meta, Recording};

    fn timeline() -> Timeline {
        let frames = (0..200)
            .map(|i| {
                let t = f64::from(i) * 0.05;
                let mut f = Frame {
                    t,
                    gear: 2 + i / 80,
                    rim_deg: (t as f32 * 2.0).sin() * 120.0,
                    ..Frame::default()
                };
                f.forces.aligning = 0.4;
                f.delivered = 0.45;
                f.forces.impact = if i == 150 { 0.7 } else { 0.0 };
                f.vibrations.road.requested = 0.3;
                f.vibrations.road.played = 0.2;
                f.vibrations.road.hz = 30.0;
                f.vibrations.engine.requested = 0.1;
                f.vibrations.engine.hz = 50.0;
                f
            })
            .collect();
        Timeline::new(Recording {
            meta: Meta::default(),
            frames,
        })
    }

    #[test]
    fn frame_svg_parses_for_both_layouts() {
        let tl = timeline();
        let frame = tl.at(7.6, 1.0 / 60.0).unwrap();
        for strip in [true, false] {
            let svg = frame_svg(
                Layout { strip },
                &Moment {
                    timeline: &tl,
                    frame: &frame,
                    t: 7.6,
                },
            );
            let tree = resvg::usvg::Tree::from_str(&svg, &Default::default(), &Default::default());
            assert!(tree.is_ok(), "{:?}", tree.err());
        }
    }
}
