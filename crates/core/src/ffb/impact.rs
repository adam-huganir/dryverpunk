//! Impacts: a jump in world velocity within one tick,
//! or the game's collision force, jolts the wheel toward the side that was hit, with a rattle
//! and a thump. A landing thumps. The strengths here are before the master gain (0.8 by
//! default).

use super::vibration::CUE_FLOOR;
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
/// Largest jolt (force; kept well below full scale for thumbs), and
/// its decay time constant, s.
const IMPACT_GAIN: f32 = 0.75;
const IMPACT_TAU: f32 = 0.08;
/// A hit's strength at `IMPACT_DV_FULL`, and what a harder one adds, all of it at
/// `IMPACT_DV_BIG`.
const HIT_GAIN: f32 = 0.45;
const HIT_BIG: f32 = 0.3;
const IMPACT_DV_BIG: f32 = 20.0;
/// How a hit's strength is shared between the rattle and the thump, and their decay time
/// constants (s).
const RATTLE_SHARE: f32 = 0.55;
const RATTLE_TAU: f32 = 0.26;
const HIT_THUMP_TAU: f32 = 0.35;
pub(super) const RATTLE_HZ: f32 = 12.0;
/// The rattle ends below this. No other vibration plays until then, so the hit has the whole
/// motor.
const RATTLE_END: f32 = 0.03;
/// The landing thump: strength, what a harder one adds (all of it at `LANDING_VZ_BIG`), and
/// its decay time constant (s).
const LANDING_GAIN: f32 = 0.5;
const LANDING_BIG: f32 = 0.375;
const LANDING_TAU: f32 = 0.12;
/// Share of `HIT_GAIN` any hit gets, so a hit just over `IMPACT_DV_MIN` (a pole at walking
/// pace) is still felt; the strength fills the rest.
const HIT_FLOOR: f32 = 0.5;
/// Every thump's frequency: a hit's, a landing's and a bump's.
pub(super) const THUMP_HZ: f32 = 6.0;
/// The car's up axis points up by less than this (1 level, 0 on its side) when it has rolled
/// over. It then has no wheel on the ground, but it isn't in the air.
const ROLLED_OVER_UP: f32 = 0.5;
/// Landing: least time in the air (s), and the downward speed (m/s) for a full thump.
const AIR_TIME_MIN: f32 = 0.15;
const LANDING_VZ_FULL: f32 = 6.0;
const LANDING_VZ_BIG: f32 = 14.0;

/// The decaying jolt, rattle and thumps, with the last world velocity and the time in the air (s).
#[derive(Default)]
pub(super) struct Impacts {
    last_velocity: Option<[f32; 3]>,
    pub(super) jolt: f32,
    pub(super) rattle: f32,
    hit_thump: f32,
    landing_thump: f32,
    air_time: f32,
}

impl Impacts {
    /// Detect hits and landings from the car's world velocity and collision force and update
    /// the decaying jolt, rattle and thumps. Runs whether or not the gate is open, so a hit just before it opens doesn't
    /// replay.
    pub(super) fn update(&mut self, motion: Option<Motion>, in_air: bool, dt: f32) {
        let Some(m) = motion else {
            *self = Impacts::default();
            return;
        };
        self.jolt *= (-dt / IMPACT_TAU).exp();
        self.rattle = decayed(self.rattle, dt, RATTLE_TAU, RATTLE_END);
        self.hit_thump = decayed(self.hit_thump, dt, HIT_THUMP_TAU, CUE_FLOOR);
        self.landing_thump = decayed(self.landing_thump, dt, LANDING_TAU, CUE_FLOOR);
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
                let jolt = -side.signum() * IMPACT_GAIN * (side.abs() / IMPACT_DV_FULL).min(1.0);
                if jolt.abs() > self.jolt.abs() {
                    self.jolt = jolt;
                }
                let share = if size > IMPACT_DV_MIN {
                    let strength =
                        ((size - IMPACT_DV_MIN) / (IMPACT_DV_FULL - IMPACT_DV_MIN)).clamp(0.0, 1.0);
                    HIT_FLOOR + (1.0 - HIT_FLOOR) * strength
                } else {
                    HIT_FLOOR * (TOUCH_FLOOR + (1.0 - TOUCH_FLOOR) * size / IMPACT_DV_MIN)
                };
                let hit = HIT_GAIN * share + HIT_BIG * extra(size, (IMPACT_DV_FULL, IMPACT_DV_BIG));
                self.rattle = self.rattle.max(RATTLE_SHARE * hit);
                self.hit_thump = self.hit_thump.max((1.0 - RATTLE_SHARE) * hit);
            }
            if in_air {
                self.air_time += dt;
            } else {
                if self.air_time > AIR_TIME_MIN {
                    // Landing: the downward speed just before touching down.
                    let thump = LANDING_GAIN * (-lz / LANDING_VZ_FULL).clamp(0.0, 1.0)
                        + LANDING_BIG * extra(-lz, (LANDING_VZ_FULL, LANDING_VZ_BIG));
                    self.landing_thump = self.landing_thump.max(thump);
                }
                self.air_time = 0.0;
            }
        }
        self.last_velocity = Some([vx, vy, vz]);
    }

    /// The thump of a hit or a landing.
    pub(super) fn thump(&self) -> f32 {
        self.hit_thump.max(self.landing_thump)
    }
}

/// `level` after `dt`, 0 once it is below `end`.
fn decayed(level: f32, dt: f32, time_constant_s: f32, end: f32) -> f32 {
    let level = level * (-dt / time_constant_s).exp();
    if level < end { 0.0 } else { level }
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

    /// A hit's strength, from its two parts.
    fn strength(impacts: &Impacts) -> f32 {
        impacts.rattle + impacts.hit_thump
    }

    #[test]
    fn the_rattle_ends_before_the_thump() {
        let mut impacts = Impacts::default();
        impacts.update(moving(25.0), false, 0.016);
        impacts.update(moving(0.0), false, 0.016);
        assert!(impacts.rattle > impacts.thump());
        for _ in 0..50 {
            impacts.update(moving(0.0), false, 0.016);
        }
        assert!(impacts.rattle == 0.0 && impacts.thump() > 0.0);
    }

    #[test]
    fn a_hit_just_over_the_threshold_is_still_felt() {
        let mut impacts = Impacts::default();
        impacts.update(moving(1.7), false, 0.016);
        // A pole at walking pace: 1.7 to 0.6 m/s in one tick.
        impacts.update(moving(0.6), false, 0.016);
        assert!(
            strength(&impacts) >= HIT_GAIN * HIT_FLOOR,
            "{}",
            strength(&impacts)
        );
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
        let mut impacts = Impacts::default();
        impacts.update(on_the_roof(10.0), true, 0.016);
        impacts.update(on_the_roof(6.0), true, 0.016);
        assert!(impacts.thump() > 0.0 && impacts.rattle > 0.0);
    }

    #[test]
    fn hard_braking_is_no_hit() {
        let mut impacts = Impacts::default();
        impacts.update(moving(10.0), false, 0.016);
        // About 1 g.
        impacts.update(moving(9.85), false, 0.016);
        assert_eq!((impacts.thump(), impacts.rattle), (0.0, 0.0));
    }

    #[test]
    fn a_harder_hit_is_stronger_up_to_the_maximum() {
        let stopped_from = |speed| {
            let mut impacts = Impacts::default();
            impacts.update(moving(speed), false, 0.016);
            impacts.update(moving(0.0), false, 0.016);
            strength(&impacts)
        };
        assert!(stopped_from(3.0) < HIT_GAIN);
        assert!((stopped_from(IMPACT_DV_FULL) - HIT_GAIN).abs() < 1e-6);
        // Halfway from full to big.
        let halfway = stopped_from(13.0);
        assert!(
            (halfway - (HIT_GAIN + 0.5 * HIT_BIG)).abs() < 1e-6,
            "{halfway}"
        );
        let hardest = stopped_from(IMPACT_DV_BIG);
        assert!((hardest - (HIT_GAIN + HIT_BIG)).abs() < 1e-6, "{hardest}");
        assert_eq!(stopped_from(40.0), hardest);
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
                impacts.update(falling, true, 0.016);
            }
            assert_eq!(impacts.thump(), 0.0);
            impacts.update(moving(0.0), false, 0.016);
            impacts.thump()
        };
        assert!((landed_at(3.0) - 0.5 * LANDING_GAIN).abs() < 1e-6);
        assert!((landed_at(LANDING_VZ_FULL) - LANDING_GAIN).abs() < 1e-6);
        assert!(landed_at(10.0) > LANDING_GAIN);
        let hardest = landed_at(LANDING_VZ_BIG);
        assert!(
            (hardest - (LANDING_GAIN + LANDING_BIG)).abs() < 1e-6,
            "{hardest}"
        );
        assert_eq!(landed_at(30.0), hardest);
    }

    #[test]
    fn a_light_touch_gives_a_light_thump_and_a_sideways_jolt() {
        let mut impacts = Impacts::default();
        impacts.update(moving(0.5), false, 0.016);
        // Too slow to pass the velocity threshold, but the game reports a collision pushing
        // the car left (hit on its right, facing +x: right is -y).
        impacts.update(touching(0.4, [-0.1, 0.4, 0.0]), false, 0.016);
        let floor = HIT_GAIN * HIT_FLOOR;
        assert!(
            strength(&impacts) > TOUCH_FLOOR * floor && strength(&impacts) < floor,
            "{}",
            strength(&impacts)
        );
        assert!(impacts.jolt > 0.0, "{}", impacts.jolt);
    }

    #[test]
    fn tiny_collision_forces_and_ones_in_the_air_are_ignored() {
        let mut impacts = Impacts::default();
        impacts.update(moving(5.0), false, 0.016);
        impacts.update(touching(5.0, [0.05, 0.0, 0.0]), false, 0.016);
        impacts.update(touching(5.0, [2.0, 0.0, 0.0]), true, 0.016);
        assert_eq!((impacts.thump(), impacts.jolt), (0.0, 0.0));
    }
}
