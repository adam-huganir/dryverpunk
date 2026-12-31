//! Braking: a buzz near the front tires' grip limit.

use super::types::Conditions;
use super::{by_speed, from_half};

/// The brake pedal above which front slip counts as braking.
const BRAKE_PEDAL_MIN: f32 = 0.1;
/// The front slip (0 rolling .. 1 locked) where the buzz starts, at half its
/// strength, and where it is full.
const BUZZ_SLIP: (f32, f32) = (0.10, 0.30);
/// The speeds (m/s) over which the buzz fades in, so a stop doesn't end in a step.
const BUZZ_SPEEDS: (f32, f32) = (3.0, 8.0);
const BUZZ_VIB: f32 = 0.15;
pub(super) const BUZZ_HZ: f32 = 22.0;

/// The buzz's strength, from the front wheel closest to locking.
pub(super) fn brake_buzz(c: &Conditions) -> f32 {
    let Some(chassis) = c.chassis.filter(|_| c.brake > BRAKE_PEDAL_MIN) else {
        return 0.0;
    };
    let slip = chassis
        .front()
        .filter_map(|wheel| wheel.slip_ratio())
        .map(|ratio| (-ratio).clamp(0.0, 1.0))
        .fold(0.0, f32::max);
    BUZZ_VIB * from_half(slip, BUZZ_SLIP) * by_speed(c.speed, (0.0, 1.0), BUZZ_SPEEDS)
}

#[cfg(test)]
mod tests {
    use super::super::rolling_wheel;
    use super::super::tests::engine_conditions;
    use super::*;
    use dryverpunk_logic::car::{Chassis, PerWheel, Wheel};

    /// Braking at `speed` with the front wheels at `front_slip` and the rear ones rolling.
    fn braking(speed: f32, front_slip: [f32; 2]) -> Conditions {
        let wheel = |slip: f32| rolling_wheel(speed, -slip);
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

    #[test]
    fn buzz_starts_at_half_strength_near_the_grip_limit() {
        assert_eq!(brake_buzz(&braking(20.0, [0.08; 2])), 0.0);
        let start = brake_buzz(&braking(20.0, [0.101; 2]));
        assert!((start - 0.5 * BUZZ_VIB).abs() < 0.001, "{start}");
        let middle = brake_buzz(&braking(20.0, [0.2; 2]));
        assert!((middle - 0.75 * BUZZ_VIB).abs() < 0.001, "{middle}");
        let full = brake_buzz(&braking(20.0, [0.4; 2]));
        assert!((full - BUZZ_VIB).abs() < 1e-6, "{full}");
    }

    #[test]
    fn the_front_wheel_closest_to_locking_counts() {
        let one = brake_buzz(&braking(20.0, [0.0, 0.4]));
        assert_eq!(one, brake_buzz(&braking(20.0, [0.4; 2])));
        // Off the ground it doesn't.
        let mut c = braking(20.0, [0.0, 0.4]);
        c.chassis.as_mut().unwrap().wheels[Wheel::FrontRight].contact = false;
        assert_eq!(brake_buzz(&c), 0.0);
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
        assert!(brake_buzz(&locked) > 0.0);
        assert_eq!(brake_buzz(&coasting), 0.0);
        assert_eq!(brake_buzz(&unreadable), 0.0);
    }

    #[test]
    fn buzz_fades_out_toward_a_stop() {
        let at = |speed| brake_buzz(&braking(speed, [0.4; 2]));
        assert!(at(8.0) > at(5.0) && at(5.0) > at(3.5));
        assert_eq!(at(3.0), 0.0);
    }
}
