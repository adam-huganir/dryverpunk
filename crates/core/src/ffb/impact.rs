//! Impacts: a jump in world velocity within one tick, or the game's collision force, jolts the
//! wheel toward the side that was hit, and rattles and thumps it. A landing thumps.

use dryverpunk_logic::car::{Motion, Vec3};

/// World-velocity change in one tick (m/s) that counts as a hit (well above normal driving),
/// and the change for full strength.
const IMPACT_DV_MIN: f32 = 1.0;
const IMPACT_DV_FULL: f32 = 6.0;
/// Longest tick (s) checked for hits: the thresholds are per tick, so over a frame hitch
/// ordinary cornering or braking would pass them (1 g over 120 ms is 1.2 m/s).
const IMPACT_DT_MAX: f32 = 0.05;
/// The game's collision force (`GetCollisionForce`, about the velocity change it causes, m/s)
/// that counts as a touch: it is only non-zero in collisions, so touches too light to pass
/// `IMPACT_DV_MIN` (a pole at walking pace) still give a thump, from `TOUCH_FLOOR` of the hit
/// floor up to all of it.
const COLLISION_MIN: f32 = 0.1;
const TOUCH_FLOOR: f32 = 0.5;
/// Of the hardest hit, what one at `IMPACT_DV_FULL` gives. Harder ones add the rest, all of it
/// at `IMPACT_DV_BIG`.
const FULL_HIT: f32 = 0.6;
const IMPACT_DV_BIG: f32 = 20.0;
/// The same for a landing, at `LANDING_VZ_FULL` and `LANDING_VZ_BIG`.
const FULL_LANDING: f32 = 0.57;
/// Share of `FULL_HIT` any hit gets, so a hit just over `IMPACT_DV_MIN` (a pole at walking
/// pace) is still felt; the strength fills the rest.
const HIT_FLOOR: f32 = 0.5;
/// The car's up axis points up by less than this (1 level, 0 on its side) when it has rolled
/// over. It then has no wheel on the ground, but it isn't in the air.
const ROLLED_OVER_UP: f32 = 0.5;
/// Landing: least time in the air (s), and the downward speed (m/s) for a full thump.
const AIR_TIME_MIN: f32 = 0.15;
const LANDING_VZ_FULL: f32 = 6.0;
const LANDING_VZ_BIG: f32 = 14.0;

/// The last world velocity and the time in the air (s).
#[derive(Default)]
pub(super) struct Impacts {
    last_velocity: Option<[f32; 3]>,
    air_time: f32,
}

/// This frame's, each 0 to 1 of the hardest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Impact {
    /// Right positive.
    pub jolt: f32,
    pub crash: f32,
    pub landing: f32,
}

impl Impacts {
    /// Hits and landings, from the car's world velocity and collision force. One crash can be a
    /// hit in several frames.
    pub(super) fn update(&mut self, motion: Option<Motion>, in_air: bool, dt: f32) -> Impact {
        let Some(m) = motion else {
            *self = Self::default();
            return Impact::default();
        };
        let mut impact = Impact::default();
        let [vx, vy, vz]: [f32; 3] = m.world_velocity_m_s.into();
        if let Some([lx, ly, lz]) = self.last_velocity {
            let (dx, dy) = (vx - lx, vy - ly);
            let [fx, fy] = m.flat_forward;
            // Toward the car's right.
            let rightward = |x: f32, y: f32| x * fy - y * fx;
            let Vec3 { x: cx, y: cy, .. } = m.collision_force;
            let jump = if dt <= IMPACT_DT_MAX {
                dx.hypot(dy)
            } else {
                0.0
            };
            let touch = cx.hypot(cy);
            let jump_hit = jump > IMPACT_DV_MIN;
            let rolled_over = m.axes.up.z < ROLLED_OVER_UP;
            if (!in_air || rolled_over) && (jump_hit || touch > COLLISION_MIN) {
                let size = if jump_hit { jump.max(touch) } else { touch };
                // The larger sideways push of the two readings.
                let side = [rightward(dx, dy), rightward(cx, cy)]
                    .into_iter()
                    .zip([jump_hit, touch > COLLISION_MIN])
                    .filter_map(|(side, counts)| counts.then_some(side))
                    .fold(0.0_f32, |a, b| if b.abs() > a.abs() { b } else { a });
                // Pushed left means hit on the right: jolt the wheel right (toward the hit).
                impact.jolt = (-side / IMPACT_DV_FULL).clamp(-1.0, 1.0);
                let share = if size > IMPACT_DV_MIN {
                    let strength =
                        ((size - IMPACT_DV_MIN) / (IMPACT_DV_FULL - IMPACT_DV_MIN)).clamp(0.0, 1.0);
                    HIT_FLOOR + (1.0 - HIT_FLOOR) * strength
                } else {
                    HIT_FLOOR * (TOUCH_FLOOR + (1.0 - TOUCH_FLOOR) * size / IMPACT_DV_MIN)
                };
                impact.crash = FULL_HIT * share
                    + (1.0 - FULL_HIT) * extra(size, (IMPACT_DV_FULL, IMPACT_DV_BIG));
            }
            if in_air {
                self.air_time += dt;
            } else {
                if self.air_time > AIR_TIME_MIN {
                    // Landing: the downward speed just before touching down.
                    impact.landing = FULL_LANDING * (-lz / LANDING_VZ_FULL).clamp(0.0, 1.0)
                        + (1.0 - FULL_LANDING) * extra(-lz, (LANDING_VZ_FULL, LANDING_VZ_BIG));
                }
                self.air_time = 0.0;
            }
        }
        self.last_velocity = Some([vx, vy, vz]);
        impact
    }
}

/// How far past a full hit or landing one is: 0 at `full` (m/s), 1 at `big`.
fn extra(speed: f32, (full, big): (f32, f32)) -> f32 {
    ((speed - full) / (big - full)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dryverpunk_logic::car::Axes;

    fn moving(vx: f32) -> Option<Motion> {
        touching(vx, [0.0; 3])
    }

    fn touching(vx: f32, collision_force: [f32; 3]) -> Option<Motion> {
        Some(Motion {
            forward_speed_m_s: vx,
            world_velocity_m_s: Vec3::new(vx, 0.0, 0.0),
            flat_forward: [1.0, 0.0],
            axes: Axes::flat([1.0, 0.0]),
            collision_force: collision_force.into(),
            ..Motion::default()
        })
    }

    /// The impact at the second of two readings.
    fn impact_after(before: Option<Motion>, after: Option<Motion>, in_air: bool) -> Impact {
        let mut impacts = Impacts::default();
        assert_eq!(impacts.update(before, in_air, 0.016), Impact::default());
        impacts.update(after, in_air, 0.016)
    }

    #[test]
    fn a_hit_just_over_the_threshold_is_still_felt() {
        // A pole at walking pace: 1.7 to 0.6 m/s in one tick.
        let pole = impact_after(moving(1.7), moving(0.6), false);
        assert!(pole.crash >= FULL_HIT * HIT_FLOOR, "{pole:?}");
    }

    #[test]
    fn a_hit_on_the_roof_counts() {
        let on_the_roof = |speed| {
            moving(speed).map(|motion| Motion {
                axes: Axes {
                    up: Vec3::new(0.0, 0.0, -1.0),
                    ..motion.axes
                },
                ..motion
            })
        };
        assert!(impact_after(on_the_roof(10.0), on_the_roof(6.0), true).crash > 0.0);
    }

    #[test]
    fn hard_braking_is_no_hit() {
        // About 1 g.
        let braking = impact_after(moving(10.0), moving(9.85), false);
        assert_eq!(braking, Impact::default());
    }

    #[test]
    fn a_hit_is_over_the_next_frame() {
        let mut impacts = Impacts::default();
        impacts.update(moving(20.0), false, 0.016);
        assert!(impacts.update(moving(0.0), false, 0.016).crash > 0.0);
        let after = impacts.update(moving(0.0), false, 0.016);
        assert_eq!(after, Impact::default());
    }

    #[test]
    fn a_harder_hit_is_stronger_up_to_the_maximum() {
        let stopped_from = |speed| impact_after(moving(speed), moving(0.0), false).crash;
        assert!(stopped_from(3.0) < FULL_HIT);
        assert!((stopped_from(IMPACT_DV_FULL) - FULL_HIT).abs() < 1e-6);
        // Halfway from full to big.
        let halfway = stopped_from(13.0);
        assert!((halfway - (FULL_HIT + 1.0) / 2.0).abs() < 1e-6, "{halfway}");
        assert!((stopped_from(IMPACT_DV_BIG) - 1.0).abs() < 1e-6);
        assert_eq!(stopped_from(40.0), stopped_from(IMPACT_DV_BIG));
    }

    #[test]
    fn a_longer_fall_lands_harder_up_to_the_maximum() {
        let landed_at = |fall_m_s: f32| {
            let falling = moving(0.0).map(|motion| Motion {
                world_velocity_m_s: Vec3::new(0.0, 0.0, -fall_m_s),
                ..motion
            });
            let mut impacts = Impacts::default();
            for _ in 0..20 {
                assert_eq!(impacts.update(falling, true, 0.016), Impact::default());
            }
            impacts.update(moving(0.0), false, 0.016).landing
        };
        assert!((landed_at(3.0) - 0.5 * FULL_LANDING).abs() < 1e-6);
        assert!((landed_at(LANDING_VZ_FULL) - FULL_LANDING).abs() < 1e-6);
        assert!(landed_at(10.0) > FULL_LANDING);
        assert!((landed_at(LANDING_VZ_BIG) - 1.0).abs() < 1e-6);
        assert_eq!(landed_at(30.0), landed_at(LANDING_VZ_BIG));
    }

    #[test]
    fn a_light_touch_gives_a_light_thump_and_a_sideways_jolt() {
        // Too slow to pass the velocity threshold, but the game reports a collision pushing
        // the car left (hit on its right, facing +x: right is -y).
        let touch = impact_after(moving(0.5), touching(0.4, [-0.1, 0.4, 0.0]), false);
        let floor = FULL_HIT * HIT_FLOOR;
        assert!(
            touch.crash > TOUCH_FLOOR * floor && touch.crash < floor,
            "{touch:?}"
        );
        assert!(touch.jolt > 0.0, "{touch:?}");
    }

    #[test]
    fn tiny_collision_forces_and_ones_in_the_air_are_ignored() {
        let tiny = impact_after(moving(5.0), touching(5.0, [0.05, 0.0, 0.0]), false);
        let in_air = impact_after(moving(5.0), touching(5.0, [2.0, 0.0, 0.0]), true);
        assert_eq!((tiny, in_air), (Impact::default(), Impact::default()));
    }
}
