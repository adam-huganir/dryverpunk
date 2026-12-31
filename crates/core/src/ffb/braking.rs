//! Braking: a buzz near the front tires' grip limit, and a slower pulse once a front wheel is
//! close to locked.

use super::by_speed;
use super::types::Conditions;

/// The brake pedal above which front slip counts as braking.
const BRAKE_PEDAL_MIN: f32 = 0.1;
/// The front slip (0 rolling .. 1 locked) where the buzz starts, at `BUZZ_START_SHARE` of its
/// strength, and where it is full.
const BUZZ_SLIP: (f32, f32) = (0.10, 0.30);
const BUZZ_START_SHARE: f32 = 0.5;
/// The speeds (m/s) over which the buzz fades in, so a stop doesn't end in a step.
const BUZZ_SPEEDS: (f32, f32) = (3.0, 8.0);
const BUZZ_VIB: f32 = 0.15;
pub(super) const BUZZ_HZ: f32 = 22.0;
/// The front slip that counts as close to locked, and how much slower than the road the wheel
/// must also turn (m/s): the game brakes at a steady slip speed, so near a stop the slip alone
/// climbs on every wheel.
const LOCK_SLIP: f32 = 0.8;
const LOCK_SLIP_SPEED_M_S: f32 = 4.0;
const LOCK_VIB: f32 = 0.2;
pub(super) const LOCK_HZ: f32 = 12.5;

/// The braking cues' strengths this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct BrakingFeel {
    pub buzz: f32,
    pub lock_pulse: f32,
}

impl From<&Conditions> for BrakingFeel {
    fn from(c: &Conditions) -> Self {
        let Some(chassis) = c.chassis.filter(|_| c.brake > BRAKE_PEDAL_MIN) else {
            return Self::default();
        };
        // The front wheel closest to locking.
        let slip = chassis
            .front()
            .filter_map(|wheel| wheel.slip_ratio())
            .map(|ratio| (-ratio).clamp(0.0, 1.0))
            .fold(0.0, f32::max);
        Self {
            buzz: BUZZ_VIB * buzz_share(slip) * by_speed(c.speed, (0.0, 1.0), BUZZ_SPEEDS),
            lock_pulse: if slip > LOCK_SLIP && slip * c.speed.abs() > LOCK_SLIP_SPEED_M_S {
                LOCK_VIB
            } else {
                0.0
            },
        }
    }
}

/// The buzz's share of its full strength at `slip`.
fn buzz_share(slip: f32) -> f32 {
    let (start, full) = BUZZ_SLIP;
    if slip < start {
        return 0.0;
    }
    let toward_full = ((slip - start) / (full - start)).min(1.0);
    BUZZ_START_SHARE + (1.0 - BUZZ_START_SHARE) * toward_full
}

#[cfg(test)]
mod tests {
    use super::super::tests::engine_conditions;
    use super::*;
    use dryverpunk_logic::car::{Chassis, PerWheel, Wheel, WheelState};

    const TIRE_RADIUS_M: f32 = 0.34;

    /// Braking at `speed` with the front wheels at `front_slip` and the rear ones rolling.
    fn braking(speed: f32, front_slip: [f32; 2]) -> Conditions {
        let wheel = |slip: f32| WheelState {
            contact: true,
            ground_speed_m_s: [speed, 0.0],
            tire_radius_m: TIRE_RADIUS_M,
            angular_velocity_rad_s: speed * (1.0 - slip) / TIRE_RADIUS_M,
            ..WheelState::default()
        };
        Conditions {
            speed,
            brake: 0.5,
            chassis: Some(Chassis {
                wheels: PerWheel([
                    wheel(front_slip[0]),
                    wheel(front_slip[1]),
                    wheel(0.0),
                    wheel(0.0),
                ]),
                ..Chassis::default()
            }),
            ..engine_conditions(2)
        }
    }

    fn feel(c: &Conditions) -> BrakingFeel {
        BrakingFeel::from(c)
    }

    #[test]
    fn buzz_starts_at_half_strength_near_the_grip_limit() {
        assert_eq!(feel(&braking(20.0, [0.08; 2])), BrakingFeel::default());
        let start = feel(&braking(20.0, [0.101; 2])).buzz;
        assert!((start - 0.5 * BUZZ_VIB).abs() < 0.001, "{start}");
        let middle = feel(&braking(20.0, [0.2; 2])).buzz;
        assert!((middle - 0.75 * BUZZ_VIB).abs() < 0.001, "{middle}");
        let full = feel(&braking(20.0, [0.4; 2])).buzz;
        assert!((full - BUZZ_VIB).abs() < 1e-6, "{full}");
    }

    #[test]
    fn the_front_wheel_closest_to_locking_counts() {
        let one = feel(&braking(20.0, [0.0, 0.4]));
        assert_eq!(one, feel(&braking(20.0, [0.4; 2])));
        // Off the ground it doesn't.
        let mut c = braking(20.0, [0.0, 0.4]);
        c.chassis.as_mut().unwrap().wheels[Wheel::FrontRight].contact = false;
        assert_eq!(feel(&c), BrakingFeel::default());
    }

    #[test]
    fn needs_the_pedal_and_a_readable_chassis() {
        let locked = braking(20.0, [1.0; 2]);
        let coasting = Conditions {
            brake: 0.05,
            ..braking(20.0, [1.0; 2])
        };
        let unreadable = Conditions {
            chassis: None,
            ..braking(20.0, [1.0; 2])
        };
        assert!(feel(&locked).lock_pulse > 0.0);
        assert_eq!(feel(&coasting), BrakingFeel::default());
        assert_eq!(feel(&unreadable), BrakingFeel::default());
    }

    #[test]
    fn buzz_fades_out_toward_a_stop() {
        let at = |speed| feel(&braking(speed, [0.4; 2])).buzz;
        assert!(at(8.0) > at(5.0) && at(5.0) > at(3.5));
        assert_eq!(at(3.0), 0.0);
    }

    #[test]
    fn lock_pulse_holds_while_locked_until_nearly_stopped() {
        let at = |speed, slip| feel(&braking(speed, [slip; 2])).lock_pulse;
        for speed in [40.0, 12.0, 9.0, 5.0] {
            assert_eq!(at(speed, 1.0), LOCK_VIB, "{speed} m/s");
        }
        assert_eq!(at(3.5, 1.0), 0.0);
        assert_eq!(at(20.0, 0.7), 0.0);
        // The end of a plain hard stop: 2.9 m/s of slip.
        assert_eq!(at(3.5, 2.9 / 3.5), 0.0);
        // In reverse too.
        assert_eq!(at(-6.0, 1.0), LOCK_VIB);
    }
}
