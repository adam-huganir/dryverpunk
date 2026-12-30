//! Effects from each wheel's own speed, load and suspension
//! (`docs/tasks/08-ffb/08.12-tire-effects.md`), ported from Hardwired, where they were tuned
//! on a G29:
//!
//! - **Braking:** a buzz as the front tires start to slip under the brake, and a slower pulse
//!   once a front wheel is close to locked (wheel speed against its ground speed).
//! - **Wheelspin:** from any wheel turning faster than the road under throttle.
//! - **Load:** the steering gets heavier in a dip and under braking, lighter over a crest.
//! - **Heave:** a slow swell when the front suspension is pressed below its recent average.
//! - **Flat tire:** one wobble per turn of the wheel, and a pull toward a flat front tire.
//! - **Wall grind:** a rasp and a pull toward a wall (or a car) the car is held against.
//!
//! On a motorcycle the flat tire, the wall grind and torque steer don't play: they need a left
//! and a right. Every value here is `None`/neutral without readable wheel data.

use std::f32::consts::TAU;

use super::flat::Chassis;
use dryverpunk_logic::car::Motion;

/// Brake buzz: front slip ratio (0 rolling .. 1 locked) where it starts and the span to full
/// strength, least speed (m/s), strength (half at the start) and frequency.
const BRAKE_SLIP_START: f32 = 0.06;
const BRAKE_SLIP_SPAN: f32 = 0.2;
const BRAKE_MIN_SPEED: f32 = 3.0;
/// It fades out from this speed (m/s) down to `BRAKE_MIN_SPEED`, so a stop doesn't end in a step.
const BRAKE_FULL_SPEED: f32 = 8.0;
pub(super) const BRAKE_VIB: f32 = 0.15;
pub(super) const BRAKE_HZ: f32 = 22.0;
/// The brake pedal above which the front wheels' slip counts as braking.
const BRAKE_PEDAL: f32 = 0.1;
/// Lock-up pulse: front slip ratio that counts as close to locked, least speed, strength and
/// frequency (a slow pulse, like an ABS working).
const LOCK_SLIP: f32 = 0.8;
const LOCK_MIN_SPEED: f32 = 2.5;
/// The wheel must also be `LOCK_SLIP_SPEED_SLOW` (m/s) slower than the road, and above
/// `LOCK_RATIO_SPEED` (m/s) `LOCK_SLIP_SPEED` (m/s) slower than
/// the road: the game's brake sets a slip speed, so the ratio climbs by itself as the car
/// slows and a ratio alone isn't a lock at speed.
const LOCK_RATIO_SPEED: f32 = 30.0 / 3.6;
const LOCK_SLIP_SPEED: f32 = 10.0;
/// Every hard stop runs at about 2.9 m/s of slip and passes the ratio at 12 km/h (G29, 2026-12-17).
const LOCK_SLIP_SPEED_SLOW: f32 = 4.0;
pub(super) const LOCK_VIB: f32 = 0.2;
pub(super) const LOCK_HZ: f32 = 12.5;
/// Wheelspin from the wheels: least throttle, slip ratio where the buzz starts (at half
/// strength: a burnout at a standstill only reads 0.4 to 0.7) and is full, strength, frequency.
const SPIN_THROTTLE: f32 = 0.2;
const SPIN_START: f32 = 0.2;
const SPIN_FULL: f32 = 1.0;
pub(super) const SPIN_VIB: f32 = 0.3;
pub(super) const SPIN_HZ: f32 = 45.0;
/// Ground speed along a wheel (m/s) under which its slip ratio is taken against this speed
/// instead: near a stop the ratio means little.
const RATIO_MIN_SPEED: f32 = 2.0;
/// Load: how far the steering weight follows the body's weight on the front tires, the extra
/// share on the light side, the share of the pedals' weight shift that counts, and the limits.
const LOAD_FEEL: f32 = 2.0;
const LOAD_LIGHT: f32 = 1.5;
const LOAD_PEDALS: f32 = 0.5;
const LOAD_LIMITS: (f32, f32) = (0.4, 1.4);
/// Downforce: the front load grows with speed on its own, so it is measured against what
/// this car carries at this speed, 1 + `aero` × speed². `aero` is learned over `AERO_TAU` (s)
/// above `AERO_MIN_SPEED` (m/s) while nothing else shifts weight (as for the load at rest,
/// but the throttle may be down above `AERO_THROTTLE_SPEED`, where a car hardly accelerates);
/// it never adds more than `AERO_MAX` times the load at rest.
const AERO_MIN_SPEED: f32 = 15.0;
const AERO_THROTTLE_SPEED: f32 = 25.0;
const AERO_TAU: f32 = 3.0;
/// Road bump level under which the downforce is learned (the load at rest needs 0.2: a
/// fast road is never that smooth).
const AERO_BUMPS: f32 = 0.6;
const AERO_MAX: f32 = 2.0;
/// Torque steer: the pull when the front wheels drive unevenly under throttle. A front wheel
/// counts as driving from the first slip ratio of `TORQUE_STEER_RATIO` and fully at the
/// second (a rear-drive car's fronts roll free and stay under the first); the pull is
/// `TORQUE_STEER` when one front wheel drives with the whole front load at rest and the
/// other not at all, toward the side that drives less. Above `TORQUE_STEER_THROTTLE` and
/// `TORQUE_STEER_SPEED` (m/s), eased over `TORQUE_STEER_TAU` (s).
const TORQUE_STEER: f32 = 0.12;
const TORQUE_STEER_RATIO: (f32, f32) = (0.02, 0.10);
const TORQUE_STEER_THROTTLE: f32 = 0.2;
const TORQUE_STEER_SPEED: f32 = 3.0;
const TORQUE_STEER_TAU: f32 = 0.1;
/// Heave: the swell's force at a front suspension pressed `HEAVE_FULL` (m) below its
/// `HEAVE_AVERAGE` (s) average, its frequency, and its rise and fall times (s).
const HEAVE_FORCE: f32 = 0.15;
const HEAVE_FULL: f32 = 0.04;
const HEAVE_HZ: f32 = 8.0;
const HEAVE_AVERAGE: f32 = 1.5;
const HEAVE_RISE: f32 = 0.06;
const HEAVE_FALL: f32 = 0.25;
/// Under this the swell counts as none (its phase restarts).
const HEAVE_FLOOR: f32 = 0.015;
/// Flat tire: the wobble's force (a rear flat gets `FLAT_REAR` of it, at half the rate), the
/// pull toward a flat front tire, the speed (m/s) for both at full size and their least share,
/// and the fastest wheel speed (rad/s) the wobble follows.
const FLAT_WOBBLE: f32 = 0.12;
const FLAT_REAR: f32 = 1.0;
const FLAT_PULL: f32 = 0.08;
const FLAT_FULL_SPEED: f32 = 10.0;
const FLAT_MIN_SHARE: f32 = 0.3;
const FLAT_MAX_OMEGA: f32 = 75.0;
/// Above `FLAT_FULL_SPEED` the pull grows by its own size per `FLAT_PULL_SPEED` (m/s), to at
/// most 2.5 times; the brake pedal adds up to as much again (the flat side drags harder);
/// never over `FLAT_PULL_MAX`.
const FLAT_PULL_SPEED: f32 = 30.0;
const FLAT_PULL_MAX: f32 = 0.3;
/// Slowest speed (m/s) for the heave and the flat tire effects.
const MOVING: f32 = 1.0;
/// Wall grind: the rasp's strength (at `GRIND_FULL_SPEED` m/s and above, half of it when
/// slow) and frequency, and the pull toward the wall.
pub(super) const GRIND_VIB: f32 = 0.2;
pub(super) const GRIND_HZ: f32 = 38.0;
const GRIND_FULL_SPEED: f32 = 15.0;
const GRIND_PULL: f32 = 0.08;
/// A grind lasts this long after its last contact (s), fading over the last `GRIND_FADE`.
const GRIND_HOLD: f32 = 1.2;
const GRIND_FADE: f32 = 0.4;
/// Without a new contact, a grind is kept alive by the steering for at most this long (s).
const GRIND_KEEP: f32 = 10.0;
/// Against a wall the front slip isn't a loss of grip, so the steering keeps its weight, but
/// only while the car runs along it: turning slower than `GRIND_SPIN_YAW` (rad/s; its half
/// second average under `GRIND_SPIN_YAW_SLOW`) and traveling within `GRIND_OFF_AXIS` (rad) of
/// where it points. A spin that ends on a wall stays light.
const GRIND_SPIN_YAW: f32 = 1.0;
const GRIND_SPIN_YAW_SLOW: f32 = 0.6;
const GRIND_OFF_AXIS: f32 = 0.3;
/// Leaning on a wall with no impact: the car turns by less than this share of what its
/// steering angle gives, for this long (s).
const LEAN_YAW_SHARE: f32 = 0.15;
const LEAN_TIME: f32 = 0.5;
/// A hit with a side part starts a grind if the road wheels point at that side within this
/// time (s).
const TOUCH_TIME: f32 = 0.3;
/// Center of mass to each axle (m) when the wheel positions are unknown.
const AXLE: f32 = 1.4;

/// This frame's readings and effects from the wheels, for the forces, the HUD and recordings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TireFeel {
    /// The wheel data was readable: the values below mean something.
    pub usable: bool,
    /// How much slower than the road the front wheels turn under the brake, 0..1 (1 locked).
    pub brake_slip: f32,
    /// A front wheel is close to locked under the brake.
    pub locked: bool,
    /// How much faster than the road the fastest wheel turns under throttle, 0..3, and the
    /// same for the front wheels only.
    pub spin: f32,
    pub spin_front: f32,
    /// Steering weight factor from the load on the front tires (1 = at rest).
    pub load_factor: f32,
    /// The body's weight, 1 + vertical acceleration / g (0 over a crest .. 2.5 in a dip).
    pub vert_g: f32,
    /// Torque steer's pull this frame, as a force (right positive).
    pub torque_steer: f32,
    /// Front suspension against its own average, m (pressed in positive), and the swell's
    /// force this frame.
    pub heave: f32,
    pub heave_force: f32,
    /// The flat front tire's side (-1 left, +1 right, 0 none or both), and any rear tire flat.
    pub flat_side: i8,
    pub flat_rear: bool,
    /// The flat tire wobble's force this frame.
    pub wobble: f32,
    /// The pulls toward a flat front tire and toward a wall, as forces (right positive).
    pub flat_pull: f32,
    pub grind_pull: f32,
    /// Wall grind, 0..1, and its side (+1 = the wall is on the right).
    pub grind: f32,
    pub grind_side: i8,
    /// The grind is the car running along the wall (not a spin ending on it): the steering
    /// keeps its weight.
    pub grind_holds: bool,
    /// The car is tipped onto the two wheels of one side.
    pub side_lift: bool,
    /// Wheels on the ground.
    pub wheels_down: u8,
}

impl Default for TireFeel {
    fn default() -> Self {
        TireFeel {
            usable: false,
            brake_slip: 0.0,
            locked: false,
            spin: 0.0,
            spin_front: 0.0,
            load_factor: 1.0,
            vert_g: 1.0,
            torque_steer: 0.0,
            heave: 0.0,
            heave_force: 0.0,
            flat_side: 0,
            flat_rear: false,
            wobble: 0.0,
            flat_pull: 0.0,
            grind_pull: 0.0,
            grind: 0.0,
            grind_side: 0,
            grind_holds: false,
            side_lift: false,
            wheels_down: 0,
        }
    }
}

impl TireFeel {
    /// The steering must not go light from front slip now: against a wall the slip isn't a
    /// loss of grip, and neither is it on two wheels.
    pub fn holds_grip(&self, speed: f32) -> bool {
        self.grind_holds || (self.side_lift && speed.abs() > 5.0)
    }

    /// The brake buzz, 0..1 of its full strength (half as soon as it starts).
    pub fn brake_buzz(&self, speed: f32, in_air: bool) -> f32 {
        if in_air || speed.abs() <= BRAKE_MIN_SPEED || self.brake_slip <= BRAKE_SLIP_START {
            return 0.0;
        }
        let slip = ((self.brake_slip - BRAKE_SLIP_START) / BRAKE_SLIP_SPAN).clamp(0.0, 1.0);
        let fade = (speed.abs() - BRAKE_MIN_SPEED) / (BRAKE_FULL_SPEED - BRAKE_MIN_SPEED);
        (0.5 + 0.5 * slip) * fade.min(1.0)
    }

    /// The wheelspin buzz from the wheels, 0..1 of its full strength (half as soon as a wheel
    /// spins).
    pub fn spin_buzz(&self, in_air: bool) -> f32 {
        if in_air || self.spin <= SPIN_START {
            return 0.0;
        }
        0.5 + 0.5 * ((self.spin - SPIN_START) / (SPIN_FULL - SPIN_START)).clamp(0.0, 1.0)
    }

    /// The grind rasp, 0..1 of its full strength: weaker when slow.
    pub fn grind_rasp(&self, speed: f32) -> f32 {
        self.grind * (speed.abs() / GRIND_FULL_SPEED).clamp(0.5, 1.0)
    }
}

/// A wheel's slip ratio, if it's on the ground with sane values: (wheel surface speed − ground
/// speed) / ground speed. −1 locked, 0 rolling, above 0 spinning.
pub fn slip_ratio(ch: &Chassis, w: usize) -> Option<f32> {
    let [along, across] = ch.ground_speed[w];
    let (omega, radius) = (ch.angular_vel[w], ch.tire_radius[w]);
    let usable = ch.contact[w]
        && along.is_finite()
        && across.is_finite()
        && omega.is_finite()
        && radius > 0.0
        && omega.abs() < 2000.0
        && along.abs() < 200.0;
    let ground = along.abs();
    usable.then(|| (omega * radius * along.signum() - ground) / ground.max(RATIO_MIN_SPEED))
}

/// What the wheel effects need each frame besides the chassis.
pub(super) struct TireInputs {
    pub motion: Option<Motion>,
    /// Yaw rate, rad/s, right positive.
    pub yaw_rate: f32,
    /// Front road-wheel angle, rad, right positive.
    pub road_wheel: Option<f32>,
    pub throttle: f32,
    pub brake: f32,
    /// Flat tires (bit 0 front left, 1 front right, 2 rear right, 3 rear left).
    pub flat_tires: u8,
    /// The road bump level (`road.rs`; 1 a clear bump): the load at rest isn't learned over bumps.
    pub bumps: f32,
    /// A hit this frame with a side part: +1 = hit on the right, and whether it was mostly
    /// sideways.
    pub hit: Option<(i8, bool)>,
    pub in_air: bool,
}

/// The trackers behind [`TireFeel`]: averages, phases and the wall grind's timers.
pub(super) struct Tires {
    mass: f32,
    fresh: bool,
    rest: f32,
    /// Downforce on the front tires per (m/s)², as a share of the load at rest.
    aero: f32,
    torque_steer: f32,
    ratio: f32,
    vz_slow: f32,
    vert: f32,
    comp_slow: f32,
    heave_smooth: f32,
    heave_phase: f32,
    flat_phase: f32,
    rear_phase: f32,
    /// Seconds since the trackers restarted; the timers below are on this clock.
    clock: f32,
    yaw_slow: f32,
    off_axis: f32,
    lean_time: f32,
    lean_side: f32,
    spin_quiet: f32,
    grind_at: f32,
    real_at: f32,
    air_at: f32,
    touch_at: f32,
    touch_side: i8,
    grind_side: i8,
}

impl Default for Tires {
    fn default() -> Self {
        Tires {
            mass: 0.0,
            fresh: true,
            rest: 0.0,
            aero: 0.0,
            torque_steer: 0.0,
            ratio: 1.0,
            vz_slow: 0.0,
            vert: 1.0,
            comp_slow: 0.0,
            heave_smooth: 0.0,
            heave_phase: 0.0,
            flat_phase: 0.0,
            rear_phase: 0.0,
            clock: 0.0,
            yaw_slow: 0.0,
            off_axis: 0.0,
            lean_time: 0.0,
            lean_side: 0.0,
            spin_quiet: 10.0,
            grind_at: -100.0,
            real_at: -100.0,
            air_at: -100.0,
            touch_at: -100.0,
            touch_side: 0,
            grind_side: 0,
        }
    }
}

/// First-order blend factor for a step of `dt` toward a value with time constant `tau`.
fn blend(dt: f32, tau: f32) -> f32 {
    1.0 - (-dt / tau).exp()
}

impl Tires {
    /// This frame's wheel readings and effects. Runs whether or not the gate is open, so the
    /// averages are ready when it opens. Without a chassis: neutral, trackers restarted.
    pub(super) fn update(
        &mut self,
        chassis: Option<&Chassis>,
        i: &TireInputs,
        dt: f32,
    ) -> TireFeel {
        let Some(ch) = chassis else {
            *self = Tires::default();
            return TireFeel::default();
        };
        if (ch.mass - self.mass).abs() > 1.0 {
            // Another car.
            *self = Tires {
                mass: ch.mass,
                ..Tires::default()
            };
        }
        let dt = dt.clamp(0.0, 0.1);
        self.clock += dt;
        let speed = i.motion.map_or(0.0, |m| m.forward_speed_m_s);
        let on_ground = !i.in_air;
        let mut out = TireFeel {
            usable: true,
            ..TireFeel::default()
        };
        let front = ch.front_wheels();

        // Wheelspin: any wheel turning faster than the road under throttle. Front wheels
        // turning slower than the road under the brake: the build-up to a lock.
        if i.throttle > SPIN_THROTTLE {
            for &w in ch.wheels() {
                if let Some(r) = slip_ratio(ch, w) {
                    out.spin = out.spin.max(r.min(3.0));
                    if front.contains(&w) {
                        out.spin_front = out.spin_front.max(r.min(3.0));
                    }
                }
            }
        }
        if i.brake > BRAKE_PEDAL {
            for r in front.iter().filter_map(|&w| slip_ratio(ch, w)) {
                out.brake_slip = out.brake_slip.max((-r).clamp(0.0, 1.0));
            }
            let v = speed.abs();
            out.locked = on_ground
                && v > LOCK_MIN_SPEED
                && out.brake_slip > LOCK_SLIP
                && out.brake_slip * v
                    > if v < LOCK_RATIO_SPEED {
                        LOCK_SLIP_SPEED_SLOW
                    } else {
                        LOCK_SLIP_SPEED
                    };
        }
        out.wheels_down = ch.wheels().iter().filter(|&&w| ch.contact[w]).count() as u8;

        self.load(ch, i, speed, on_ground, dt, &mut out);
        self.heave(ch, speed, on_ground, dt, &mut out);
        if !ch.two_wheels {
            // Order: 0 front left, 1 front right, 2 rear right, 3 rear left.
            let up = |w: usize| !ch.contact[w];
            out.side_lift = (up(0) && up(3)) != (up(1) && up(2));
            self.flat(ch, i, speed, on_ground, dt, &mut out);
            self.grind(ch, i, speed, on_ground, dt, &mut out);
            self.torque_steer(ch, i, speed, on_ground, dt, &mut out);
        }
        self.fresh = false;
        out
    }

    /// Torque steer (`TORQUE_STEER`): the front wheels' drive, from their slip ratios and
    /// loads, left against right.
    fn torque_steer(
        &mut self,
        ch: &Chassis,
        i: &TireInputs,
        speed: f32,
        on_ground: bool,
        dt: f32,
        out: &mut TireFeel,
    ) {
        let drive = |w: usize| {
            let (from, full) = TORQUE_STEER_RATIO;
            let share =
                slip_ratio(ch, w).map_or(0.0, |r| ((r - from) / (full - from)).clamp(0.0, 1.0));
            let load = if ch.load[w].is_finite() {
                ch.load[w].max(0.0)
            } else {
                0.0
            };
            share * load
        };
        let active = on_ground
            && self.rest > 100.0
            && i.throttle > TORQUE_STEER_THROTTLE
            && speed.abs() > TORQUE_STEER_SPEED;
        // More drive on the left turns the wheels to the right, and the other way round.
        let target = if active {
            ((drive(0) - drive(1)) / self.rest).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        self.torque_steer += (target - self.torque_steer) * blend(dt, TORQUE_STEER_TAU);
        out.torque_steer = TORQUE_STEER * self.torque_steer;
    }

    /// Steering weight from the load on the front tires against the load at rest, which is
    /// learned while nothing shifts weight (no pedals to speak of, no cornering, no bump,
    /// every front wheel down), and against the downforce this car has at this speed (`AERO_*`);
    /// and the body's own weight from its vertical speed.
    fn load(
        &mut self,
        ch: &Chassis,
        i: &TireInputs,
        speed: f32,
        on_ground: bool,
        dt: f32,
        out: &mut TireFeel,
    ) {
        let finite = |x: f32| if x.is_finite() { x.max(0.0) } else { 0.0 };
        let fronts = ch.front_wheels();
        let front: f32 = fronts.iter().map(|&w| finite(ch.load[w])).sum();
        let down = fronts.iter().all(|&w| ch.contact[w]);
        // Until it is learned, the load at rest is the car's own: its weight on the front axle.
        if self.rest <= 0.0
            && let Some(rest) = ch.static_front_load()
        {
            self.rest = rest;
        }
        let steady = down
            && on_ground
            && i.brake < 0.05
            && i.bumps < AERO_BUMPS
            && (speed * i.yaw_rate).abs() < 1.5;
        let calm = steady && i.bumps < 0.2 && i.throttle < 0.3;
        let v2 = speed * speed;
        let expected = |aero: f32| (1.0 + aero * v2).min(1.0 + AERO_MAX);
        if calm && front > 100.0 {
            // Without the downforce, so coasting at speed doesn't raise the load at rest.
            let level = front / expected(self.aero);
            if self.rest <= 0.0 {
                self.rest = level;
            } else {
                self.rest += (level - self.rest) * blend(dt, 3.0);
            }
        }
        if steady
            && self.rest > 100.0
            && speed.abs() > AERO_MIN_SPEED
            && (calm || speed.abs() > AERO_THROTTLE_SPEED)
        {
            let aero = (front / self.rest - 1.0).clamp(0.0, AERO_MAX) / v2;
            self.aero += (aero - self.aero) * blend(dt, AERO_TAU);
        }
        let aero_load = expected(self.aero);
        let fast = blend(dt, 0.1);
        if self.rest > 100.0 {
            self.ratio += ((front / (self.rest * aero_load)).clamp(0.0, 2.5) - self.ratio) * fast;
        }
        // What the body weighs: 1 + vertical acceleration / g, from the rigid body's vertical
        // speed against its own 0.1 s average. A crest or a dip shows here whatever the pedals
        // do; braking and accelerating only show in the tire load.
        let vz = ch.velocity[2];
        let mut vert = self.ratio;
        let have_body = vz.is_finite();
        if have_body {
            if self.fresh {
                self.vz_slow = vz;
            }
            let az = (vz - self.vz_slow) / 0.1;
            self.vz_slow += (vz - self.vz_slow) * fast;
            self.vert += ((1.0 + az / 9.81).clamp(0.0, 2.5) - self.vert) * blend(dt, 0.06);
            vert = self.vert;
        }
        out.vert_g = vert;
        let mut d = vert - 1.0;
        if d < 0.0 {
            d *= LOAD_LIGHT;
        }
        let pedals = if have_body {
            LOAD_PEDALS * (self.ratio - vert)
        } else {
            0.0
        };
        out.load_factor = (1.0 + LOAD_FEEL * (d + pedals)).clamp(LOAD_LIMITS.0, LOAD_LIMITS.1);
    }

    /// The suspension swell: a slow back-and-forth with no net push, sized by how far the
    /// front suspension is pressed below its recent average. A dip or a landing swells; a
    /// crest leaves the rim quiet.
    fn heave(&mut self, ch: &Chassis, speed: f32, on_ground: bool, dt: f32, out: &mut TireFeel) {
        let fronts = ch.front_wheels();
        let sum: f32 = fronts.iter().map(|&w| ch.spring_compression[w]).sum();
        let comp = sum / fronts.len() as f32;
        let comp = if comp.is_finite() && comp.abs() < 2.0 {
            comp
        } else {
            0.0
        };
        let down = fronts.iter().all(|&w| ch.contact[w]);
        if self.fresh || !down {
            self.comp_slow = comp;
        }
        out.heave = if down { comp - self.comp_slow } else { 0.0 };
        self.comp_slow += (comp - self.comp_slow) * blend(dt, HEAVE_AVERAGE);
        let mut amp = 0.0;
        if speed.abs() >= MOVING && on_ground {
            let x = out.heave / HEAVE_FULL;
            amp = HEAVE_FORCE * ((x - 0.15) / 0.85).clamp(0.0, 1.5);
        }
        let tau = if amp > self.heave_smooth {
            HEAVE_RISE
        } else {
            HEAVE_FALL
        };
        self.heave_smooth += (amp - self.heave_smooth) * (dt / tau).min(1.0);
        if self.heave_smooth >= HEAVE_FLOOR {
            self.heave_phase = (self.heave_phase + TAU * HEAVE_HZ * dt) % TAU;
            out.heave_force = self.heave_smooth * self.heave_phase.sin();
        } else {
            self.heave_phase = 0.0;
        }
    }

    /// A flat tire (the game's own flags): one soft wobble per turn of a flat front wheel and a
    /// pull toward it; a flat rear is slower and softer with no pull, the tail weaving.
    fn flat(
        &mut self,
        ch: &Chassis,
        i: &TireInputs,
        speed: f32,
        on_ground: bool,
        dt: f32,
        out: &mut TireFeel,
    ) {
        let (left, right) = (i.flat_tires & 0b0001 != 0, i.flat_tires & 0b0010 != 0);
        out.flat_side = i8::from(right) - i8::from(left);
        out.flat_rear = i.flat_tires & 0b1100 != 0;
        if speed.abs() < MOVING || !on_ground {
            return;
        }
        let size = (speed.abs() / FLAT_FULL_SPEED).clamp(FLAT_MIN_SHARE, 1.0);
        let omega = |a: usize, b: usize| {
            let mean = 0.5 * (ch.angular_vel[a].abs() + ch.angular_vel[b].abs());
            if mean.is_finite() {
                mean.min(FLAT_MAX_OMEGA)
            } else {
                0.0
            }
        };
        if left || right {
            self.flat_phase = (self.flat_phase + omega(0, 1) * dt) % TAU;
            out.wobble += FLAT_WOBBLE * size * self.flat_phase.sin();
            let faster = 1.0 + ((speed.abs() - FLAT_FULL_SPEED) / FLAT_PULL_SPEED).clamp(0.0, 1.5);
            let braking = 1.0 + i.brake.clamp(0.0, 1.0);
            let pull = (FLAT_PULL * size * faster * braking).min(FLAT_PULL_MAX);
            out.flat_pull = f32::from(out.flat_side) * pull;
        }
        if out.flat_rear {
            self.rear_phase = (self.rear_phase + 0.5 * omega(2, 3) * dt) % TAU;
            out.wobble += FLAT_REAR * FLAT_WOBBLE * size * self.rear_phase.sin();
        }
    }

    fn start_grind(&mut self, side: i8) {
        self.grind_at = self.clock;
        self.real_at = self.clock;
        self.grind_side = side;
    }

    /// A wall (or a car) holding the car: started by a hit from the side, by a hit with a side
    /// part while the road wheels point that way, or with no hit at all by a clear steering
    /// angle the car doesn't follow. Kept alive while the steering stays against it.
    fn grind(
        &mut self,
        ch: &Chassis,
        i: &TireInputs,
        speed: f32,
        on_ground: bool,
        dt: f32,
        out: &mut TireFeel,
    ) {
        let (front_axle, rear_axle) = ch.axles.unwrap_or((AXLE, AXLE));
        let wheelbase = front_axle + rear_axle;
        let road = i.road_wheel.unwrap_or(0.0);
        let v = speed;
        if out.wheels_down < 2 || !on_ground {
            self.air_at = self.clock;
        }
        // Hits.
        if let Some((side, sideways)) = i.hit {
            if sideways {
                self.start_grind(side);
            } else {
                self.touch_at = self.clock;
                self.touch_side = side;
            }
        }
        let age = self.clock - self.grind_at;
        if self.clock - self.touch_at < TOUCH_TIME
            && road * f32::from(self.touch_side) > 0.044
            && age >= 0.5
            && out.wheels_down >= 2
        {
            self.touch_at = -100.0;
            self.start_grind(self.touch_side);
        }

        // Leaning on it with no hit: averages over about half a second, since a wall that
        // rattles the car flips the yaw rate several times a second.
        self.spin_quiet = if out.spin > 0.3 {
            0.0
        } else {
            (self.spin_quiet + dt).min(10.0)
        };
        let half_second = (dt / 0.5).min(1.0);
        self.yaw_slow += (i.yaw_rate - self.yaw_slow) * half_second;
        // Where the front axle travels against where the car points: about zero along a wall,
        // large in a drift.
        let free = i
            .motion
            .filter(|m| m.forward_speed_m_s > 1.0)
            .map_or(0.0, |m| {
                (m.right_speed_m_s + front_axle * i.yaw_rate).atan2(m.forward_speed_m_s)
            });
        self.off_axis += (free - self.off_axis) * half_second;
        let toward = if road > 0.0 { 1.0 } else { -1.0 };
        // Wheelspin explains a car that won't turn, unless it's the rear wheels that spin and
        // the car isn't turning at all (free front wheels would turn it).
        let spin_ok = self.spin_quiet > 1.5
            || (out.spin_front < 0.3 && road.abs() > 0.087 && self.yaw_slow.abs() < 0.1);
        let mut lean = false;
        if v > 4.0
            && on_ground
            && out.wheels_down >= 3
            && road.abs() > 0.07
            && i.brake < 0.1
            && spin_ok
        {
            // The tires' limit taken as 10 m/s^2.
            let expected = (v / wheelbase * road.abs().min(0.7).tan()).min(10.0 / v);
            lean = self.yaw_slow * toward < LEAN_YAW_SHARE * expected
                && self.yaw_slow.abs() < 0.15
                && self.off_axis.abs() < 0.4 * road.abs() + 0.035;
        }
        if toward != self.lean_side {
            self.lean_time = 0.0;
        }
        self.lean_side = toward;
        // A short break doesn't start it over.
        self.lean_time = if lean {
            self.lean_time + dt
        } else {
            (self.lean_time - 2.0 * dt).max(0.0)
        };
        if self.lean_time > LEAN_TIME && self.clock - self.grind_at >= GRIND_HOLD {
            self.start_grind(toward as i8);
            self.lean_time = 0.0;
        }

        // Kept alive, with no new contact, while the steering points at the wall and the car
        // turns by less than half of what that angle gives.
        let age = self.clock - self.grind_at;
        let side = f32::from(self.grind_side);
        if age < GRIND_HOLD
            && self.clock - self.real_at < GRIND_KEEP
            && v > 3.0
            && on_ground
            && road * side > 0.035
        {
            let expected = v / wheelbase * road.abs().min(0.7).tan();
            if i.yaw_rate * side < 0.5 * expected && self.yaw_slow * side > -0.3 && age > 0.5 {
                self.grind_at = self.clock - 0.5;
            }
        }

        // Nothing taken in the air, tumbling or within 0.3 s of touching down counts.
        let real = self.real_at > self.air_at + 0.3;
        let age = self.clock - self.grind_at;
        if age < GRIND_HOLD && v.abs() > 1.5 && real {
            out.grind = ((GRIND_HOLD - age) / GRIND_FADE).clamp(0.0, 1.0);
            out.grind_side = self.grind_side;
            out.grind_holds = i.yaw_rate.abs() < GRIND_SPIN_YAW
                && self.yaw_slow.abs() < GRIND_SPIN_YAW_SLOW
                && self.off_axis.abs() < GRIND_OFF_AXIS;
            out.grind_pull = side * out.grind * GRIND_PULL;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffb::flat::test_chassis;
    use dryverpunk_logic::car::{Axes, Vec3};

    fn moving(v_x: f32) -> Option<Motion> {
        Some(Motion {
            forward_speed_m_s: v_x,
            world_velocity_m_s: Vec3::new(v_x, 0.0, 0.0),
            flat_forward: [1.0, 0.0],
            axes: Axes::flat([1.0, 0.0]),
            ..Motion::default()
        })
    }

    fn inputs(v_x: f32) -> TireInputs {
        TireInputs {
            motion: moving(v_x),
            yaw_rate: 0.0,
            road_wheel: Some(0.0),
            throttle: 0.0,
            brake: 0.0,
            flat_tires: 0,
            bumps: 0.0,
            hit: None,
            in_air: false,
        }
    }

    /// A car rolling at `v` m/s: every wheel at road speed (radius 0.35 m).
    fn rolling(v: f32) -> Chassis {
        let mut ch = test_chassis([0.0; 2], true);
        ch.tire_radius = [0.35; 4];
        ch.ground_speed = [[v, 0.0]; 4];
        ch.angular_vel = [v / 0.35; 4];
        ch
    }

    #[test]
    fn slip_ratio_reads_locked_rolling_and_spinning() {
        let mut ch = rolling(20.0);
        assert!(slip_ratio(&ch, 0).unwrap().abs() < 1e-5);
        ch.angular_vel[0] = 0.0;
        assert!((slip_ratio(&ch, 0).unwrap() + 1.0).abs() < 1e-5);
        ch.angular_vel[0] = 2.0 * 20.0 / 0.35;
        assert!((slip_ratio(&ch, 0).unwrap() - 1.0).abs() < 1e-5);
        // Reversing: the wheel turns backward at road speed.
        ch.ground_speed[0] = [-10.0, 0.0];
        ch.angular_vel[0] = -10.0 / 0.35;
        assert!(slip_ratio(&ch, 0).unwrap().abs() < 1e-5);
        // In the air, or no radius: not usable.
        ch.contact[0] = false;
        assert_eq!(slip_ratio(&ch, 0), None);
        ch.tire_radius[1] = 0.0;
        assert_eq!(slip_ratio(&ch, 1), None);
    }

    #[test]
    fn brake_slip_and_lock_need_the_brake() {
        let mut ch = rolling(20.0);
        ch.angular_vel[0] = 0.8 * 20.0 / 0.35;
        let mut tires = Tires::default();
        let coasting = tires.update(Some(&ch), &inputs(20.0), 0.016);
        assert_eq!((coasting.brake_slip, coasting.locked), (0.0, false));
        let braking = TireInputs {
            brake: 0.6,
            ..inputs(20.0)
        };
        let out = tires.update(Some(&ch), &braking, 0.016);
        assert!((out.brake_slip - 0.2).abs() < 1e-4 && !out.locked);
        assert!(out.brake_buzz(20.0, false) > 0.5 && out.brake_buzz(20.0, false) < 1.0);
        assert_eq!(out.brake_buzz(2.0, false), 0.0);
        // Fades out toward the stop.
        assert!(out.brake_buzz(3.5, false) < 0.15 * out.brake_buzz(20.0, false));
        ch.angular_vel[0] = 0.0;
        let out = tires.update(Some(&ch), &braking, 0.016);
        assert!(out.locked && out.brake_buzz(20.0, false) == 1.0);
        // The end of a plain hard stop, 2.8 m/s slower than the road: not a lock. Stopped
        // wheels at 20 km/h are.
        let mut slow = rolling(3.3);
        slow.angular_vel[0] = 0.5 / 0.35;
        assert!(
            !tires
                .update(
                    Some(&slow),
                    &TireInputs {
                        brake: 0.6,
                        ..inputs(3.3)
                    },
                    0.016
                )
                .locked
        );
        let mut slow = rolling(5.6);
        slow.angular_vel[0] = 0.0;
        assert!(
            tires
                .update(
                    Some(&slow),
                    &TireInputs {
                        brake: 0.6,
                        ..inputs(5.6)
                    },
                    0.016
                )
                .locked
        );
    }

    #[test]
    fn wheelspin_from_any_wheel_under_throttle() {
        let mut ch = rolling(10.0);
        ch.angular_vel[2] = 1.6 * 10.0 / 0.35;
        let mut tires = Tires::default();
        assert_eq!(tires.update(Some(&ch), &inputs(10.0), 0.016).spin, 0.0);
        let on_throttle = TireInputs {
            throttle: 1.0,
            ..inputs(10.0)
        };
        let out = tires.update(Some(&ch), &on_throttle, 0.016);
        assert!((out.spin - 0.6).abs() < 1e-4 && out.spin_front < 0.01);
        assert!((out.spin_buzz(false) - 0.75).abs() < 1e-4);
        assert_eq!(out.spin_buzz(true), 0.0);
    }

    #[test]
    fn a_motorcycle_reads_as_one_front_and_one_rear_wheel() {
        let mut tires = Tires::default();
        let mut ch = rolling(20.0);
        ch.two_wheels = true;
        ch.contact = [true, true, false, false];
        ch.load = [1200.0, 1600.0, 0.0, 0.0];
        ch.angular_vel[2] = 0.0;
        ch.angular_vel[3] = 0.0;
        let mut out = tires.update(Some(&ch), &inputs(20.0), 0.016);
        for _ in 0..200 {
            out = tires.update(Some(&ch), &inputs(20.0), 0.016);
        }
        // The front wheel's load is the front load; both wheels are down.
        assert!(out.usable && (tires.rest - 1200.0).abs() < 20.0, "{out:?}");
        assert_eq!(out.wheels_down, 2);
        assert!(!out.side_lift && out.flat_pull == 0.0);
        // The rear spinning under throttle shows as wheelspin.
        ch.angular_vel[1] = 2.0 * 20.0 / 0.35;
        let spin = TireInputs {
            throttle: 1.0,
            ..inputs(20.0)
        };
        let out = tires.update(Some(&ch), &spin, 0.016);
        assert!(out.spin > 0.9 && out.spin_front < 0.01, "{out:?}");
    }

    #[test]
    fn torque_steer_pulls_away_from_the_front_wheel_that_drives() {
        let mut tires = Tires::default();
        let mut ch = rolling(15.0);
        ch.load = [4000.0; 4];
        for _ in 0..200 {
            tires.update(Some(&ch), &inputs(15.0), 0.016);
        }
        let throttle = || TireInputs {
            throttle: 1.0,
            ..inputs(15.0)
        };
        // Rear drive: the rears spin, the fronts roll free. Nothing.
        let mut rwd = ch;
        rwd.angular_vel[2] *= 1.3;
        rwd.angular_vel[3] *= 1.3;
        let mut out = tires.update(Some(&rwd), &throttle(), 0.016);
        for _ in 0..40 {
            out = tires.update(Some(&rwd), &throttle(), 0.016);
        }
        assert_eq!(out.torque_steer, 0.0);
        // The front left drives (10% slip), the right doesn't: a pull to the right, half
        // of the full one (one wheel's load of the two).
        let mut fwd = ch;
        fwd.angular_vel[0] *= 1.1;
        for _ in 0..80 {
            out = tires.update(Some(&fwd), &throttle(), 0.016);
        }
        assert!(
            (out.torque_steer - 0.5 * TORQUE_STEER).abs() < 0.005,
            "{out:?}"
        );
        // Both the same: none. Off the throttle: none.
        fwd.angular_vel[1] *= 1.1;
        for _ in 0..80 {
            out = tires.update(Some(&fwd), &throttle(), 0.016);
        }
        assert!(out.torque_steer.abs() < 0.002, "{out:?}");
    }

    #[test]
    fn downforce_at_speed_doesnt_pin_the_load() {
        let mut tires = Tires::default();
        let mut ch = rolling(10.0);
        ch.load = [4000.0; 4];
        // The load at rest, learned at low speed.
        for _ in 0..200 {
            tires.update(Some(&ch), &inputs(10.0), 0.016);
        }
        // At 40 m/s on the throttle the fronts carry 1.6 times as much: learned as downforce
        // within seconds, and the steering weight is back at 1.
        let mut fast = rolling(40.0);
        fast.load = [6400.0; 4];
        let on_throttle = || TireInputs {
            throttle: 1.0,
            ..inputs(40.0)
        };
        let mut out = tires.update(Some(&fast), &on_throttle(), 0.016);
        for _ in 0..800 {
            out = tires.update(Some(&fast), &on_throttle(), 0.016);
        }
        let aero_load = 1.0 + tires.aero * 40.0 * 40.0;
        assert!((aero_load - 1.6).abs() < 0.05, "{aero_load}");
        assert!((out.load_factor - 1.0).abs() < 0.05, "{out:?}");
        // Braking from there still makes it heavier, and lifting keeps the load at rest.
        let mut braking = fast;
        braking.load = [8000.0, 8000.0, 4800.0, 4800.0];
        let brake = TireInputs {
            brake: 0.8,
            ..inputs(40.0)
        };
        for _ in 0..30 {
            out = tires.update(Some(&braking), &brake, 0.016);
        }
        assert!(out.load_factor > 1.1, "{out:?}");
        for _ in 0..400 {
            tires.update(Some(&fast), &inputs(40.0), 0.016);
        }
        assert!((tires.rest - 8000.0).abs() < 400.0, "{}", tires.rest);
    }

    #[test]
    fn load_makes_a_dip_heavy_and_a_crest_light() {
        let mut tires = Tires::default();
        let ch = rolling(20.0);
        // Rest learned on the level.
        for _ in 0..60 {
            tires.update(Some(&ch), &inputs(20.0), 0.016);
        }
        let level = tires.update(Some(&ch), &inputs(20.0), 0.016);
        assert!((level.load_factor - 1.0).abs() < 0.01, "{level:?}");
        // The body pushed up harder each frame (a dip): heavier.
        let mut dip = ch;
        let mut last = level;
        for n in 0..10 {
            dip.velocity[2] = 0.3 * n as f32;
            last = tires.update(Some(&dip), &inputs(20.0), 0.016);
        }
        assert!(last.vert_g > 1.2 && last.load_factor > 1.2, "{last:?}");
        // Falling away (a crest): lighter, within the limits.
        let mut crest = ch;
        for n in 0..20 {
            crest.velocity[2] = 3.0 - 0.4 * n as f32;
            last = tires.update(Some(&crest), &inputs(20.0), 0.016);
        }
        assert!(
            last.load_factor < 0.8 && last.load_factor >= LOAD_LIMITS.0,
            "{last:?}"
        );
    }

    #[test]
    fn heave_swells_when_the_front_is_pressed_down() {
        let mut tires = Tires::default();
        let mut ch = rolling(20.0);
        for _ in 0..30 {
            assert_eq!(
                tires.update(Some(&ch), &inputs(20.0), 0.016).heave_force,
                0.0
            );
        }
        ch.spring_compression = [0.04, 0.04, 0.0, 0.0];
        let mut peak: f32 = 0.0;
        let mut low: f32 = 0.0;
        for _ in 0..30 {
            let f = tires.update(Some(&ch), &inputs(20.0), 0.016).heave_force;
            peak = peak.max(f);
            low = low.min(f);
        }
        // Both ways (no net push), up to about the full force.
        assert!(
            peak > 0.08 && low < -0.08 && peak <= 1.5 * HEAVE_FORCE,
            "{peak} {low}"
        );
        // Standing still: none.
        let mut tires = Tires::default();
        tires.update(Some(&rolling(0.0)), &inputs(0.0), 0.016);
        let mut parked = rolling(0.0);
        parked.spring_compression = [0.04, 0.04, 0.0, 0.0];
        assert_eq!(
            tires.update(Some(&parked), &inputs(0.0), 0.016).heave_force,
            0.0
        );
    }

    #[test]
    fn flat_front_tire_wobbles_and_pulls_to_its_side() {
        let mut tires = Tires::default();
        let ch = rolling(20.0);
        let flat = |bits| TireInputs {
            flat_tires: bits,
            ..inputs(20.0)
        };
        let right = tires.update(Some(&ch), &flat(0b0010), 0.016);
        assert_eq!((right.flat_side, right.flat_rear), (1, false));
        // At 20 m/s: a third more than at 10.
        let pull = FLAT_PULL * (1.0 + 10.0 / FLAT_PULL_SPEED);
        assert!((right.flat_pull - pull).abs() < 1e-5 && right.wobble != 0.0);
        let left = tires.update(Some(&ch), &flat(0b0001), 0.016);
        assert!((left.flat_pull + pull).abs() < 1e-5);
        // Braking drags the flat side harder; fast and braking it stops at its ceiling.
        let braking = TireInputs {
            brake: 1.0,
            ..flat(0b0010)
        };
        let dragged = tires.update(Some(&ch), &braking, 0.016);
        assert!(
            (dragged.flat_pull - 2.0 * pull).abs() < 1e-5,
            "{}",
            dragged.flat_pull
        );
        let fast = TireInputs {
            brake: 1.0,
            ..TireInputs {
                flat_tires: 0b0010,
                ..inputs(60.0)
            }
        };
        let most = tires.update(Some(&rolling(60.0)), &fast, 0.016);
        assert!(
            (most.flat_pull - FLAT_PULL_MAX).abs() < 1e-5,
            "{}",
            most.flat_pull
        );
        // A rear flat: a wobble, no pull.
        let rear = tires.update(Some(&ch), &flat(0b0100), 0.016);
        assert!(rear.flat_rear && rear.flat_pull == 0.0 && rear.wobble != 0.0);
        let none = tires.update(Some(&ch), &flat(0), 0.016);
        assert_eq!((none.flat_pull, none.wobble), (0.0, 0.0));
    }

    #[test]
    fn a_spin_into_a_wall_stays_light() {
        let mut tires = Tires::default();
        let ch = rolling(15.0);
        for _ in 0..40 {
            tires.update(Some(&ch), &inputs(15.0), 0.016);
        }
        let hit = |yaw_rate: f32, first: bool| TireInputs {
            hit: first.then_some((1, true)),
            yaw_rate,
            ..inputs(15.0)
        };
        // Along the wall: the grind holds the steering's weight.
        let along = tires.update(Some(&ch), &hit(0.0, true), 0.016);
        assert!(along.grind > 0.0 && along.grind_holds && along.holds_grip(15.0));
        // Spinning at 2 rad/s: still a grind (the rasp plays), but the grip is free to go.
        let mut tires = Tires::default();
        for _ in 0..40 {
            tires.update(Some(&ch), &inputs(15.0), 0.016);
        }
        let spun = tires.update(Some(&ch), &hit(2.0, true), 0.016);
        assert!(spun.grind > 0.0 && !spun.grind_holds && !spun.holds_grip(15.0));
    }

    #[test]
    fn grind_starts_from_a_side_hit_and_fades() {
        let mut tires = Tires::default();
        let ch = rolling(15.0);
        // Driving long enough that the start isn't "just landed".
        for _ in 0..40 {
            tires.update(Some(&ch), &inputs(15.0), 0.016);
        }
        let hit = TireInputs {
            hit: Some((1, true)),
            ..inputs(15.0)
        };
        let out = tires.update(Some(&ch), &hit, 0.016);
        assert_eq!((out.grind, out.grind_side), (1.0, 1));
        assert!((out.grind_pull - GRIND_PULL).abs() < 1e-5 && out.holds_grip(15.0));
        // No more contact: gone after the hold time.
        let mut last = out;
        for _ in 0..80 {
            last = tires.update(Some(&ch), &inputs(15.0), 0.016);
        }
        assert_eq!((last.grind, last.grind_pull), (0.0, 0.0));
    }

    #[test]
    fn grind_starts_when_the_car_will_not_follow_the_steering() {
        let mut tires = Tires::default();
        let ch = rolling(10.0);
        // Steering 10 degrees right at 10 m/s with no yaw at all.
        let leaning = TireInputs {
            road_wheel: Some(0.17),
            ..inputs(10.0)
        };
        let mut last = TireFeel::default();
        for _ in 0..60 {
            last = tires.update(Some(&ch), &leaning, 0.016);
        }
        assert!(last.grind > 0.0 && last.grind_side == 1, "{last:?}");
        // The same steering with the car turning as it should: no grind.
        let mut tires = Tires::default();
        let turning = TireInputs {
            road_wheel: Some(0.17),
            yaw_rate: 0.6,
            ..inputs(10.0)
        };
        for _ in 0..60 {
            last = tires.update(Some(&ch), &turning, 0.016);
        }
        assert_eq!(last.grind, 0.0);
    }

    #[test]
    fn missing_data_is_neutral() {
        let mut tires = Tires::default();
        assert_eq!(
            tires.update(None, &inputs(20.0), 0.016),
            TireFeel::default()
        );
    }
}
