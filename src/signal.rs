//! Small trackers shared by the tick's components: how fast a reading changes ([`Rate`]) and
//! how long a value has held ([`Since`]).

use std::time::{Duration, Instant};

/// How fast a reading changes per second: the difference from the last reading over the
/// tick's `dt`, low-passed over a time constant. Starts again (rate 0) when there is no
/// reading.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rate {
    last: Option<f32>,
    rate: f32,
}

impl Rate {
    /// Ticks shorter or longer than this (seconds) give no difference: the same instant, or a
    /// stalled frame.
    const DT: std::ops::Range<f32> = 0.0005..0.25;

    /// `value`: this tick's reading (`None` or not finite: no reading); `dt`: seconds since
    /// the last tick; `tau`: the smoothing time constant, seconds. Returns the smoothed rate.
    ///
    /// The game can update a reading less often than the plugin ticks (physics at 60 Hz
    /// under a 144 Hz frame rate): the raw difference then reads 0 on most ticks and a
    /// multiple of the real rate on the others, which the smoothing evens out.
    pub fn update(&mut self, value: Option<f32>, dt: f32, tau: f32) -> f32 {
        let Some(value) = value.filter(|v| v.is_finite()) else {
            *self = Rate::default();
            return 0.0;
        };
        if let Some(last) = self.last.replace(value) {
            if Self::DT.contains(&dt) {
                let raw = (value - last) / dt;
                self.rate += (raw - self.rate) * (dt / (tau.max(0.0) + dt));
            } else if dt >= Self::DT.end {
                self.rate = 0.0;
            }
        }
        self.rate
    }

    /// The smoothed rate as of the last update.
    pub fn get(&self) -> f32 {
        self.rate
    }
}

/// A value and when it started: the clock starts again whenever the value changes.
#[derive(Clone, Copy, Debug)]
pub struct Since<T> {
    at: Option<(T, Instant)>,
}

impl<T> Default for Since<T> {
    fn default() -> Self {
        Since { at: None }
    }
}

impl<T: PartialEq> Since<T> {
    /// Note this tick's `value`. Returns whether the clock (re)started: the first value, or
    /// one that differs from the last.
    pub fn update(&mut self, value: T, now: Instant) -> bool {
        let fresh = self.at.as_ref().is_none_or(|(last, _)| *last != value);
        if fresh {
            self.at = Some((value, now));
        }
        fresh
    }

    /// How long the value has held, `None` when there is none.
    pub fn elapsed(&self, now: Instant) -> Option<Duration> {
        self.at
            .as_ref()
            .map(|(_, t)| now.saturating_duration_since(*t))
    }

    /// No value: the next [`Since::update`] starts the clock.
    pub fn clear(&mut self) {
        self.at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_is_smoothed_and_survives_repeated_readings() {
        // A reading that rises 1.0 per second but only updates every third tick.
        let mut r = Rate::default();
        let dt = 1.0 / 180.0;
        let mut seen = Vec::new();
        for i in 0..180u16 {
            let value = f32::from(i / 3) * 3.0 * dt;
            seen.push(r.update(Some(value), dt, 0.04));
        }
        let settled = &seen[90..];
        assert!(
            settled.iter().all(|v| (0.7..1.3).contains(v)),
            "{settled:?}"
        );
    }

    #[test]
    fn rate_starts_again_without_a_reading() {
        let mut r = Rate::default();
        r.update(Some(0.0), 0.01, 0.04);
        assert!(r.update(Some(1.0), 0.01, 0.04) > 0.0);
        assert_eq!(r.update(None, 0.01, 0.04), 0.0);
        assert_eq!(r.update(Some(f32::NAN), 0.01, 0.04), 0.0);
        // The first reading after a gap has nothing to compare with.
        assert_eq!(r.update(Some(5.0), 0.01, 0.04), 0.0);
        // A stalled frame gives no rate.
        assert_eq!(r.update(Some(9.0), 0.5, 0.04), 0.0);
    }

    #[test]
    fn since_restarts_when_the_value_changes() {
        let t = Instant::now();
        let ms = Duration::from_millis(1);
        let mut s = Since::default();
        assert_eq!(s.elapsed(t), None);
        assert!(s.update(3, t));
        assert!(!s.update(3, t + 50 * ms));
        assert_eq!(s.elapsed(t + 50 * ms), Some(50 * ms));
        assert!(s.update(2, t + 60 * ms));
        assert_eq!(s.elapsed(t + 70 * ms), Some(10 * ms));
        s.clear();
        assert_eq!(s.elapsed(t + 80 * ms), None);
        assert!(s.update(2, t + 80 * ms));
    }
}
