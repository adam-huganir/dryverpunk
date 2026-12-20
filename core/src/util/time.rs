use std::ops::Range;
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq)]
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
        if let Some(at) = self.at.as_ref() {
            Some(now - at.1)
        } else {
            None
        }
    }

    pub fn update(&mut self, value: T, now: Instant) -> bool {
        if let Some(at) = self.at.as_ref() {
            if &at.0 == &value {
                return false;
            }
        }
        self.at = Some((value, now));
        true
    }
    pub fn clear(&mut self) {
        self.at = None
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
}
