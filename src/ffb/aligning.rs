//! Aligning torque and slip (`docs/tasks/08-ffb/08.1-aligning-torque.md`): lateral
//! acceleration times the brush model's trail at the grip in use, so the wheel goes light near
//! the limit; and the slip angles that drive the slip cues.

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

/// How much the rear is sliding, from rear slip angle `rear_slip` (rad, positive when the rear
/// axle moves right): 0..1, signed the way the rear slides (the counter-steer direction).
pub fn rear_slide(rear_slip: f32) -> f32 {
    let deg = rear_slip.abs().to_degrees();
    let amount =
        ((deg - OVERSTEER_START_DEG) / (OVERSTEER_FULL_DEG - OVERSTEER_START_DEG)).clamp(0.0, 1.0);
    rear_slip.signum() * amount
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
/// ground (`front_off`).
pub(super) fn cornering(
    motion: Option<Motion>,
    road_wheel: Option<f32>,
    yaw_rate: f32,
    axles: Option<(f32, f32)>,
    front_off: bool,
    mass_weight: f32,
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
        out.grip_use = (lat_accel.abs() / GRIP_LIMIT).min(1.0);
        let fade_in = by_speed(m.v_x, (0.0, 1.0), ALIGN_SPEEDS);
        // Nothing to align against with the front wheels off the ground.
        if !front_off {
            out.aligning =
                ALIGN_GAIN * aligning_torque(lat_accel, out.grip_use) * fade_in * mass_weight;
        }
        out.oversteer = rear_slide(rear) * fade_in;
        out.rear_slip = rear.to_degrees();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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
