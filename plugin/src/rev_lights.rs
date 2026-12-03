//! Rev lights (docs/using/hardware/g923.md#rev-lights): the wheel's LEDs follow the engine RPM,
//! lit by the Logitech driver from a DirectInput escape on the wheel device
//! (`Wheel::play_leds`). The tick stores the RPM fraction here and the device thread, which
//! owns the wheel, sends it (`device.rs`), paced: a change at most every `MIN_GAP`, and the
//! same value again every `KEEPALIVE`.
//!
//! Until 2026-12-01 there was also a HID++ way (its own HID handle and writer thread); it
//! broke the G923's force feedback and was removed.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// RPM fraction (0 idle, 1 the gear's shift point: its TweakDB max engine RPM, else the
/// engine's max; lib.rs `shift_fraction`) where the first light comes on, and where all are
/// lit; at and over the second they blink. In top gear 0.93 is the limiter shudder's start
/// (ffb.rs).
pub const START: f32 = 0.6;
pub const FULL: f32 = 0.93;
pub const MIN_GAP: Duration = Duration::from_millis(50);
pub const KEEPALIVE: Duration = Duration::from_secs(1);
const BLINK_HALF: Duration = Duration::from_millis(100);
/// The RPM fraction for the device thread, f32 bits: NaN = off (the thread darkens the
/// lights once), 0 = dark.
static RPM: AtomicU32 = AtomicU32::new(0x7FC0_0000);

/// Called every tick: `rpm_fraction` while driving with the engine running, `None` for dark.
/// With the setting off the device thread darkens the lights once and then leaves them.
pub fn update(enabled: bool, rpm_fraction: Option<f32>) {
    let rpm = if enabled {
        rpm_fraction.unwrap_or(0.0)
    } else {
        f32::NAN
    };
    RPM.store(rpm.to_bits(), Ordering::Relaxed);
}

/// Dark, at shutdown (the device thread sends it if it gets the chance).
pub fn off() {
    RPM.store(0.0_f32.to_bits(), Ordering::Relaxed);
}

/// For the device thread: the RPM fraction to show (0 = dark), or `None` when the lights
/// are off. At and over `FULL` it blinks (all lit, then dark, every `BLINK_HALF`): the
/// driver shows a value over the red line as all lit and doesn't flash them on the G923
/// (`task leds`, 2026-12-01).
pub fn driver_rpm() -> Option<f32> {
    static BLINK_START: OnceLock<Instant> = OnceLock::new();
    let r = f32::from_bits(RPM.load(Ordering::Relaxed));
    if r.is_nan() {
        return None;
    }
    Some(blink(r, BLINK_START.get_or_init(Instant::now).elapsed()))
}

/// `r` itself under `FULL`; at and over it, `r` (all lit) or 0 (dark) by the half period.
fn blink(r: f32, since: Duration) -> f32 {
    if r < FULL || (since.as_millis() / BLINK_HALF.as_millis()).is_multiple_of(2) {
        r
    } else {
        0.0
    }
}

/// The device thread's pacing of the lights: what was last sent, and whether to stop.
#[derive(Default)]
pub struct DriverPacer {
    sent: Option<(f32, Instant)>,
    failed: bool,
}

impl DriverPacer {
    /// The RPM fraction to send now, if any: a change at most every `MIN_GAP`, the same
    /// value every `KEEPALIVE`, and 0 once when the lights turn off. Nothing after a failed
    /// write until the setting is turned off and on again.
    pub fn due(&mut self, wanted: Option<f32>, now: Instant) -> Option<f32> {
        let Some(r) = wanted else {
            self.failed = false;
            return self.sent.take().map(|_| 0.0);
        };
        if self.failed {
            return None;
        }
        let send = match self.sent {
            None => true,
            Some((last, at)) => {
                let gap = now.saturating_duration_since(at);
                gap >= MIN_GAP && ((last - r).abs() >= 0.005 || gap >= KEEPALIVE)
            }
        };
        send.then(|| {
            self.sent = Some((r, now));
            r
        })
    }

    /// The write failed: stop until the setting is turned off and on again.
    pub fn failed(&mut self) {
        self.failed = true;
    }

    /// The wheel was reopened: send again from scratch.
    pub fn reset(&mut self) {
        self.sent = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn driver_blinks_over_the_red_line() {
        let half = BLINK_HALF;
        // Under the red line: steady.
        assert_eq!(blink(0.8, half), 0.8);
        // At and over it: lit, dark, lit by the half period.
        assert_eq!(blink(FULL, Duration::ZERO), FULL);
        assert_eq!(blink(1.0, half), 0.0);
        assert_eq!(blink(1.0, half * 2), 1.0);
    }

    #[test]
    fn driver_pacing() {
        let t0 = Instant::now();
        let mut p = DriverPacer::default();
        assert_eq!(p.due(None, t0), None);
        assert_eq!(p.due(Some(0.5), t0), Some(0.5));
        // A change inside the gap waits; after it, it goes.
        assert_eq!(p.due(Some(0.6), t0 + Duration::from_millis(10)), None);
        assert_eq!(p.due(Some(0.6), t0 + MIN_GAP), Some(0.6));
        // The same value only as a keepalive.
        let t1 = t0 + MIN_GAP;
        assert_eq!(p.due(Some(0.6), t1 + MIN_GAP), None);
        assert_eq!(p.due(Some(0.6), t1 + KEEPALIVE), Some(0.6));
        // Off: dark once, then nothing.
        assert_eq!(p.due(None, t1 + KEEPALIVE), Some(0.0));
        assert_eq!(p.due(None, t1 + KEEPALIVE), None);
        // A failure stops it until off and on again.
        assert_eq!(p.due(Some(0.3), t1), Some(0.3));
        p.failed();
        assert_eq!(p.due(Some(0.4), t1 + KEEPALIVE), None);
        assert_eq!(p.due(None, t1 + KEEPALIVE), Some(0.0));
        assert_eq!(p.due(Some(0.4), t1 + KEEPALIVE), Some(0.4));
    }
}
