//! Impacts (`docs/tasks/08-ffb/08.6-impacts.md`): a jump in world velocity within one tick,
//! or the game's collision force, jolts the wheel toward the side that was hit, plus a thump
//! on hits and landings.

use super::vibration::CUE_FLOOR;
use crate::car::Motion;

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
/// A hit's sideways share that counts as having a side at all, and as mostly sideways.
const HIT_SIDE_SHARE: f32 = 0.25;
const HIT_SIDEWAYS_SHARE: f32 = 0.7;
/// Largest jolt (force, after the master gain; kept well below full scale for thumbs), and
/// its decay time constant, s.
const IMPACT_GAIN: f32 = 0.6;
const IMPACT_TAU: f32 = 0.08;
/// A crash spread over many ticks (a car plowing into traffic loses 1 m/s per tick, under
/// `IMPACT_DV_MIN`): the velocity against its own `SLOW_TAU` (s) average. `SLOW_DV_MIN` (m/s)
/// is 3 g held for that long, well over braking and cornering.
const SLOW_TAU: f32 = 0.1;
const SLOW_DV_MIN: f32 = 3.0;
/// A hit is one event for the log until this long (s) after its last tick.
const EVENT_GAP: f32 = 0.2;
/// Thump on the vibration effect: strength, frequency, decay time constant (s).
const THUMP_GAIN: f32 = 0.4;
/// Hits over `IMPACT_DV_FULL` add up to this much more, all of it at `IMPACT_DV_BIG` (m/s).
const THUMP_BIG: f32 = 0.3;
const IMPACT_DV_BIG: f32 = 20.0;
/// Share of `THUMP_GAIN` any hit gets, so a hit just over `IMPACT_DV_MIN` (a pole at walking
/// pace) is still felt; the strength fills the rest.
const THUMP_HIT_FLOOR: f32 = 0.5;
pub(super) const THUMP_HZ: f32 = 10.0;
const THUMP_TAU: f32 = 0.12;
/// Landing: least time in the air (s), and the downward speed (m/s) for a full thump.
const AIR_TIME_MIN: f32 = 0.15;
const LANDING_VZ_FULL: f32 = 6.0;
/// Harder landings add up to `THUMP_BIG` more, all of it at this downward speed (m/s).
const LANDING_VZ_BIG: f32 = 14.0;

/// A finished hit, for the log: the largest velocity change (m/s), its sideways part (m/s,
/// positive = pushed right, so hit on the left) and the thump it played.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hit {
    pub dv: f32,
    pub side: f32,
    pub thump: f32,
}

/// The decaying jolt and thump, with the last world velocity and the time in the air (s).
#[derive(Default)]
pub(super) struct Impacts {
    last_velocity: Option<[f32; 3]>,
    pub(super) jolt: f32,
    pub(super) thump: f32,
    /// A hit this frame with a side part of a quarter or more: +1 = hit on the right, and
    /// whether it was mostly sideways (for the wall grind, `tires.rs`).
    pub(super) hit: Option<(i8, bool)>,
    air_time: f32,
    /// The fastest downward speed while in the air (m/s, positive down): the landing's
    /// speed, since the last frame before touchdown can already be slowed by the wheels.
    air_fall: f32,
    /// The level velocity's short average, for crashes spread over many ticks.
    slow: Option<[f32; 2]>,
    /// The hit in progress (its peak so far) and the time since its last tick; and the hit
    /// that just ended, for one frame.
    episode: Option<Hit>,
    since_hit: f32,
    pub(super) event: Option<Hit>,
}

impl Impacts {
    /// Detect hits and landings from the car's world velocity and collision force and update
    /// the decaying jolt and thump. Runs whether or not the gate is open, so a hit just before it opens doesn't
    /// replay.
    /// Forget the fall under way and its thump (in water); returns the fall's fastest
    /// downward speed, m/s.
    pub(super) fn no_landing(&mut self) -> f32 {
        self.air_time = 0.0;
        self.thump = 0.0;
        std::mem::take(&mut self.air_fall)
    }

    pub(super) fn update(&mut self, motion: Option<Motion>, in_air: bool, dt: f32) {
        let Some(m) = motion else {
            *self = Impacts::default();
            return;
        };
        self.hit = None;
        self.event = None;
        self.since_hit += dt;
        if self.since_hit > EVENT_GAP {
            self.event = self.episode.take();
        }
        self.jolt *= (-dt / IMPACT_TAU).exp();
        self.thump *= (-dt / THUMP_TAU).exp();
        if self.thump < CUE_FLOOR {
            self.thump = 0.0;
        }
        let [vx, vy, vz] = m.world_velocity;
        if let Some([lx, ly, lz]) = self.last_velocity {
            let (dx, dy) = (vx - lx, vy - ly);
            let [fx, fy] = m.forward;
            // Toward the car's right.
            let rightward = |x: f32, y: f32| x * fy - y * fx;
            let [cx, cy, _] = m.collision_force;
            let jump = if dt <= IMPACT_DT_MAX {
                dx.hypot(dy)
            } else {
                0.0
            };
            let touch = cx.hypot(cy);
            let jump_hit = jump > IMPACT_DV_MIN;
            // Against the short average, taken before this tick joins it. A one-tick hit
            // restarts the average, so its own jump isn't counted again over the next ticks.
            let slow = self.slow.get_or_insert([vx, vy]);
            let (sx, sy) = (vx - slow[0], vy - slow[1]);
            if jump_hit {
                *slow = [vx, vy];
            } else {
                let a = dt / (SLOW_TAU + dt);
                slow[0] += sx * a;
                slow[1] += sy * a;
            }
            let sustained = sx.hypot(sy);
            let slow_hit = !jump_hit && sustained > SLOW_DV_MIN;
            if !in_air && (jump_hit || touch > COLLISION_MIN || slow_hit) {
                let size = if jump_hit { jump.max(touch) } else { touch };
                let size = if slow_hit { size.max(sustained) } else { size };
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
                if size > 0.0 && side.abs() >= HIT_SIDE_SHARE * size {
                    let sideways = side.abs() >= HIT_SIDEWAYS_SHARE * size;
                    self.hit = Some((if side < 0.0 { 1 } else { -1 }, sideways));
                }
                let thump = if size > IMPACT_DV_MIN {
                    let strength =
                        ((size - IMPACT_DV_MIN) / (IMPACT_DV_FULL - IMPACT_DV_MIN)).clamp(0.0, 1.0);
                    THUMP_HIT_FLOOR + (1.0 - THUMP_HIT_FLOOR) * strength
                } else {
                    THUMP_HIT_FLOOR * (TOUCH_FLOOR + (1.0 - TOUCH_FLOOR) * size / IMPACT_DV_MIN)
                };
                let big =
                    ((size - IMPACT_DV_FULL) / (IMPACT_DV_BIG - IMPACT_DV_FULL)).clamp(0.0, 1.0);
                self.thump = self.thump.max(THUMP_GAIN * thump + THUMP_BIG * big);
                let pushed = if slow_hit && side == 0.0 {
                    rightward(sx, sy)
                } else {
                    side
                };
                let peak = self.episode.get_or_insert(Hit::default());
                if size > peak.dv {
                    (peak.dv, peak.side) = (size, pushed);
                }
                peak.thump = peak.thump.max(self.thump);
                self.since_hit = 0.0;
            }
            if in_air {
                self.air_time += dt;
                self.air_fall = self.air_fall.max(-vz).max(-lz);
            } else {
                if self.air_time > AIR_TIME_MIN {
                    // Landing: the downward speed before touching down.
                    let fall = self.air_fall.max(-lz);
                    let big = (fall - LANDING_VZ_FULL) / (LANDING_VZ_BIG - LANDING_VZ_FULL);
                    self.thump = self.thump.max(
                        THUMP_GAIN * (fall / LANDING_VZ_FULL).clamp(0.0, 1.0)
                            + THUMP_BIG * big.clamp(0.0, 1.0),
                    );
                }
                self.air_time = 0.0;
                self.air_fall = 0.0;
            }
        }
        self.last_velocity = Some([vx, vy, vz]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moving(vx: f32) -> Option<Motion> {
        touching(vx, [0.0; 3])
    }

    fn touching(vx: f32, collision_force: [f32; 3]) -> Option<Motion> {
        Some(Motion {
            v_x: vx,
            v_y: 0.0,
            heading: 0.0,
            pitch: 0.0,
            roll: 0.0,
            world_velocity: [vx, 0.0, 0.0],
            forward: [1.0, 0.0],
            axes: Motion::flat_axes([1.0, 0.0]),
            in_air: false,
            wheel_slip: 0.0,
            collision_force,
        })
    }

    #[test]
    fn a_hit_just_over_the_threshold_is_still_felt() {
        let mut impacts = Impacts::default();
        impacts.update(moving(1.7), false, 0.016);
        // A pole at walking pace: 1.7 to 0.6 m/s in one tick.
        impacts.update(moving(0.6), false, 0.016);
        assert!(
            impacts.thump >= THUMP_GAIN * THUMP_HIT_FLOOR,
            "{}",
            impacts.thump
        );
    }

    #[test]
    fn thump_grows_to_full_and_ignores_driving() {
        let mut impacts = Impacts::default();
        impacts.update(moving(10.0), false, 0.016);
        // Hard braking (about 1 g) isn't a hit.
        impacts.update(moving(9.85), false, 0.016);
        assert_eq!(impacts.thump, 0.0);
        // 6 m/s in one tick: the full thump.
        impacts.update(moving(3.85), false, 0.016);
        assert!(
            (impacts.thump - THUMP_GAIN).abs() < 1e-5,
            "{}",
            impacts.thump
        );
        // 20 m/s and more: the big hit's share on top.
        let mut impacts = Impacts::default();
        impacts.update(moving(30.0), false, 0.016);
        impacts.update(moving(5.0), false, 0.016);
        assert!(
            (impacts.thump - THUMP_GAIN - THUMP_BIG).abs() < 1e-5,
            "{}",
            impacts.thump
        );
    }

    #[test]
    fn a_crash_spread_over_many_ticks_is_a_hit_and_one_event() {
        let mut impacts = Impacts::default();
        let mut v = 40.0;
        impacts.update(moving(v), false, 0.016);
        // 147 to 28 km/h in half a second: 1 m/s per tick, under the one-tick threshold.
        let mut events = 0;
        for _ in 0..31 {
            v -= 1.0;
            impacts.update(moving(v), false, 0.016);
            events += usize::from(impacts.event.is_some());
        }
        assert!(
            impacts.thump >= THUMP_GAIN * THUMP_HIT_FLOOR,
            "{}",
            impacts.thump
        );
        assert_eq!(events, 0);
        // Driving on: the hit ends and is reported once, with its size.
        let mut hit = None;
        for _ in 0..40 {
            impacts.update(moving(v), false, 0.016);
            if let Some(h) = impacts.event {
                events += 1;
                hit = Some(h);
            }
        }
        assert_eq!(events, 1);
        assert!(
            hit.is_some_and(|h| h.dv > SLOW_DV_MIN && h.thump > 0.0),
            "{hit:?}"
        );
        // Hard braking at 1.2 g for two seconds isn't one.
        let mut impacts = Impacts::default();
        let mut v = 40.0;
        for _ in 0..125 {
            impacts.update(moving(v), false, 0.016);
            v -= 0.19;
        }
        assert_eq!(impacts.thump, 0.0);
    }

    #[test]
    fn a_light_touch_gives_a_light_thump_and_a_sideways_jolt() {
        let mut impacts = Impacts::default();
        impacts.update(moving(0.5), false, 0.016);
        // Too slow to pass the velocity threshold, but the game reports a collision pushing
        // the car left (hit on its right, facing +x: right is -y).
        impacts.update(touching(0.4, [-0.1, 0.4, 0.0]), false, 0.016);
        let floor = THUMP_GAIN * THUMP_HIT_FLOOR;
        assert!(
            impacts.thump > TOUCH_FLOOR * floor && impacts.thump < floor,
            "{}",
            impacts.thump
        );
        assert!(impacts.jolt > 0.0, "{}", impacts.jolt);
    }

    #[test]
    fn tiny_collision_forces_and_ones_in_the_air_are_ignored() {
        let mut impacts = Impacts::default();
        impacts.update(moving(5.0), false, 0.016);
        impacts.update(touching(5.0, [0.05, 0.0, 0.0]), false, 0.016);
        impacts.update(touching(5.0, [2.0, 0.0, 0.0]), true, 0.016);
        assert_eq!((impacts.thump, impacts.jolt), (0.0, 0.0));
    }
}
