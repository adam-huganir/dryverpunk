//! Base effects by speed: the strengths of the wheel firmware's spring, damper and friction
//! (set each device tick), and of the device stage's high-speed centering and damper
//! (`docs/tasks/08-ffb/08.2-centering.md`, `08.3-damping-friction.md`).

use super::by_speed;

/// Device effect strengths (0..1 of the device maximum) parked → moving, and the speeds
/// (m/s) over which they blend.
const SPRING: (f32, f32) = (0.0, 0.35);
const SPRING_SPEEDS: (f32, f32) = (1.0, 8.0);
/// Spring taken away at speed, handing the weight over to aligning torque (which changes
/// with grip): 0.35 at 10 m/s down to 0.15 at 20 m/s.
const SPRING_HANDOVER: (f32, f32) = (0.0, 0.2);
const SPRING_HANDOVER_SPEEDS: (f32, f32) = (10.0, 20.0);
const FRICTION: (f32, f32) = (0.35, 0.05);
const FRICTION_SPEEDS: (f32, f32) = (0.0, 5.0);
const DAMPER: (f32, f32) = (0.25, 0.12);
const DAMPER_SPEEDS: (f32, f32) = (0.0, 10.0);
/// Extra damping added at high speed. The aligning torque follows the car's lateral
/// acceleration, which lags the wheel by about 100 ms, so it acts as a late spring that
/// feeds a 1.4 Hz wheel oscillation at 30+ m/s; damping on the wheel itself has no lag and
/// cancels that.
const DAMPER_HIGH_SPEED: (f32, f32) = (0.0, 0.2);
const DAMPER_HIGH_SPEEDS: (f32, f32) = (15.0, 35.0);
/// Spring left while in the air (fraction).
const AIR_SPRING: f32 = 0.3;

/// High-speed centering: the pull at saturation, at full strength (setting `ffb.centering`
/// 1, mass weight 1, no grip in use).
pub(super) const CENTER_FORCE: f32 = 0.3;
/// Speeds over which the centering and the high-speed damper fade in (m/s): the same as the
/// spring handover.
const CENTER_SPEEDS: (f32, f32) = (10.0, 20.0);
/// High-speed damper: force per rim degree per second at full strength (setting
/// `ffb.centering_damper` 1, mass weight 1), about 0.4 of critical damping for the centering
/// on the G923's rim (estimated inertia).
const SPEED_DAMPER: f32 = 0.0009;

/// The firmware spring at `speed`, less in the air.
pub(super) fn spring(speed: f32, in_air: bool) -> f32 {
    (by_speed(speed, SPRING, SPRING_SPEEDS)
        - by_speed(speed, SPRING_HANDOVER, SPRING_HANDOVER_SPEEDS))
        * if in_air { AIR_SPRING } else { 1.0 }
}

/// A motorcycle's centering grows with speed and isn't handed over (no aligning torque on a
/// motorcycle): this much more spring between these speeds (m/s).
const BIKE_SPRING_FAST: (f32, f32) = (0.0, 0.15);
const BIKE_SPRING_FAST_SPEEDS: (f32, f32) = (10.0, 30.0);

/// The firmware spring on a motorcycle at `speed`: the bars center harder the faster it
/// goes, and go light with the front wheel off the ground.
pub(super) fn bike_spring(speed: f32, front_off: bool) -> f32 {
    (by_speed(speed, SPRING, SPRING_SPEEDS)
        + by_speed(speed, BIKE_SPRING_FAST, BIKE_SPRING_FAST_SPEEDS))
        * if front_off { AIR_SPRING } else { 1.0 }
}

/// The firmware damper at `speed`, with the high-speed part. `parking` (setting
/// `ffb.parking_weight`) scales the parked strength; the moving one is unchanged.
pub(super) fn damper(speed: f32, parking: f32) -> f32 {
    by_speed(speed, (DAMPER.0 * parking, DAMPER.1), DAMPER_SPEEDS)
        + by_speed(speed, DAMPER_HIGH_SPEED, DAMPER_HIGH_SPEEDS)
}

/// The firmware friction at `speed`, its parked strength scaled by `parking`.
pub(super) fn friction(speed: f32, parking: f32) -> f32 {
    by_speed(speed, (FRICTION.0 * parking, FRICTION.1), FRICTION_SPEEDS)
}

/// The high-speed centering's pull at saturation; forward only.
pub(super) fn center_pull(speed: f32) -> f32 {
    CENTER_FORCE * by_speed(speed.max(0.0), (0.0, 1.0), CENTER_SPEEDS)
}

/// The high-speed damper, force per rim degree per second; forward only.
pub(super) fn rim_damping(speed: f32) -> f32 {
    SPEED_DAMPER * by_speed(speed.max(0.0), (0.0, 1.0), CENTER_SPEEDS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parking_weight_scales_the_parked_strength_only() {
        assert_eq!(friction(0.0, 1.0), FRICTION.0);
        assert!((friction(0.0, 2.0) - 2.0 * FRICTION.0).abs() < 1e-6);
        assert_eq!(friction(0.0, 0.0), 0.0);
        assert!((friction(10.0, 2.0) - FRICTION.1).abs() < 1e-6);
        assert!((damper(0.0, 2.0) - 2.0 * DAMPER.0).abs() < 1e-6);
        assert!((damper(10.0, 2.0) - DAMPER.1).abs() < 1e-6);
    }
}
