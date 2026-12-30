use std::ops::Range;
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Copy, Clone)]
pub struct Since<T> {
    at: Option<(T, Instant)>,
}

impl<T> Default for Since<T> {
    fn default() -> Self {
        Since { at: None }
    }
}

impl<T: PartialEq> Since<T> {
    pub fn elapsed(&self, now: Instant) -> Option<Duration> {
        self.at.as_ref().map(|at| now - at.1)
    }

    pub fn update(&mut self, value: T, now: Instant) -> bool {
        if let Some(at) = self.at.as_ref()
            && at.0 == value
        {
            return false;
        }
        self.at = Some((value, now));
        true
    }
    pub fn clear(&mut self) {
        self.at = None
    }

    pub fn get(&self) -> Option<&T> {
        self.at.as_ref().map(|(inner, _)| inner)
    }
}

#[derive(Default, Debug)]
pub struct Rate {
    last: Option<f32>,
    rate: f32,
}

impl Rate {
    const DT: Range<f32> = 0.0005..0.25;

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

    pub fn get(&self) -> f32 {
        self.rate
    }
}

/// Paces packets or rows at a target rate when it is only checked once per game frame.
///
/// Each send is due at the previous due time plus one interval rather than one interval
/// after the frame that sent, so frames arriving slightly early don't lose a whole frame and
/// the average rate matches the target whenever the frame rate is at least as high. Up to
/// two intervals late it keeps the schedule (one frame sends a little early to make up);
/// further behind (a hitch, a pause, a lower frame rate) it restarts from now instead of
/// sending a burst to catch up.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pacer {
    next: Option<Instant>,
}

impl Pacer {
    /// Whether a packet is due at `now` for `rate_hz` (clamped to `1..=240`); when it is, the
    /// next due time is scheduled.
    pub fn due(&mut self, now: Instant, rate_hz: u16) -> bool {
        let interval = Duration::from_secs_f64(1.0 / f64::from(rate_hz.clamp(1, 240)));
        let next = match self.next {
            None => now + interval,
            Some(next) if now < next => return false,
            Some(next) if now.saturating_duration_since(next) > interval * 2 => now + interval,
            Some(next) => next + interval,
        };
        self.next = Some(next);
        true
    }

    pub fn reset(&mut self) {
        self.next = None;
    }
}

#[cfg(test)]
mod test {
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
        println!("{s:?}");
        assert_eq!(s.elapsed(t), None);
        println!("{s:?}");
        assert!(s.update(3, t));
        assert!(!s.update(3, t + 50 * ms));
        assert_eq!(s.elapsed(t + 50 * ms), Some(50 * ms));
        assert!(s.update(2, t + 60 * ms));
        assert_eq!(s.elapsed(t + 70 * ms), Some(10 * ms));
        s.clear();
        assert_eq!(s.elapsed(t + 80 * ms), None);
        assert!(s.update(2, t + 80 * ms));
    }

    #[test]
    fn pacer_holds_the_target_rate_at_a_matching_frame_rate() {
        let t0 = Instant::now();
        let mut pacer = Pacer::default();
        // 60 fps with +-0.3 ms jitter against a 60 Hz target.
        let mut t = Duration::ZERO;
        let mut sent = 0;
        for i in 0..600 {
            let jitter = if i % 2 == 0 { -300 } else { 300 };
            let frame = Duration::from_micros((16_667 + jitter) as u64);
            t += frame;
            if pacer.due(t0 + t, 60) {
                sent += 1;
            }
        }
        assert!(sent >= 595, "sent {sent} of 600");

        // 144 fps against 60 Hz: 60 per second, not 48.
        let mut pacer = Pacer::default();
        let frame = Duration::from_micros(6_944);
        let sent = (1..=1440)
            .filter(|i| pacer.due(t0 + frame * *i, 60))
            .count();
        assert!((598..=601).contains(&sent), "sent {sent} in 10 s");
    }

    #[test]
    fn pacer_restarts_after_a_hitch_instead_of_bursting() {
        let t0 = Instant::now();
        let mut pacer = Pacer::default();
        assert!(pacer.due(t0, 10));
        // One second late: sends once, then waits a full interval.
        let late = t0 + Duration::from_secs(1);
        assert!(pacer.due(late, 10));
        assert!(!pacer.due(late + Duration::from_millis(50), 10));
        assert!(pacer.due(late + Duration::from_millis(100), 10));
    }
}
