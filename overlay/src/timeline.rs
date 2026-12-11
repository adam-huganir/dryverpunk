//! A recording on a time axis: the frame at any moment, the frames over a span, and the events
//! (impacts, gear changes) the overlay marks.

use crate::recording::{Frame, Recording};

/// An impact jolt this strong or more is an event.
const HIT_MIN: f32 = 0.15;
/// An impact counts once: the strongest frame within this many seconds either side.
const HIT_SPAN: f64 = 0.25;

pub struct Hit {
    pub t: f64,
    /// The jolt, signed like the force.
    pub force: f32,
}

pub struct Shift {
    pub t: f64,
}

pub struct Timeline {
    pub recording: Recording,
    pub hits: Vec<Hit>,
    pub shifts: Vec<Shift>,
}

impl Timeline {
    pub fn new(recording: Recording) -> Self {
        let frames = &recording.frames;
        let mut hits = Vec::new();
        for (i, f) in frames.iter().enumerate() {
            let a = f.forces.impact.abs();
            if a < HIT_MIN {
                continue;
            }
            let near = frames.iter().filter(|g| (g.t - f.t).abs() <= HIT_SPAN);
            // The first of equal peaks wins, so a flat-topped jolt counts once.
            let peak = near.clone().all(|g| g.forces.impact.abs() <= a)
                && !frames[..i]
                    .iter()
                    .rev()
                    .take_while(|g| f.t - g.t <= HIT_SPAN)
                    .any(|g| g.forces.impact.abs() >= a);
            if peak {
                hits.push(Hit {
                    t: f.t,
                    force: f.forces.impact,
                });
            }
        }
        let shifts = frames
            .windows(2)
            .filter(|w| w[1].gear != w[0].gear)
            .map(|w| Shift { t: w[1].t })
            .collect();
        Timeline {
            recording,
            hits,
            shifts,
        }
    }

    pub fn start(&self) -> f64 {
        self.recording.frames[0].t
    }

    pub fn end(&self) -> f64 {
        self.recording.frames[self.recording.frames.len() - 1].t
    }

    /// The index of the last frame at or before `t` (0 before the start).
    pub fn index(&self, t: f64) -> usize {
        self.recording
            .frames
            .partition_point(|f| f.t <= t)
            .saturating_sub(1)
    }

    /// The recording at time `t`, or `None` outside it. A video frame `frame_dt` long would miss a
    /// one-frame jolt between two samples, so the strongest impact since the last video frame is
    /// kept.
    pub fn at(&self, t: f64, frame_dt: f64) -> Option<Frame> {
        let frames = &self.recording.frames;
        if t < self.start() || t > self.end() {
            return None;
        }
        let i = self.index(t);
        let a = &frames[i];
        let mut f = match frames.get(i + 1) {
            Some(b) if b.t > a.t => a.lerp(b, ((t - a.t) / (b.t - a.t)) as f32),
            _ => a.clone(),
        };
        let since = t - frame_dt;
        let peak = frames[..=i]
            .iter()
            .rev()
            .take_while(|g| g.t > since)
            .map(|g| g.forces.impact)
            .fold(0.0f32, |m, v| if v.abs() > m.abs() { v } else { m });
        if peak.abs() > f.forces.impact.abs() {
            f.forces.impact = peak;
        }
        f.t = t;
        Some(f)
    }

    /// The frames from `t - span` to `t`, at most `max` of them, evenly picked, always ending on
    /// the frame at `t`.
    pub fn history(&self, t: f64, span: f64, max: usize) -> Vec<&Frame> {
        let frames = &self.recording.frames;
        let (i0, i1) = (self.index(t - span), self.index(t));
        let step = ((i1 - i0) / max.max(1)).max(1);
        let mut out: Vec<&Frame> = (i0..=i1).step_by(step).map(|i| &frames[i]).collect();
        if out.last().is_some_and(|f| !std::ptr::eq(*f, &frames[i1])) {
            out.push(&frames[i1]);
        }
        out
    }

    /// Seconds since the last gear change at or before `t`.
    pub fn since_shift(&self, t: f64) -> Option<f64> {
        self.shifts.iter().rev().find(|s| s.t <= t).map(|s| t - s.t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recording::Meta;

    fn rec(points: &[(f64, f32, i32)]) -> Recording {
        let frames = points
            .iter()
            .map(|&(t, impact, gear)| {
                let mut f = Frame {
                    t,
                    gear,
                    rim_deg: t as f32 * 10.0,
                    ..Frame::default()
                };
                f.forces.impact = impact;
                f
            })
            .collect();
        Recording {
            meta: Meta::default(),
            frames,
        }
    }

    #[test]
    fn at_blends_between_frames_and_is_none_outside() {
        let tl = Timeline::new(rec(&[(0.0, 0.0, 1), (1.0, 0.0, 1)]));
        assert!((tl.at(0.25, 0.01).unwrap().rim_deg - 2.5).abs() < 1e-4);
        assert!(tl.at(-0.1, 0.01).is_none());
        assert!(tl.at(1.1, 0.01).is_none());
    }

    #[test]
    fn at_keeps_a_jolt_between_video_frames() {
        let tl = Timeline::new(rec(&[
            (0.0, 0.0, 1),
            (0.01, 0.8, 1),
            (0.02, 0.0, 1),
            (0.05, 0.0, 1),
        ]));
        assert!((tl.at(0.03, 1.0 / 30.0).unwrap().forces.impact - 0.8).abs() < 1e-6);
        assert!(tl.at(0.05, 0.01).unwrap().forces.impact.abs() < 1e-6);
    }

    #[test]
    fn events_count_each_jolt_and_gear_change_once() {
        let tl = Timeline::new(rec(&[
            (0.0, 0.0, 1),
            (0.1, 0.5, 1),
            (0.2, 0.5, 2),
            (0.3, 0.2, 2),
            (2.0, -0.4, 3),
        ]));
        let hits: Vec<f64> = tl.hits.iter().map(|h| h.t).collect();
        assert_eq!(hits, vec![0.1, 2.0]);
        assert_eq!(tl.shifts.len(), 2);
        assert!((tl.since_shift(0.5).unwrap() - 0.3).abs() < 1e-9);
    }
}
