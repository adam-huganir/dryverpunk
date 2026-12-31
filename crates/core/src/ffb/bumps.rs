//! Bumps in the road (a curb, a pothole, a joint): a thump, stronger for a harder one.

use dryverpunk_logic::car::{PerWheel, WheelState};

use super::by_speed;
use super::types::Conditions;

/// A wheel's damper force is taken against its average over this time (s): short enough to
/// leave out the weight shifting under the brake.
const FORCE_AVERAGE_S: f32 = 0.05;
/// How far the force (N) is from its average where a bump starts, and at a clear bump.
const FORCE_BUMP_N: (f32, f32) = (2000.0, 8000.0);
/// The same for the front suspension's speed (m/s).
const SUSPENSION_BUMP_M_S: (f32, f32) = (0.15, 1.5);
/// The suspension's speed on the way out counts this much.
const REBOUND_SHARE: f32 = 0.5;
/// A clear bump is level 1; harder ones are held at this level.
const MAX_LEVEL: f32 = 6.0;
/// A bump dies away over this time (s), and ends at this level.
const DECAY_S: f32 = 0.15;
const MIN_LEVEL: f32 = 0.1;
/// Bumps fade in over these speeds (m/s): a curb at walking pace is felt, a parked car's
/// stray readings aren't.
const FADE_IN_SPEEDS: (f32, f32) = (0.3, 1.5);
/// The thump at a clear bump, and what harder ones rise toward.
const CLEAR_BUMP_VIB: f32 = 0.2;
const MAX_BUMP_VIB: f32 = 0.4;
/// The frame times (s) a suspension speed can be taken over.
const USABLE_DT: std::ops::Range<f32> = 0.001..0.1;

/// One wheel's last readings, `None` until it has one.
#[derive(Clone, Copy, Default)]
struct WheelTrack {
    average_force_n: Option<f32>,
    /// It was off the ground and hasn't come down as hard as it stood before.
    lifted: bool,
    compression_m: Option<f32>,
}

#[derive(Default)]
pub(super) struct Bumps {
    tracks: PerWheel<WheelTrack>,
    level: f32,
}

impl Bumps {
    /// The thump's strength.
    pub(super) fn update(&mut self, c: &Conditions, dt: f32) -> f32 {
        let Some(chassis) = c.chassis else {
            *self = Self::default();
            return 0.0;
        };
        if chassis.airborne() {
            // Landing with every wheel is the landing thump's. The bump that threw the car up
            // still dies away.
            self.tracks = PerWheel::default();
        }
        let mut bump = 0.0_f32;
        for (wheel, state) in chassis.each().filter(|_| !chassis.airborne()) {
            let track = &mut self.tracks[wheel];
            bump = bump.max(level(track.force_jump(state, dt), FORCE_BUMP_N));
            if chassis.layout.front().contains(&wheel) {
                bump = bump.max(level(
                    track.suspension_speed(state, dt),
                    SUSPENSION_BUMP_M_S,
                ));
            }
        }
        self.level = bump.max(self.level * (-dt / DECAY_S).exp());
        if self.level < MIN_LEVEL {
            self.level = 0.0;
        }
        thump(self.level) * by_speed(c.speed, (0.0, 1.0), FADE_IN_SPEEDS)
    }
}

impl WheelTrack {
    /// How far the damper force is from its average, N. A lifted wheel keeps its average, so
    /// only coming down harder than it stood before is a bump.
    fn force_jump(&mut self, wheel: &WheelState, dt: f32) -> f32 {
        let force_n = wheel.damper_force_n;
        if !force_n.is_finite() || dt >= USABLE_DT.end {
            self.average_force_n = None;
            self.lifted = false;
        }
        if !force_n.is_finite() {
            return 0.0;
        }
        if !wheel.contact {
            self.lifted = true;
            return 0.0;
        }
        let average_n = self.average_force_n.get_or_insert(force_n);
        let jump_n = force_n - *average_n;
        *average_n += jump_n * dt / (FORCE_AVERAGE_S + dt);
        self.lifted &= jump_n < 0.0;
        if self.lifted { 0.0 } else { jump_n.abs() }
    }

    /// How fast the suspension moves, m/s, less on the way out.
    fn suspension_speed(&mut self, wheel: &WheelState, dt: f32) -> f32 {
        let compression_m = wheel.spring_compression_m;
        let last_m = self.compression_m.replace(compression_m);
        let Some(last_m) = last_m.filter(|_| USABLE_DT.contains(&dt)) else {
            return 0.0;
        };
        let inward_m_s = (compression_m - last_m) / dt;
        if inward_m_s < 0.0 {
            -inward_m_s * REBOUND_SHARE
        } else {
            inward_m_s
        }
    }
}

/// 0 where a bump starts, 1 at a clear one.
fn level(reading: f32, (start, clear): (f32, f32)) -> f32 {
    ((reading - start) / (clear - start)).clamp(0.0, MAX_LEVEL)
}

/// In proportion up to a clear bump, then toward the maximum without reaching it.
fn thump(level: f32) -> f32 {
    if level <= 1.0 {
        CLEAR_BUMP_VIB * level
    } else {
        MAX_BUMP_VIB - (MAX_BUMP_VIB - CLEAR_BUMP_VIB) * (1.0 - level).exp()
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_chassis;
    use super::super::tests::engine_conditions;
    use super::*;
    use dryverpunk_logic::car::{Chassis, Layout, Wheel};

    const DT: f32 = 0.016;
    const REST_N: f32 = 5_000.0;

    fn on(chassis: Chassis) -> Conditions {
        Conditions {
            chassis: Some(chassis),
            ..engine_conditions(2)
        }
    }

    /// Driving with one wheel's damper at `force_n` and the others at rest.
    fn force(wheel: Wheel, force_n: f32) -> Conditions {
        let mut chassis = test_chassis([REST_N; 2], true);
        for rear in [Wheel::RearLeft, Wheel::RearRight] {
            chassis.wheels[rear].damper_force_n = REST_N;
        }
        chassis.wheels[wheel].damper_force_n = force_n;
        on(chassis)
    }

    /// Driving with the front left suspension pressed in by `compression_m`.
    fn compression(compression_m: f32) -> Conditions {
        let mut chassis = test_chassis([REST_N; 2], true);
        chassis.wheels[Wheel::FrontLeft].spring_compression_m = compression_m;
        on(chassis)
    }

    /// The thump at the second of two readings.
    fn thump_after(before: &Conditions, after: &Conditions) -> f32 {
        let mut bumps = Bumps::default();
        assert_eq!(bumps.update(before, DT), 0.0);
        bumps.update(after, DT)
    }

    #[test]
    fn a_harder_bump_is_stronger_up_to_the_maximum() {
        let rest = force(Wheel::FrontLeft, REST_N);
        let by = |jump_n| thump_after(&rest, &force(Wheel::FrontLeft, REST_N + jump_n));
        assert_eq!(by(1_000.0), 0.0);
        assert!((by(5_000.0) - 0.5 * CLEAR_BUMP_VIB).abs() < 1e-5);
        assert!((by(8_000.0) - CLEAR_BUMP_VIB).abs() < 1e-5);
        assert!(by(20_000.0) > by(8_000.0) && by(35_000.0) > by(20_000.0));
        assert!(by(1e6) <= MAX_BUMP_VIB);
    }

    #[test]
    fn a_steady_load_is_no_bump() {
        let mut bumps = Bumps::default();
        for _ in 0..200 {
            assert_eq!(bumps.update(&force(Wheel::FrontLeft, 20_000.0), DT), 0.0);
        }
    }

    #[test]
    fn a_rear_wheel_counts_as_much_as_a_front_one() {
        let rest = force(Wheel::RearRight, REST_N);
        let rear = thump_after(&rest, &force(Wheel::RearRight, 15_000.0));
        let front = thump_after(&rest, &force(Wheel::FrontLeft, 15_000.0));
        assert!(rear > 0.0);
        assert_eq!(rear, front);
    }

    #[test]
    fn works_on_a_motorcycle() {
        let bike = |rear_n| {
            on(Chassis {
                layout: Layout::Motorcycle,
                ..test_chassis([REST_N, rear_n], true)
            })
        };
        assert!(thump_after(&bike(REST_N), &bike(15_000.0)) > 0.0);
    }

    #[test]
    fn the_front_suspension_moving_fast_is_a_bump() {
        // 6 cm/s, the body settling.
        assert_eq!(thump_after(&compression(0.1), &compression(0.101)), 0.0);
        // 1.9 m/s in, and the same out.
        let pressed_in = thump_after(&compression(0.1), &compression(0.13));
        let let_out = thump_after(&compression(0.13), &compression(0.1));
        assert!(pressed_in > CLEAR_BUMP_VIB, "{pressed_in}");
        assert!(let_out > 0.0 && let_out < pressed_in, "{let_out}");
    }

    #[test]
    fn dies_away_and_ends() {
        let hit = force(Wheel::FrontLeft, 15_000.0);
        let mut bumps = Bumps::default();
        bumps.update(&force(Wheel::FrontLeft, REST_N), DT);
        let peak = bumps.update(&hit, DT);
        let next = bumps.update(&hit, DT);
        assert!(next < peak && next > 0.5 * peak, "{peak} {next}");
        for _ in 0..60 {
            bumps.update(&hit, DT);
        }
        assert_eq!(bumps.update(&hit, DT), 0.0);
    }

    #[test]
    fn felt_at_walking_pace_but_not_parked() {
        let at = |speed| {
            let with_speed = |c| Conditions { speed, ..c };
            thump_after(
                &with_speed(force(Wheel::FrontLeft, REST_N)),
                &with_speed(force(Wheel::FrontLeft, 15_000.0)),
            )
        };
        assert!(at(1.5) > CLEAR_BUMP_VIB);
        assert_eq!(at(0.0), 0.0);
    }

    #[test]
    fn a_lifted_wheel_only_bumps_if_it_comes_down_harder() {
        let mut lifted = force(Wheel::FrontLeft, 0.0);
        lifted.chassis.as_mut().unwrap().wheels[Wheel::FrontLeft].contact = false;
        let mut bumps = Bumps::default();
        bumps.update(&force(Wheel::FrontLeft, REST_N), DT);
        for _ in 0..10 {
            assert_eq!(bumps.update(&lifted, DT), 0.0);
        }
        assert_eq!(bumps.update(&force(Wheel::FrontLeft, REST_N), DT), 0.0);
        // Touching down softly.
        bumps.update(&lifted, DT);
        assert_eq!(bumps.update(&force(Wheel::FrontLeft, 500.0), DT), 0.0);
        bumps.update(&lifted, DT);
        assert!(bumps.update(&force(Wheel::FrontLeft, 16_000.0), DT) > 0.0);
    }

    #[test]
    fn a_bump_that_throws_the_car_up_still_dies_away() {
        let mut bumps = Bumps::default();
        bumps.update(&force(Wheel::FrontLeft, REST_N), DT);
        let hit = bumps.update(&force(Wheel::FrontLeft, 15_000.0), DT);
        let in_the_air = on(test_chassis([0.0; 2], false));
        let next = bumps.update(&in_the_air, DT);
        assert!(next < hit && next > 0.5 * hit, "{hit} {next}");
        for _ in 0..60 {
            bumps.update(&in_the_air, DT);
        }
        assert_eq!(bumps.update(&in_the_air, DT), 0.0);
    }

    #[test]
    fn landing_with_every_wheel_is_no_bump() {
        let in_the_air = on(test_chassis([0.0; 2], false));
        assert_eq!(
            thump_after(&in_the_air, &force(Wheel::FrontLeft, 15_000.0)),
            0.0
        );
    }

    #[test]
    fn a_long_frame_or_a_bad_reading_is_no_bump() {
        let mut bumps = Bumps::default();
        bumps.update(&force(Wheel::FrontLeft, REST_N), DT);
        assert_eq!(bumps.update(&force(Wheel::FrontLeft, 15_000.0), 0.35), 0.0);
        assert_eq!(bumps.update(&force(Wheel::FrontLeft, f32::NAN), DT), 0.0);
        let no_chassis = Conditions {
            chassis: None,
            ..engine_conditions(2)
        };
        assert_eq!(bumps.update(&no_chassis, DT), 0.0);
    }
}
