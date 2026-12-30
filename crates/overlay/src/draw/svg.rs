//! Small SVG path helpers. Angles are degrees clockwise from 12 o'clock.

use std::fmt::Write;

pub fn point(cx: f32, cy: f32, r: f32, deg: f32) -> (f32, f32) {
    let a = deg.to_radians();
    (cx + r * a.sin(), cy - r * a.cos())
}

/// An arc path from `a0` to `a1`, or an empty string when it's too short to see.
pub fn arc(cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> String {
    if (a1 - a0).abs() < 0.4 {
        return String::new();
    }
    let (x0, y0) = point(cx, cy, r, a0);
    let (x1, y1) = point(cx, cy, r, a1);
    let large = u8::from((a1 - a0).abs() > 180.0);
    let sweep = u8::from(a1 > a0);
    format!("M {x0:.1} {y0:.1} A {r} {r} 0 {large} {sweep} {x1:.1} {y1:.1}")
}

/// A path through points, `M x y L x y ...`.
pub fn polyline(points: impl IntoIterator<Item = (f32, f32)>) -> String {
    let mut d = String::new();
    for (i, (x, y)) in points.into_iter().enumerate() {
        let _ = write!(d, "{}{x:.1} {y:.1}", if i == 0 { "M " } else { " L " });
    }
    d
}
