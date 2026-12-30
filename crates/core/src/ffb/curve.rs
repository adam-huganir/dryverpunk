//! An optional force curve from a file, in place of the minimum-force lift ([`super::shape`]).
//!
//! The file is a wheel calibration table in the format Assetto Corsa's Content Manager and
//! the usual wheel LUT generators write: one `input|output` pair per line, both 0..=1, where
//! `input` is the force wanted and `output` what to send so the wheel gives it. Lines that
//! are empty or start with `#` or `;` are skipped.
//!
//! It is read once into a table of evenly spaced steps, so applying it on the device thread
//! is one multiply and one blend.

/// Steps in the table (the table has one more entry than steps).
const STEPS: usize = 64;
/// The most pairs read from a file.
const MAX_POINTS: usize = 512;

/// A force curve on a request in -1..=1, the same on both sides of center.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    table: [f32; STEPS + 1],
}

impl Curve {
    /// Read `text`. The inputs must rise and the outputs must not fall; `0|0` is added when
    /// the file starts later, and the last output is held up to 1.
    pub fn parse(text: &str) -> Result<Curve, String> {
        let mut points: Vec<(f32, f32)> = vec![(0.0, 0.0)];
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let pair = line
                .split_once('|')
                .and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)));
            let Some((x, y)): Option<(f32, f32)> = pair else {
                return Err(format!("line {}: not `input|output`", n + 1));
            };
            if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
                return Err(format!("line {}: values must be within 0..1", n + 1));
            }
            let &(last_x, last_y) = points.last().expect("starts with one point");
            if x == 0.0 && points.len() == 1 {
                // The file's own first point: force at rest stays zero.
                continue;
            }
            if x <= last_x || y < last_y {
                return Err(format!(
                    "line {}: inputs must rise and outputs must not fall",
                    n + 1
                ));
            }
            if points.len() == MAX_POINTS {
                return Err(format!("more than {MAX_POINTS} points"));
            }
            points.push((x, y));
        }
        if points.len() < 2 {
            return Err("no points".into());
        }
        let mut table = [0.0; STEPS + 1];
        let mut seg = 0;
        for (i, out) in table.iter_mut().enumerate() {
            let x = i as f32 / STEPS as f32;
            while seg + 2 < points.len() && points[seg + 1].0 < x {
                seg += 1;
            }
            let ((x0, y0), (x1, y1)) = (points[seg], points[seg + 1]);
            *out = if x >= x1 {
                y1
            } else {
                y0 + (y1 - y0) * (x - x0) / (x1 - x0)
            };
        }
        Ok(Curve { table })
    }

    /// The force to send for request `t`. Past ±1 it carries on along the last step, so the
    /// unclipped force stays continuous.
    pub fn apply(&self, t: f32) -> f32 {
        let a = t.abs() * STEPS as f32;
        let i = (a as usize).min(STEPS - 1);
        let (lo, hi) = (self.table[i], self.table[i + 1]);
        t.signum() * (lo + (hi - lo) * (a - i as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_table_and_blends_between_its_points() {
        let c = Curve::parse("# G29\n0|0\n0.5|0.75\n\n1|1\n").unwrap();
        assert_eq!(c.apply(0.0), 0.0);
        assert!((c.apply(0.25) - 0.375).abs() < 1e-5);
        assert!((c.apply(-0.5) + 0.75).abs() < 1e-5);
        assert!((c.apply(0.75) - 0.875).abs() < 1e-5);
        assert!((c.apply(1.0) - 1.0).abs() < 1e-5);
        // Past full scale: along the last step.
        assert!((c.apply(1.5) - 1.25).abs() < 1e-4);
    }

    #[test]
    fn a_table_that_starts_late_or_ends_early_is_completed() {
        let c = Curve::parse("0.25|0.5\n0.5|0.6").unwrap();
        assert!((c.apply(0.125) - 0.25).abs() < 1e-5);
        assert!((c.apply(1.0) - 0.6).abs() < 1e-5);
    }

    #[test]
    fn a_bad_table_is_refused_with_its_line() {
        assert!(Curve::parse("").is_err());
        assert!(Curve::parse("0|0").is_err());
        assert!(Curve::parse("0.5 0.5").unwrap_err().contains("line 1"));
        assert!(
            Curve::parse("0.2|0.3\n0.1|0.4")
                .unwrap_err()
                .contains("line 2")
        );
        assert!(
            Curve::parse("0.2|0.3\n0.4|0.2")
                .unwrap_err()
                .contains("line 2")
        );
        assert!(Curve::parse("0.2|1.3").unwrap_err().contains("line 1"));
    }
}
