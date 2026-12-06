//! Aligning torque and slip (`docs/tasks/08-ffb/08.1-aligning-torque.md`): lateral
//! acceleration times the brush model's trail at the grip in use, so the wheel goes light near
//! the limit; and the slip angles that drive the slip cues. When the engine's wheel data is
//! readable (settings `ffb.tire_peak_deg` and `ffb.tire_fade_deg`), the weight instead follows
//! the front tires' own slip angle: full up to the peak angle, then falling to
//! [`TIRE_GRIP_FLOOR`] at the fade angle.

use std::f32::consts::PI;

use super::by_speed;
use crate::car::{Chassis, Motion};

/// Lateral acceleration (m/s^2) for full aligning torque (1 g).
const LAT_ACCEL_FULL: f32 = 9.81;
/// Center of mass to front and rear axle, m: a fallback until the engine's wheel positions
/// have been read (`Chassis::axles`).
const FRONT_AXLE: f32 = 1.4;
const REAR_AXLE: f32 = 1.4;
/// Grip limit, lateral acceleration in m/s^2, the same for every car (how it was chosen:
/// `docs/tasks/08-ffb/08.1-aligning-torque.md`).
const GRIP_LIMIT: f32 = 1.2 * LAT_ACCEL_FULL;
/// Rear slide: rear slip angle where it starts and reaches full (normal corners stay under
/// 2-3 deg, slides reach 8-40 deg).
const OVERSTEER_START_DEG: f32 = 4.0;
const OVERSTEER_FULL_DEG: f32 = 15.0;
/// Counter-steer in a rear slide: the pull toward the angle where the front wheels point the
/// way the car is going, `COUNTER_GAIN` with the rear fully sliding and the wheels
/// `COUNTER_FULL_DEG` away from that angle; none once they point along the slide.
const COUNTER_GAIN: f32 = 0.5;
const COUNTER_FULL_DEG: f32 = 8.0;
/// The pull is full at this share of a full rear slide (9.5 deg of rear slip).
const COUNTER_SLIDE: f32 = 0.5;
/// The rear's slip angle minus the fronts', degrees: no pull below the first, all of it from
/// the second.
const COUNTER_EXCESS_DEG: (f32, f32) = (-2.0, 2.0);
/// Share of the torque from mechanical trail (follows the lateral force, stays in a slide).
/// Small, so the drop at the grip limit is large.
const MECH_TRAIL: f32 = 0.1;
/// Aligning torque at 1 g with full trail, as a requested force (before the master gain).
const ALIGN_GAIN: f32 = 0.5;
/// Steering weight by car mass (setting `ffb.mass_weight`, the exponent): the steering
/// effects scale by (mass / `REFERENCE_MASS`)^exponent, within `MASS_WEIGHT_LIMITS`. The
/// reference is a mid-weight car.
const REFERENCE_MASS: f32 = 1500.0;
const MASS_WEIGHT_LIMITS: (f32, f32) = (0.7, 1.4);
/// Forward speeds (m/s) over which aligning torque and the slip cues fade in: lateral
/// acceleration and slip angles mean little near a stop.
const ALIGN_SPEEDS: (f32, f32) = (2.0, 6.0);
/// Yaw-rate smoothing time constant, s (the heading difference per tick is noisy).
const YAW_TAU: f32 = 0.05;
/// Speed along a tire (m/s) under which its slip angle isn't used: it means little near a stop.
const TIRE_SLIP_MIN_SPEED: f32 = 2.0;
/// Share of the steering weight left when the front tires slide fully (grip from the tires).
pub(super) const TIRE_GRIP_FLOOR: f32 = 0.3;
/// How fast a change in the tires' grip reaches the steering weight, s.
const TIRE_GRIP_TAU: f32 = 0.1;

/// The grip limit as reported, g.
pub(super) const GRIP_LIMIT_G: f32 = GRIP_LIMIT / LAT_ACCEL_FULL;

/// Brush-model pneumatic trail, as a fraction of its zero-slip value, when the tire makes
/// `grip_use` (0..1) of its peak force. Inverts F/F_max = 3x - 3x^2 + x^3 = 1 - (1-x)^3 to
/// x = 1 - (1 - grip_use)^(1/3), then trail = (1-x)^3 / (1 - x + x^2/3).
fn trail(grip_use: f32) -> f32 {
    let x = 1.0 - (1.0 - grip_use.clamp(0.0, 1.0)).cbrt();
    (1.0 - x).powi(3) / (1.0 - x + x * x / 3.0)
}

/// Steering torque for lateral acceleration `lat_accel` (m/s^2, right positive) with the car
/// using `grip_use` of its grip: lateral force (clamped at 1 g) times trail, mechanical share
/// constant. Pushes the wheel against the turn (positive = right), ±1 at 1 g.
pub fn aligning_torque(lat_accel: f32, grip_use: f32) -> f32 {
    let force = (lat_accel / LAT_ACCEL_FULL).clamp(-1.0, 1.0);
    -force * ((1.0 - MECH_TRAIL) * trail(grip_use) + MECH_TRAIL)
}

/// The front tires' slip angle, rad (size only): the ground speed across each front tire over
/// the speed along it, at its contact patch, weighted by its load. `None` when no front tire
/// on the ground rolls faster than [`TIRE_SLIP_MIN_SPEED`].
pub fn front_tire_slip(ch: &Chassis) -> Option<f32> {
    let (mut sum, mut weight) = (0.0, 0.0);
    for &w in ch.front_wheels() {
        let [along, across] = ch.ground_speed[w];
        if ch.contact[w]
            && along.is_finite()
            && across.is_finite()
            && along.abs() > TIRE_SLIP_MIN_SPEED
        {
            let load = if ch.load[w].is_finite() {
                ch.load[w].max(1.0)
            } else {
                1.0
            };
            sum += across.atan2(along.abs()) * load;
            weight += load;
        }
    }
    (weight > 0.0).then(|| (sum / weight).abs())
}

/// Steering weight left (1 = full, down to [`TIRE_GRIP_FLOOR`]) at front tire slip angle
/// `slip_deg`: full up to `peak_deg`, where the tires grip hardest, then falling in a straight
/// line to the floor at `fade_deg` (Hardwired's grip window).
/// The grip window for a car whose tires answer `scale` times as fast as the game's usual
/// (TweakDB `slipAngleCurveScale`; `None` = unknown, 1): both angles divided by it, within
/// half to twice. Unconfirmed in game, so behind the `ffb.tire_per_car` setting.
pub fn car_window((peak, fade): (f32, f32), scale: Option<f32>) -> (f32, f32) {
    let s = scale
        .filter(|s| s.is_finite() && *s > 0.0)
        .unwrap_or(1.0)
        .clamp(0.5, 2.0);
    (peak / s, fade / s)
}

pub fn tire_grip(slip_deg: f32, peak_deg: f32, fade_deg: f32) -> f32 {
    let slip = slip_deg.abs();
    if slip <= peak_deg {
        return 1.0;
    }
    let span = (fade_deg - peak_deg).max(0.5);
    (1.0 - (1.0 - TIRE_GRIP_FLOOR) * (slip - peak_deg) / span).max(TIRE_GRIP_FLOOR)
}

/// Grip in use (0..1) shown for front tire slip angle `slip_deg`, for the front buzz: it
/// reaches the buzz's start (0.85) at 80% of `peak_deg` and 1 at twice the peak.
pub fn grip_use_from_slip(slip_deg: f32, peak_deg: f32) -> f32 {
    if peak_deg <= 0.0 {
        return 0.0;
    }
    let x = slip_deg.abs() / peak_deg;
    if x <= 0.8 {
        0.85 * x / 0.8
    } else {
        (0.85 + 0.15 * (x - 0.8) / 1.2).min(1.0)
    }
}

/// How much the rear is sliding, from rear slip angle `rear_slip` (rad, positive when the rear
/// axle moves right): 0..1, signed the way the rear slides (the counter-steer direction).
pub fn rear_slide(rear_slip: f32) -> f32 {
    let deg = rear_slip.abs().to_degrees();
    let amount =
        ((deg - OVERSTEER_START_DEG) / (OVERSTEER_FULL_DEG - OVERSTEER_START_DEG)).clamp(0.0, 1.0);
    rear_slip.signum() * amount
}

/// The pull toward the slide's angle, as a requested force (right positive): in a rear slide
/// (`oversteer`, -1..1 from [`rear_slide`]) the front tires' own aligning torque turns them
/// toward where the car is going, against their slip angle `slip_angle` (rad, positive when
/// they point right of it). The rim follows the slide if left alone and goes quiet when the
/// driver has caught it; turning past the slide's angle pushes back.
pub fn counter_steer(slip_angle: Option<f32>, oversteer: f32, rear_slip_deg: f32) -> f32 {
    let Some(slip) = slip_angle.filter(|s| s.is_finite()) else {
        return 0.0;
    };
    let off = (-slip.to_degrees() / COUNTER_FULL_DEG).clamp(-1.0, 1.0);
    // Oversteer proper: the rear slides more than the fronts. In a fast corner taken on the
    // front tires (they slip more than the rear) there is nothing to catch.
    let excess = rear_slip_deg.abs() - slip.to_degrees().abs();
    let (none, full) = COUNTER_EXCESS_DEG;
    let rear_out = if excess.is_finite() {
        ((excess - none) / (full - none)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    COUNTER_GAIN * (oversteer.abs() / COUNTER_SLIDE).min(1.0) * off * rear_out
}

/// The steering weight factor for a car of `mass` kg (see `REFERENCE_MASS`); 1 for an
/// unknown mass or an exponent of 0. Heavier cars get heavier steering: aligning torque,
/// centering spring, damper and friction scale by it.
pub fn mass_weight(mass: f32, exponent: f32) -> f32 {
    if !(mass.is_finite() && mass > 0.0 && exponent > 0.0) {
        return 1.0;
    }
    (mass / REFERENCE_MASS)
        .powf(exponent)
        .clamp(MASS_WEIGHT_LIMITS.0, MASS_WEIGHT_LIMITS.1)
}

fn wrap_angle(a: f32) -> f32 {
    (a + PI).rem_euclid(2.0 * PI) - PI
}

/// The yaw rate, rad/s, right positive: the engine's when read, else from the heading change,
/// smoothed. Tracked whether or not the gate is open.
#[derive(Default)]
pub(super) struct YawRate {
    last_heading: Option<f32>,
    rate: f32,
}

impl YawRate {
    pub(super) fn update(
        &mut self,
        motion: Option<Motion>,
        chassis: Option<Chassis>,
        dt: f32,
    ) -> f32 {
        match motion {
            Some(m) => {
                if let Some(last) = self.last_heading
                    && dt > 0.0
                {
                    let raw = -wrap_angle(m.heading - last) / dt;
                    self.rate += (raw - self.rate) * (dt / (YAW_TAU + dt));
                }
                self.last_heading = Some(m.heading);
            }
            None => {
                self.last_heading = None;
                self.rate = 0.0;
            }
        }
        if let (Some(ch), Some(_)) = (chassis, motion) {
            self.rate = -ch.yaw_rate;
        }
        self.rate
    }
}

/// The steering weight from the tires' grip ([`tire_grip`]), eased in over [`TIRE_GRIP_TAU`]
/// so it doesn't step.
pub(super) struct TireWeight(f32);

impl Default for TireWeight {
    fn default() -> Self {
        TireWeight(1.0)
    }
}

impl TireWeight {
    /// `hold` (against a wall, a car on two wheels, no reading): full weight at once.
    pub(super) fn update(
        &mut self,
        tire_slip: Option<f32>,
        (peak, fade): (f32, f32),
        hold: bool,
        dt: f32,
    ) -> f32 {
        match tire_slip.filter(|_| peak > 0.0 && !hold) {
            Some(slip) => {
                let grip = tire_grip(slip.to_degrees(), peak, fade);
                self.0 += (grip - self.0) * (dt / TIRE_GRIP_TAU).min(1.0);
            }
            None => self.0 = 1.0,
        }
        self.0
    }
}

/// The car's cornering this frame.
pub(super) struct Cornering {
    /// Front slip angle, rad (`None` without motion or a road-wheel angle).
    pub slip_angle: Option<f32>,
    /// Aligning torque as a requested force, before its switch.
    pub aligning: f32,
    /// Rear slide, -1..1 ([`rear_slide`], faded in with speed).
    pub oversteer: f32,
    pub grip_use: f32,
    /// Rear slip angle, degrees (NaN when not moving forward).
    pub rear_slip: f32,
}

/// Slip angles, grip in use and aligning torque from the car's motion and `yaw_rate`
/// (rad/s, right positive). Forward only; no aligning torque with the front wheels off the
/// ground (`front_off`). With a `tire_slip` (rad, [`front_tire_slip`]) and `tire_window`'s
/// peak angle above 0 (degrees: peak, fade), the weight follows the tires ([`tire_grip`],
/// passed in smoothed as `tire_weight`); else the brush trail at the lateral acceleration's
/// share of one fixed limit.
#[allow(clippy::too_many_arguments)]
pub(super) fn cornering(
    motion: Option<Motion>,
    road_wheel: Option<f32>,
    yaw_rate: f32,
    axles: Option<(f32, f32)>,
    front_off: bool,
    mass_weight: f32,
    tire_slip: Option<f32>,
    tire_window: (f32, f32),
    tire_weight: f32,
) -> Cornering {
    let (front_axle, rear_axle) = axles.unwrap_or((FRONT_AXLE, REAR_AXLE));
    // Front slip angle: where the front tires point minus where the front axle goes.
    let slip_angle = match (motion, road_wheel) {
        (Some(m), Some(delta)) if m.v_x > 0.5 => {
            Some(delta - (m.v_y + front_axle * yaw_rate).atan2(m.v_x))
        }
        _ => None,
    };
    let mut out = Cornering {
        slip_angle,
        aligning: 0.0,
        oversteer: 0.0,
        grip_use: 0.0,
        rear_slip: f32::NAN,
    };
    // Lateral acceleration (steady-state part, v_x * yaw rate: smooth, and zero going
    // straight), the grip in use, and the rear axle's slip angle.
    if let Some(m) = motion.filter(|m| m.v_x > 0.5) {
        let lat_accel = m.v_x * yaw_rate;
        let rear = (m.v_y - rear_axle * yaw_rate).atan2(m.v_x);
        let from_tires = tire_slip.filter(|_| tire_window.0 > 0.0);
        out.grip_use = match from_tires {
            Some(slip) => grip_use_from_slip(slip.to_degrees(), tire_window.0),
            None => (lat_accel.abs() / GRIP_LIMIT).min(1.0),
        };
        let fade_in = by_speed(m.v_x, (0.0, 1.0), ALIGN_SPEEDS);
        // Nothing to align against with the front wheels off the ground.
        if !front_off {
            let torque = match from_tires {
                // The lateral force (clamped at 1 g) at the tires' own weight.
                Some(_) => -(lat_accel / LAT_ACCEL_FULL).clamp(-1.0, 1.0) * tire_weight,
                None => aligning_torque(lat_accel, out.grip_use),
            };
            out.aligning = ALIGN_GAIN * torque * fade_in * mass_weight;
        }
        out.oversteer = rear_slide(rear) * fade_in;
        out.rear_slip = rear.to_degrees();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car::test_chassis;

    #[test]
    fn counter_steer_pulls_toward_the_slides_angle() {
        // Rear sliding fully, wheels held straight while the car goes 12 deg to the right
        // of where they point (slip -12 deg): the full pull, to the right.
        let slip = Some((-12.0_f32).to_radians());
        assert!((counter_steer(slip, 1.0, 30.0) - COUNTER_GAIN).abs() < 1e-5);
        assert!((counter_steer(slip, -1.0, 30.0) - COUNTER_GAIN).abs() < 1e-5);
        // Half the slide, half the pull; caught (wheels along the slide): none.
        assert!((counter_steer(slip, 0.25, 30.0) - 0.5 * COUNTER_GAIN).abs() < 1e-5);
        assert_eq!(counter_steer(Some(0.0), 1.0, 30.0), 0.0);
        // Turned past it: pushed back. No rear slide, or no reading: none.
        assert!(counter_steer(Some(6.0_f32.to_radians()), 1.0, 30.0) < -0.1);
        assert_eq!(counter_steer(slip, 0.0, 30.0), 0.0);
        assert_eq!(counter_steer(None, 1.0, 30.0), 0.0);
        // The fronts slipping more than the rear (a fast corner on the front tires): none;
        // the same either side: half.
        assert_eq!(counter_steer(slip, 1.0, 9.0), 0.0);
        assert!((counter_steer(slip, 1.0, 12.0) - 0.5 * COUNTER_GAIN).abs() < 1e-5);
        assert_eq!(counter_steer(slip, 1.0, f32::NAN), 0.0);
    }

    #[test]
    fn front_tire_slip_from_ground_speeds() {
        let mut ch = test_chassis([0.0; 2], true);
        // 20 m/s along, 2 m/s across: atan(0.1) = 5.71 deg, on both fronts.
        ch.ground_speed = [[20.0, 2.0], [20.0, 2.0], [20.0, 0.0], [20.0, 0.0]];
        let slip = front_tire_slip(&ch).unwrap();
        assert!((slip.to_degrees() - 5.71).abs() < 0.01);
        // Weighted by load: the loaded tire counts more.
        ch.ground_speed[1] = [20.0, 0.0];
        ch.load = [6000.0, 2000.0, 3700.0, 3700.0];
        let slip = front_tire_slip(&ch).unwrap();
        assert!((slip.to_degrees() - 5.71 * 0.75).abs() < 0.05);
        // Size only, whichever way across reads.
        ch.ground_speed[0] = [20.0, -2.0];
        assert!((front_tire_slip(&ch).unwrap().to_degrees() - 5.71 * 0.75).abs() < 0.05);
        // Reversing: the size of along is used.
        ch.ground_speed[0] = [-20.0, 2.0];
        assert!((front_tire_slip(&ch).unwrap().to_degrees() - 5.71 * 0.75).abs() < 0.05);
    }

    #[test]
    fn front_tire_slip_needs_a_rolling_front_tire_on_the_ground() {
        let mut ch = test_chassis([0.0; 2], true);
        ch.ground_speed = [[1.5, 1.0], [1.5, 1.0], [20.0, 5.0], [20.0, 5.0]];
        assert_eq!(front_tire_slip(&ch), None);
        ch.ground_speed[0] = [20.0, 1.0];
        ch.contact = [false, true, true, true];
        assert_eq!(front_tire_slip(&ch), None);
        ch.ground_speed[0] = [f32::NAN, 1.0];
        ch.contact[0] = true;
        assert_eq!(front_tire_slip(&ch), None);
    }

    #[test]
    fn tire_grip_is_full_to_the_peak_then_falls_to_the_floor() {
        assert_eq!(tire_grip(0.0, 12.0, 22.0), 1.0);
        assert_eq!(tire_grip(12.0, 12.0, 22.0), 1.0);
        assert!((tire_grip(17.0, 12.0, 22.0) - 0.65).abs() < 1e-5);
        assert!((tire_grip(22.0, 12.0, 22.0) - TIRE_GRIP_FLOOR).abs() < 1e-5);
        assert_eq!(tire_grip(40.0, 12.0, 22.0), TIRE_GRIP_FLOOR);
        assert_eq!(tire_grip(-17.0, 12.0, 22.0), tire_grip(17.0, 12.0, 22.0));
        // The buzz's grip in use: its start at 80% of the peak, full at twice the peak.
        assert!((grip_use_from_slip(9.6, 12.0) - 0.85).abs() < 1e-5);
        assert_eq!(grip_use_from_slip(24.0, 12.0), 1.0);
        assert_eq!(grip_use_from_slip(5.0, 0.0), 0.0);
    }

    #[test]
    fn tire_weight_eases_in_and_holds() {
        let mut w = TireWeight::default();
        let slip = Some(22f32.to_radians());
        let first = w.update(slip, (12.0, 22.0), false, 0.016);
        assert!(first < 1.0 && first > 0.8, "{first}");
        for _ in 0..100 {
            w.update(slip, (12.0, 22.0), false, 0.016);
        }
        assert!((w.update(slip, (12.0, 22.0), false, 0.016) - TIRE_GRIP_FLOOR).abs() < 1e-3);
        // Held (a wall): full at once. Off: full.
        assert_eq!(w.update(slip, (12.0, 22.0), true, 0.016), 1.0);
        assert_eq!(w.update(slip, (0.0, 22.0), false, 0.016), 1.0);
    }

    fn moving(v_x: f32) -> Motion {
        Motion {
            v_x,
            v_y: 0.0,
            heading: 0.0,
            pitch: 0.0,
            roll: 0.0,
            world_velocity: [0.0; 3],
            forward: [1.0, 0.0],
            axes: Motion::flat_axes([1.0, 0.0]),
            in_air: false,
            wheel_slip: 0.0,
            collision_force: [0.0; 3],
        }
    }

    #[test]
    fn cornering_takes_grip_from_the_tires_when_it_can() {
        // 20 m/s with a 0.3 rad/s yaw rate: 6 m/s^2, half of the fixed limit.
        let lat = |tire_slip, peak, weight| {
            cornering(
                Some(moving(20.0)),
                Some(0.0),
                0.3,
                None,
                false,
                1.0,
                tire_slip,
                (peak, 22.0),
                weight,
            )
        };
        let from_lat = lat(None, 12.0, 1.0);
        assert!((from_lat.grip_use - 6.0 / GRIP_LIMIT).abs() < 1e-5);
        // Gripping (under the peak): the full lateral force, heavier than the brush trail.
        let gripping = lat(Some(5f32.to_radians()), 12.0, 1.0);
        assert!((gripping.aligning.abs() - ALIGN_GAIN * 6.0 / LAT_ACCEL_FULL).abs() < 1e-5);
        assert!(gripping.aligning.abs() > from_lat.aligning.abs());
        // Sliding: the weight passed in scales it, at the same lateral acceleration.
        let sliding = lat(Some(25f32.to_radians()), 12.0, TIRE_GRIP_FLOOR);
        assert_eq!(sliding.grip_use, 1.0);
        assert!((sliding.aligning / gripping.aligning - TIRE_GRIP_FLOOR).abs() < 1e-5);
        // Peak angle 0 turns it off.
        let off = lat(Some(25f32.to_radians()), 0.0, TIRE_GRIP_FLOOR);
        assert_eq!(off.grip_use, from_lat.grip_use);
        assert_eq!(off.aligning, from_lat.aligning);
    }

    #[test]
    fn mass_weight_scales_and_clamps() {
        assert_eq!(mass_weight(1500.0, 0.5), 1.0);
        assert!((mass_weight(1930.0, 0.5) - 1.134).abs() < 0.001);
        assert!((mass_weight(960.0, 0.5) - 0.8).abs() < 0.001);
        // Clamped at both ends.
        assert_eq!(mass_weight(200.0, 1.0), MASS_WEIGHT_LIMITS.0);
        assert_eq!(mass_weight(9000.0, 1.0), MASS_WEIGHT_LIMITS.1);
        // Off, or unknown mass: unchanged.
        assert_eq!(mass_weight(1930.0, 0.0), 1.0);
        assert_eq!(mass_weight(f32::NAN, 0.5), 1.0);
        assert_eq!(mass_weight(0.0, 0.5), 1.0);
    }
}
