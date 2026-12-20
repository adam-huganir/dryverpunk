//! One video frame of the overlay as SVG: a panel with the wheel dial and the vibration labels
//! under it, the strip chart of the last seconds with its key, or both side by side. The look
//! follows the "Compact overlay" mock-up ([FFB overlay](../../../../docs/design/ffb/overlay.md)).

mod dial;
mod groups;
mod strip;
mod svg;

use std::fmt::Write;

use crate::recording::Frame;
use crate::timeline::Timeline;

/// The panel's height in SVG units, which are pixels at 1080p.
pub const PANEL_H: f32 = 300.0;
/// Where the strip chart starts in the full panel, and its padding on its own.
const STRIP_X: f32 = 280.0;
const STRIP_PAD: f32 = 20.0;

pub const FONT: &str = "'Chakra Petch', Inter, 'Segoe UI', Arial, sans-serif";
pub const INK: &str = "#ffffff";
pub const LABEL: &str = "#c4cbd9";
pub const MUTED: &str = "#9aa4b8";
pub const RED: &str = "#ff4d5e";

/// What a panel holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Widget {
    /// The dial and the strip chart side by side.
    Panel,
    /// The wheel dial and the vibration labels under it.
    Dial,
    /// The strip chart and its key.
    Chart,
}

impl Widget {
    /// The panel's width in SVG units.
    pub fn width(self) -> f32 {
        match self {
            Widget::Panel => 958.0,
            Widget::Dial => STRIP_X,
            Widget::Chart => 958.0 - STRIP_X + STRIP_PAD,
        }
    }

    /// The name `--split` gives this widget's file.
    pub fn name(self) -> &'static str {
        match self {
            Widget::Panel => "panel",
            Widget::Dial => "dial",
            Widget::Chart => "chart",
        }
    }
}

/// Everything about the moment being drawn that isn't in the frame itself.
pub struct Moment<'a> {
    pub timeline: &'a Timeline,
    pub frame: &'a Frame,
    /// Recording time, seconds (the frame's `t`).
    pub t: f64,
}

/// `widget` at one moment, as a complete SVG document `widget.width()` × [`PANEL_H`] units.
pub fn frame_svg(widget: Widget, m: &Moment) -> String {
    let w = widget.width();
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
    if widget != Widget::Chart {
        dial::draw(&mut s, m, 28.0, 16.0, 224.0);
        dial::draw_cells(&mut s, m, 20.0, 246.0, 240.0);
    }
    match widget {
        Widget::Panel => strip::draw(&mut s, m, STRIP_X, 16.0),
        Widget::Chart => strip::draw(&mut s, m, STRIP_PAD, 16.0),
        Widget::Dial => {}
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
    fn frame_svg_parses_for_every_widget() {
        let tl = timeline();
        let frame = tl.at(7.6, 1.0 / 60.0).unwrap();
        for widget in [Widget::Panel, Widget::Dial, Widget::Chart] {
            let svg = frame_svg(
                widget,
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
