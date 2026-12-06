//! ABS and the brake pedal's travel: an optional module (settings `abs.*` and
//! `pedals.brake_full_at`, off by default). Ported in a simpler form from Hardwired, the
//! owner's earlier Logitech mod.
//!
//! One brake channel for the whole car. While braking, each axle's most-locked wheel is
//! watched (its slip ratio, 0 rolling to 1 locked). When one passes the threshold and stays
//! there, the brake is let go until the wheel turns again, comes back a little under the
//! level that locked it, and climbs from there to find the limit again. The wheel plays a
//! pulse while it works (`Out::active`).

use crate::car::Chassis;
use crate::ffb::slip_ratio;

/// Under this speed (m/s) and brake pedal the ABS does nothing.
const MIN_SPEED: f32 = 2.5;
const MIN_BRAKE: f32 = 0.05;
/// A wheel slower than this over the ground (m/s) has no usable slip ratio.
const MIN_WHEEL_SPEED: f32 = 1.5;
/// Above `QUICK_SPEED` (m/s) a wheel must stay over the threshold this long (s): the first
/// moment after the pedal goes on overshoots and clears by itself.
const CONFIRM: f32 = 0.12;
const QUICK_SPEED: f32 = 30.0 / 3.6;
/// Once over, a wheel stays over until this much under the threshold.
const HYSTERESIS: f32 = 0.1;
/// No new release this soon after the last (s).
const MIN_APPLY: f32 = 0.15;
/// The release ends when the worst wheel is back under this slip (or half the threshold, if
/// lower), or after `RELEASE_MAX` (s).
const RELEASE_SLIP: f32 = 0.25;
const RELEASE_MAX: f32 = 0.6;
/// The brake comes back at this share of the level that locked the wheel, then climbs by
/// `RAMP` per second, faster the longer no lock follows.
const REAPPLY: f32 = 0.9;
const RAMP: f32 = 0.5;
/// The throttle held this far against the brake, or the handbrake: the rear wheels are the
/// driver's, not a reason to let the brake go.
const THROTTLE_HOLD: f32 = 0.2;
/// The pulse plays this long after the ABS last worked (s).
const ACTIVE_HOLD: f32 = 0.15;

/// The brake pedal with full braking at `full_at` of its travel (setting
/// `pedals.brake_full_at`; 1 = as it reads). Pedals with a hard stop near the end of their
/// travel never reach 1 otherwise.
pub fn brake_travel(brake: f32, full_at: f32) -> f32 {
    if !(brake.is_finite() && full_at.is_finite()) || full_at >= 1.0 || full_at <= 0.0 {
        return brake;
    }
    (brake / full_at).clamp(0.0, 1.0)
}

/// Each axle's most-locked wheel as a slip, 0 rolling to 1 locked (front, rear); `None`
/// without a usable wheel.
pub fn axle_slip(ch: &Chassis) -> Option<[f32; 2]> {
    let mut slip = [0.0_f32; 2];
    let mut any = false;
    for &w in ch.wheels() {
        if ch.ground_speed[w][0].abs() <= MIN_WHEEL_SPEED {
            continue;
        }
        if let Some(r) = slip_ratio(ch, w) {
            let axle = usize::from(!ch.front_wheels().contains(&w));
            slip[axle] = slip[axle].max((-r).clamp(0.0, 1.0));
            any = true;
        }
    }
    any.then_some(slip)
}

/// What the ABS needs each tick.
#[derive(Clone, Copy, Debug)]
pub struct Inputs {
    /// The brake the driver asks for, 0..1 (after [`brake_travel`]).
    pub brake: f32,
    pub throttle: f32,
    pub handbrake: bool,
    /// Forward speed, m/s.
    pub speed: f32,
    pub on_ground: bool,
    /// [`axle_slip`].
    pub slip: Option<[f32; 2]>,
    /// The slip that counts as locking (setting `abs.slip`).
    pub threshold: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A wheel locked: which axles, their slips, the brake level, the speed.
    Release {
        front: bool,
        rear: bool,
        slip: [f32; 2],
        brake: f32,
        speed: f32,
    },
    /// The wheel turns again (or the release timed out): after how long, and the brake level
    /// it comes back at.
    Reapply {
        after: f32,
        timed_out: bool,
        brake: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Out {
    /// The brake to send to the game.
    pub brake: f32,
    /// The ABS is working (the pulse plays).
    pub active: bool,
    pub event: Option<Event>,
}

#[derive(Debug)]
pub struct Abs {
    releasing: bool,
    /// The highest brake let through.
    cap: f32,
    /// The brake level at the last lock.
    lock_level: f32,
    /// Time in this phase, and with a wheel over the threshold (s).
    in_phase: f32,
    over_for: f32,
    was_over: [bool; 2],
    active_left: f32,
}

impl Default for Abs {
    fn default() -> Self {
        Abs {
            releasing: false,
            cap: 1.0,
            lock_level: 1.0,
            in_phase: 0.0,
            over_for: 0.0,
            was_over: [false; 2],
            active_left: 0.0,
        }
    }
}

impl Abs {
    pub fn update(&mut self, i: &Inputs, dt: f32) -> Out {
        let dt = dt.clamp(0.0, 0.1);
        self.in_phase += dt;
        self.active_left = (self.active_left - dt).max(0.0);
        let brake = if i.brake.is_finite() {
            i.brake.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let braking = brake > MIN_BRAKE && i.speed > MIN_SPEED && i.on_ground;
        let Some(slip) = i.slip.filter(|_| braking) else {
            // Not braking, or no wheel data: the pedal as it is, and the cap recovers.
            *self = Abs {
                cap: (self.cap + dt).min(1.0),
                lock_level: self.lock_level,
                active_left: self.active_left,
                ..Abs::default()
            };
            return Out {
                brake,
                active: false,
                event: None,
            };
        };
        let mut over =
            [0, 1].map(|a| slip[a] > i.threshold - if self.was_over[a] { HYSTERESIS } else { 0.0 });
        if i.handbrake || i.throttle > THROTTLE_HOLD {
            over[1] = false;
        }
        self.was_over = over;
        let any = over[0] || over[1];
        self.over_for = if any { self.over_for + dt } else { 0.0 };
        let confirmed = any && (i.speed < QUICK_SPEED || self.over_for >= CONFIRM);
        let mut event = None;
        let out = if self.releasing {
            let worst = slip[0].max(if over[1] || self.was_over[1] {
                slip[1]
            } else {
                0.0
            });
            let recovered = worst < RELEASE_SLIP.min(i.threshold * 0.5);
            let timed_out = self.in_phase > RELEASE_MAX;
            if recovered || timed_out {
                self.releasing = false;
                self.cap = (self.lock_level * REAPPLY).max(0.1);
                event = Some(Event::Reapply {
                    after: self.in_phase,
                    timed_out: !recovered,
                    brake: brake.min(self.cap),
                });
                self.in_phase = 0.0;
                self.over_for = 0.0;
                brake.min(self.cap)
            } else {
                0.0
            }
        } else {
            self.cap = (self.cap + dt * RAMP * (1.0 + 3.0 * self.in_phase)).min(1.0);
            let out = brake.min(self.cap);
            if confirmed && self.in_phase > MIN_APPLY {
                self.lock_level = out.max(0.1);
                self.releasing = true;
                self.in_phase = 0.0;
                event = Some(Event::Release {
                    front: over[0],
                    rear: over[1],
                    slip,
                    brake: out,
                    speed: i.speed,
                });
                0.0
            } else {
                out
            }
        };
        if self.releasing || out < brake - 0.02 {
            self.active_left = ACTIVE_HOLD;
        }
        Out {
            brake: out,
            active: self.active_left > 0.0,
            event,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car::test_chassis;

    fn input(brake: f32, slip: [f32; 2]) -> Inputs {
        Inputs {
            brake,
            throttle: 0.0,
            handbrake: false,
            speed: 30.0,
            on_ground: true,
            slip: Some(slip),
            threshold: 0.4,
        }
    }

    #[test]
    fn brake_travel_reaches_full_early() {
        assert_eq!(brake_travel(0.5, 1.0), 0.5);
        assert!((brake_travel(0.425, 0.85) - 0.5).abs() < 1e-6);
        assert_eq!(brake_travel(0.85, 0.85), 1.0);
        assert_eq!(brake_travel(0.95, 0.85), 1.0);
        assert_eq!(brake_travel(0.0, 0.85), 0.0);
        assert!(brake_travel(f32::NAN, 0.85).is_nan());
    }

    #[test]
    fn rolling_wheels_leave_the_pedal_alone() {
        let mut abs = Abs::default();
        for _ in 0..200 {
            let out = abs.update(&input(1.0, [0.15, 0.1]), 0.01);
            assert_eq!((out.brake, out.active, out.event), (1.0, false, None));
        }
    }

    #[test]
    fn a_lock_releases_then_comes_back_under_the_level_and_climbs() {
        let mut abs = Abs::default();
        for _ in 0..30 {
            abs.update(&input(0.9, [0.1, 0.1]), 0.01);
        }
        // Over the threshold: nothing for the confirm time, then the brake is let go.
        let mut out = abs.update(&input(0.9, [0.8, 0.1]), 0.01);
        assert_eq!(out.brake, 0.9);
        let mut released = None;
        for _ in 0..20 {
            out = abs.update(&input(0.9, [0.8, 0.1]), 0.01);
            released = released.or(out.event);
        }
        assert!(matches!(
            released,
            Some(Event::Release {
                front: true,
                rear: false,
                ..
            })
        ));
        assert_eq!(out.brake, 0.0);
        assert!(out.active);
        // The wheel turns again: back at 0.9 of the lock level, then climbing.
        out = abs.update(&input(0.9, [0.1, 0.1]), 0.01);
        assert!(matches!(
            out.event,
            Some(Event::Reapply {
                timed_out: false,
                ..
            })
        ));
        assert!((out.brake - 0.81).abs() < 1e-4);
        for _ in 0..100 {
            out = abs.update(&input(0.9, [0.1, 0.1]), 0.01);
        }
        assert_eq!(out.brake, 0.9);
        assert!(!out.active);
    }

    #[test]
    fn a_wheel_that_stays_locked_gets_the_brake_back_after_a_while() {
        let mut abs = Abs::default();
        let mut events = Vec::new();
        for _ in 0..120 {
            events.extend(abs.update(&input(1.0, [0.9, 0.9]), 0.01).event);
        }
        assert!(events.iter().any(|e| matches!(
            e,
            Event::Reapply {
                timed_out: true,
                ..
            }
        )));
    }

    #[test]
    fn not_for_the_handbrake_a_crawl_or_missing_wheel_data() {
        // Rear locked on the handbrake, or with the throttle held against the brake.
        for (handbrake, throttle) in [(true, 0.0), (false, 0.5)] {
            let mut abs = Abs::default();
            for _ in 0..100 {
                let i = Inputs {
                    handbrake,
                    throttle,
                    ..input(0.8, [0.1, 1.0])
                };
                assert_eq!(abs.update(&i, 0.01).brake, 0.8);
            }
        }
        let mut abs = Abs::default();
        for _ in 0..100 {
            let crawl = Inputs {
                speed: 2.0,
                ..input(1.0, [1.0, 1.0])
            };
            assert_eq!(abs.update(&crawl, 0.01).brake, 1.0);
            let blind = Inputs {
                slip: None,
                ..input(1.0, [0.0, 0.0])
            };
            assert_eq!(abs.update(&blind, 0.01).brake, 1.0);
        }
    }

    #[test]
    fn axle_slip_takes_the_most_locked_wheel() {
        let mut ch = test_chassis([0.0; 2], true);
        ch.tire_radius = [0.4; 4];
        ch.ground_speed = [[20.0, 0.0]; 4];
        // Rolling: 50 rad/s x 0.4 m = 20 m/s. Front right at half speed, rear left locked.
        ch.wheel_speed = [50.0, 25.0, 50.0, 0.0];
        let slip = axle_slip(&ch).unwrap();
        assert!(
            (slip[0] - 0.5).abs() < 1e-4 && (slip[1] - 1.0).abs() < 1e-4,
            "{slip:?}"
        );
        // Crawling: nothing usable.
        ch.ground_speed = [[1.0, 0.0]; 4];
        assert_eq!(axle_slip(&ch), None);
    }
}
