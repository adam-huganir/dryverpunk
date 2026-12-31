//! Wheelspin: a buzz while a wheel turns faster than the road under power.

use super::from_half;
use super::types::Conditions;

const THROTTLE_MIN: f32 = 0.2;
/// The slip ratio (0 rolling, 1 twice the road's speed) where the buzz starts, at half its
/// strength, and where it is full.
const SPIN_SLIP: (f32, f32) = (0.2, 1.0);
pub(super) const SPIN_VIB: f32 = 0.25;
pub(super) const SPIN_HZ: f32 = 45.0;

/// The buzz's share of [`SPIN_VIB`], from the wheel that spins most.
pub(super) fn wheelspin(c: &Conditions) -> f32 {
    let Some(chassis) = c.chassis.filter(|_| c.throttle > THROTTLE_MIN) else {
        return 0.0;
    };
    let slip = chassis
        .each()
        .filter_map(|(_, wheel)| wheel.slip_ratio())
        .fold(0.0, f32::max);
    from_half(slip, SPIN_SLIP)
}

#[cfg(test)]
mod tests {
    use super::super::rolling_wheel;
    use super::super::tests::engine_conditions;
    use super::*;
    use dryverpunk_logic::car::{Chassis, Layout, PerWheel, Wheel};

    /// Accelerating at 10 m/s with the wheels at `slip` (front left, front right, rear right,
    /// rear left).
    fn accelerating(slip: [f32; 4]) -> Conditions {
        Conditions {
            throttle: 1.0,
            chassis: Some(Chassis {
                wheels: PerWheel(slip.map(|slip| rolling_wheel(10.0, slip))),
                ..Chassis::default()
            }),
            ..engine_conditions(2)
        }
    }

    #[test]
    fn starts_at_half_and_is_full_at_twice_the_roads_speed() {
        // Pulling hard without spinning.
        assert_eq!(wheelspin(&accelerating([0.1; 4])), 0.0);
        let start = wheelspin(&accelerating([0.201; 4]));
        assert!((start - 0.5).abs() < 0.01, "{start}");
        let middle = wheelspin(&accelerating([0.6; 4]));
        assert!((middle - 0.75).abs() < 0.01, "{middle}");
        assert_eq!(wheelspin(&accelerating([3.0; 4])), 1.0);
    }

    #[test]
    fn any_one_wheel_on_the_ground_counts() {
        let mut c = accelerating([0.0, 0.0, 3.0, 0.0]);
        assert_eq!(wheelspin(&c), 1.0);
        c.chassis.as_mut().unwrap().wheels[Wheel::RearRight].contact = false;
        assert_eq!(wheelspin(&c), 0.0);
    }

    #[test]
    fn needs_the_throttle_and_a_readable_chassis() {
        let coasting = Conditions {
            throttle: 0.1,
            ..accelerating([3.0; 4])
        };
        let unreadable = Conditions {
            chassis: None,
            ..accelerating([3.0; 4])
        };
        assert_eq!(wheelspin(&coasting), 0.0);
        assert_eq!(wheelspin(&unreadable), 0.0);
    }

    #[test]
    fn works_on_a_motorcycle() {
        let mut c = accelerating([0.0, 3.0, 0.0, 0.0]);
        c.chassis.as_mut().unwrap().layout = Layout::Motorcycle;
        assert_eq!(wheelspin(&c), 1.0);
    }
}
