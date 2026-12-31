//! Flat tires: a wobble once per turn of the wheel, and a pull toward a flat front one.

use std::f32::consts::TAU;

use dryverpunk_logic::car::{Chassis, Wheel};

use super::by_speed;
use super::types::Conditions;

/// The wobble's force each way, for a front and a rear flat.
const FRONT_WOBBLE: f32 = 0.12;
const REAR_WOBBLE: f32 = 0.06;
/// The fastest wheel speed the wobble follows, 12 turns a second.
const MAX_WOBBLE_RAD_S: f32 = 75.0;
/// The pull toward a flat front tire at `SIZE_SPEEDS.1`.
const PULL: f32 = 0.08;
/// Above that speed the pull grows, up to this many times at the second speed (m/s).
const FAST_PULL: f32 = 2.5;
const FAST_PULL_SPEEDS: (f32, f32) = (10.0, 55.0);
/// A full brake pedal makes the pull this many times stronger.
const BRAKING_PULL: f32 = 2.0;
const MAX_PULL: f32 = 0.3;
/// Both forces grow from this share to all of it over these speeds (m/s); none under the first.
const SLOW_SHARE: f32 = 0.3;
const SIZE_SPEEDS: (f32, f32) = (1.0, 10.0);

/// Forces this frame, right positive.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct FlatTireFeel {
    pub wobble: f32,
    pub pull: f32,
}

/// How far each end's flat wheel has turned, rad.
#[derive(Default)]
pub(super) struct FlatTire {
    front_turned: f32,
    rear_turned: f32,
}

impl FlatTire {
    pub(super) fn update(&mut self, c: &Conditions, dt: f32) -> FlatTireFeel {
        let Some(chassis) = c.chassis.filter(|_| c.speed.abs() >= SIZE_SPEEDS.0) else {
            return FlatTireFeel::default();
        };
        let size = by_speed(c.speed, (SLOW_SHARE, 1.0), SIZE_SPEEDS);
        let flat = |wheel: &Wheel| c.is_flat(*wheel) && chassis.wheels[*wheel].contact;
        let (front, rear): (Vec<Wheel>, Vec<Wheel>) = chassis
            .layout
            .wheels()
            .iter()
            .filter(|wheel| flat(wheel))
            .partition(|wheel| chassis.layout.front().contains(wheel));

        let wobble = FRONT_WOBBLE * wobble(&mut self.front_turned, &chassis, &front, dt)
            + REAR_WOBBLE * wobble(&mut self.rear_turned, &chassis, &rear, dt);
        FlatTireFeel {
            wobble: size * wobble,
            pull: side(&front) * (size * pull(c.speed, c.brake)).min(MAX_PULL),
        }
    }
}

/// The lump's push, -1..1, from the fastest of the `flat` wheels at one end.
fn wobble(turned: &mut f32, chassis: &Chassis, flat: &[Wheel], dt: f32) -> f32 {
    let wheel_speed = flat
        .iter()
        .map(|&wheel| chassis.wheels[wheel].angular_velocity_rad_s.abs())
        .filter(|speed| speed.is_finite())
        .reduce(f32::max);
    let Some(wheel_speed) = wheel_speed else {
        *turned = 0.0;
        return 0.0;
    };
    *turned = (*turned + wheel_speed.min(MAX_WOBBLE_RAD_S) * dt) % TAU;
    turned.sin()
}

fn pull(speed: f32, brake: f32) -> f32 {
    let braking = 1.0 + (BRAKING_PULL - 1.0) * brake.clamp(0.0, 1.0);
    PULL * by_speed(speed, (1.0, FAST_PULL), FAST_PULL_SPEEDS) * braking
}

/// The side the flat front tires are on: 1 right, -1 left, 0 for none or both.
fn side(front: &[Wheel]) -> f32 {
    match front {
        [Wheel::FrontRight] => 1.0,
        [Wheel::FrontLeft] => -1.0,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::super::rolling_wheel;
    use super::super::tests::engine_conditions;
    use super::*;
    use dryverpunk_logic::car::PerWheel;

    const DT: f32 = 0.004;

    fn driving(speed: f32, flat: &[Wheel]) -> Conditions {
        Conditions {
            speed,
            flat_tires: flat.iter().map(|wheel| 1 << wheel.index()).sum(),
            chassis: Some(Chassis {
                wheels: PerWheel([rolling_wheel(speed, 0.0); 4]),
                ..Chassis::default()
            }),
            ..engine_conditions(2)
        }
    }

    fn pull_of(c: &Conditions) -> f32 {
        FlatTire::default().update(c, DT).pull
    }

    /// The wobble over a second: its peak and how often it starts a new swing right.
    fn one_second(c: &Conditions) -> (f32, usize) {
        let mut tire = FlatTire::default();
        let wobble: Vec<f32> = (0..250).map(|_| tire.update(c, DT).wobble).collect();
        let peak = wobble.iter().copied().fold(0.0, f32::max);
        let swings = wobble
            .windows(2)
            .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
            .count();
        (peak, swings)
    }

    #[test]
    fn wobbles_once_per_turn_of_the_wheel() {
        let c = driving(15.0, &[Wheel::FrontLeft]);
        let turns = c.chassis.unwrap().wheels[Wheel::FrontLeft].angular_velocity_rad_s / TAU;
        let (peak, swings) = one_second(&c);
        assert!((peak - FRONT_WOBBLE).abs() < 0.002, "{peak}");
        assert!((swings as f32 - turns).abs() <= 1.0, "{swings} for {turns}");
        // It stops getting faster at 12 turns a second.
        let (_, swings) = one_second(&driving(60.0, &[Wheel::FrontLeft]));
        assert!((11..=12).contains(&swings), "{swings}");
    }

    #[test]
    fn a_rear_flat_wobbles_at_half_the_strength_without_a_pull() {
        let rear = driving(15.0, &[Wheel::RearRight]);
        let (front_peak, front_swings) = one_second(&driving(15.0, &[Wheel::FrontLeft]));
        let (rear_peak, rear_swings) = one_second(&rear);
        assert!((rear_peak - 0.5 * front_peak).abs() < 0.001);
        assert_eq!(rear_swings, front_swings);
        assert_eq!(pull_of(&rear), 0.0);
    }

    #[test]
    fn pulls_toward_the_flat_front_tire() {
        let right = pull_of(&driving(10.0, &[Wheel::FrontRight]));
        assert!((right - PULL).abs() < 1e-6, "{right}");
        assert_eq!(pull_of(&driving(10.0, &[Wheel::FrontLeft])), -right);
        let both = driving(10.0, &[Wheel::FrontLeft, Wheel::FrontRight]);
        assert_eq!(pull_of(&both), 0.0);
    }

    #[test]
    fn the_pull_grows_with_speed_and_the_brake() {
        let at = |speed, brake| {
            pull_of(&Conditions {
                brake,
                ..driving(speed, &[Wheel::FrontRight])
            })
        };
        assert!(at(3.0, 0.0) < at(10.0, 0.0) && at(10.0, 0.0) < at(30.0, 0.0));
        assert!((at(20.0, 1.0) - 2.0 * at(20.0, 0.0)).abs() < 1e-6);
        assert_eq!(at(55.0, 1.0), MAX_PULL);
    }

    #[test]
    fn nothing_stopped_in_the_air_or_with_good_tires() {
        let mut in_the_air = driving(15.0, &[Wheel::FrontRight]);
        in_the_air.chassis.as_mut().unwrap().wheels[Wheel::FrontRight].contact = false;
        for c in [
            in_the_air,
            driving(0.5, &[Wheel::FrontRight]),
            driving(15.0, &[]),
        ] {
            let mut tire = FlatTire::default();
            tire.update(&c, DT);
            assert_eq!(tire.update(&c, DT), FlatTireFeel::default());
        }
    }
}
