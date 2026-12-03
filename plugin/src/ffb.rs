//! Force feedback: the effects, the safety gate and output shaping (docs/tasks/08-ffb/08.10
//! and 08.9), in two stages (docs/design/ffb/model.md#update-rate). [`Ffb::effects`] runs each
//! game frame and computes the effects from the car into a [`Target`]; the device thread
//! (device.rs) runs a [`Shaper`] on the latest target at its own rate, against the wheel's
//! position read that device tick: the gate, the fade-in, the slew limit, the gain and the
//! soft lock. Every force goes through the shaper before it reaches the wheel. A target older
//! than [`WATCHDOG`] closes the gate, so a stopped or hung game loop can't leave a force on.
//!
//! Gate (docs/design/ffb/safety.md): the force is zero unless the wheel is open, the game window
//! is focused, the player drives a car, the kill switch is off, the game isn't in a menu,
//! slowed down (radial menu, scanner) or in photo mode, and the game updated that car's driving inputs within
//! [`WATCHDOG`]. The watchdog uses the `UpdateVehicleCameraInput` detour (vehicle_input.rs),
//! which stops in the pause menu and while loading but not in photo mode or the hub menus
//! (map, inventory...) or slowed time, hence the separate menu / slowed / photo mode check (the time system's paused state
//! isn't used: it reads true while driving). After any closed state the force fades back
//! in over [`FADE_IN`].
//!
//! Shaping (docs/design/ffb/model.md#output-shaping): clamp to ±1 (counted as clipping), lift
//! small forces past the G923's weak zone near zero (setting `ffb.min_force`) with a ramp
//! through center ([`shape`]), limit the slew rate, then apply the master gain and the fade.
//!
//! Car state (task 10): when the engine's chassis is readable (`wheel_phys::Chassis`), the
//! yaw rate, the front road-wheel angle, the wheels' ground contact and the axle distances
//! come from it; otherwise from estimates (heading change, commanded angle, `IsInAir`,
//! 1.4 m axles).
//!
//! Aligning torque (docs/tasks/08-ffb/08.1, brush model): torque = lateral force x trail. The
//! lateral force comes from the car's measured lateral acceleration (v_x * yaw rate). The
//! trail is the brush model's pneumatic trail at the grip in use: lateral acceleration over
//! a fixed grip limit, so the wheel goes light as the car nears the limit (understeer),
//! plus a small constant mechanical-trail share. A requested force (so it gets the shaping
//! above).
//!
//! Slip vibration (docs/tasks/08-ffb/08.7): the device's sine effect, a fine buzz as the car
//! nears its grip limit and a coarser rumble when the rear slides. A steady oversteer pull
//! was tried first; at the limit it pushed the same way the aligning torque let go, so the
//! two cancelled and neither was felt (task 08.1 result).
//!
//! Earlier versions took the trail from a front slip angle estimated from the commanded
//! road-wheel angle; the game turns far less than commanded, so that estimate followed the
//! wheel angle, not grip (task 08.1 result). The slip angle is still computed for the CSV.
//!
//! Impacts (docs/tasks/08-ffb/08.6): a hit shows up as a jump in the car's world velocity
//! within one tick (over 1 m/s; normal driving stays under about 0.4; ticks over 50 ms,
//! frame hitches, aren't checked). Its sideways part
//! jolts the wheel toward the side that was hit (a front wheel hitting something is yanked
//! that way), as a decaying pulse added after the slew limit like the soft lock, capped at
//! [`IMPACT_GAIN`]. Any hit, and landing after a jump, also gives a short low thump on the
//! vibration effect. In the air the aligning torque goes to zero and the spring drops.
//!
//! Road texture (docs/tasks/08-ffb/08.5): the front wheels' damper force, from the engine's
//! wheel data, minus its 0.05 s average is the bumps. Over about 2,000 N a 30 Hz vibration starts
//! (full at 8,000 N, strength 0.12), faded in with speed; each front surface material also sets a
//! steady texture floor (`SURFACES`; unknown ones go to the triage file), and the larger of the two
//! plays; it only plays when no slip cue is active, and the impact thump replaces it. Off in the
//! air (only wheels on the ground count).
//!
//! Stall (task 9): while the manual gearbox has stalled the engine, an 8 Hz shudder
//! (`STALL_VIB`) on the same vibration effect; a strict-clutch stop stall goes quiet once
//! the car has stopped (`Conditions::stall_shudder`).
//!
//! Engine and drivetrain (docs/tasks/08-ffb/08.8): a faint engine buzz whose strength and
//! pitch rise with RPM (from the vehicle blackboard via CET; setting `ffb.engine_buzz`, on by
//! default), played when no other vibration cue is, or over a weaker road texture; and a short pulse when the engaged
//! gear changes while moving (setting `ffb.shift_kick`). Neutral in between doesn't count, so
//! 2-N-3 on the H-shifter is one shift.
//!
//! Rev limiter (task 08.8): at the top of the RPM range, a steady shudder like the stall's
//! but faster (`LIMITER_VIB`), on the same vibration effect.
//!
//! Wheelspin (docs/tasks/08-ffb/08.7): the game's wheel slip (`IsSkidding` searched over
//! thresholds) while on the throttle gives a 25 Hz vibration. Lock-up isn't detectable: the
//! same signal reads 0 under hard braking (task 08.7 result).
//!
//! Base effects (docs/tasks/08-ffb/08.2-08.4), behind the same gate and fade:
//! - centering: the device spring, fading in with speed (sims cut spring force when parked
//!   because it oscillates), then handing over to aligning torque above 10 m/s;
//! - parking weight: the device friction, strongest at a standstill;
//! - damping: the device damper, a little stronger at a standstill, and stronger again at
//!   high speed (against the aligning torque's lag);
//! - soft lock: a constant-force wall past the steering range, full force within
//!   [`SOFT_LOCK_RAMP_DEG`], added after the gain (OpenFFBoard's endstop pattern) and not slewed;
//! - high-speed centering: a constant-force pull toward center from the rim position, computed
//!   on the device thread (no game-frame lag). It fades in as the spring hands over to aligning
//!   torque and saturates past [`CENTER_SAT_DEG`]. It stands in for real aligning torque's
//!   small-angle part, which the lateral-acceleration torque misses (zero going straight, and
//!   about 100 ms late). It doesn't fade with the grip in use: that reads 1 in a spin too
//!   (yaw rate), and the first version let go of the wheel at 90 degrees there (08.2 result);
//! - high-speed damper: a constant-force drag against the rim's speed, also on the device
//!   thread (the speed from the 500/s positions), fading in with the centering. With the
//!   centering and the late aligning torque, the released wheel otherwise swung past center
//!   further each time (about 1 Hz, to 90 degrees at 29 m/s); the device damper alone was too
//!   weak;
//! - the frame's request (aligning torque) fades while the rim turns fast
//!   ([`ALIGN_FADE_SPEED`]): it's built from the car's yaw, about 100 ms behind the rim, so on
//!   a fast swing it pushes with the rim, not against it. Device traces of released swerves
//!   showed it doing positive work on every swing (08.2 result).
//!
//! The device effects run in the wheel's firmware; we only set their strength each device
//! tick.
//!
//! Exploratory: constants in the code. Only the master gain (`Conditions::gain`) and the engine
//! buzz and shift kick strengths are settings (the Mod Settings page,
//! docs/using/settings.md), plus an on/off switch per [`Category`]; tuning is paused.

use std::f32::consts::PI;
use std::time::{Duration, Instant};

use crate::vehicle_input::Motion;

/// No player-vehicle input update for this long closes the gate.
const WATCHDOG: Duration = Duration::from_millis(100);
/// Time to fade from zero to full force after the gate opens.
const FADE_IN: Duration = Duration::from_millis(500);
/// Requests up to this size ramp linearly from zero up to the lifted force (see [`shape`]),
/// so the minimum force (setting `ffb.min_force`, `m` in the FFB model) has no step at
/// center: ±0.01 of noise gives ±0.02 out, not ±0.05 (2026-11-30; was a step at 0.01).
const MIN_FORCE_RAMP: f32 = 0.04;
/// Largest output change per second (the model's 0.15 per tick at about 60 Hz).
const SLEW_PER_SECOND: f32 = 9.0;

/// Degrees past the steering range to reach full wall force (OpenFFBoard: about 10°).
const SOFT_LOCK_RAMP_DEG: f32 = 10.0;
/// Wall force at the end of the ramp.
const SOFT_LOCK_FORCE: f32 = 1.0;
/// High-speed centering: the pull at saturation, at full strength (setting
/// `ffb.centering` 1, mass weight 1, no grip in use).
const CENTER_FORCE: f32 = 0.3;
/// Speeds over which the centering fades in (m/s): the same as the spring handover.
const CENTER_SPEEDS: (f32, f32) = (10.0, 20.0);
/// Rim angle (degrees from center) where the centering is at 76% (tanh 1) of its pull; it
/// is close to linear inside that.
const CENTER_SAT_DEG: f32 = 40.0;
/// High-speed damper: force per rim degree per second at full strength (setting
/// `ffb.centering_damper` 1, mass weight 1), about 0.4 of critical damping for the centering
/// on the G923's rim (inertia estimated from the 2026-11-30 release), and its cap.
const SPEED_DAMPER: f32 = 0.0009;
const SPEED_DAMPER_MAX: f32 = 0.8;
/// Rim speed (deg/s) at which the frame's request is halved; a quarter at twice that.
/// Ordinary steering stays well under it (median about 30 deg/s at speed).
const ALIGN_FADE_SPEED: f32 = 200.0;
/// Flat tires are noisier (owner): the road texture and wheelspin vibrations are this much
/// stronger with any tire flat.
const FLAT_NOISE: f32 = 1.4;

/// Autodrive: the rim follows the tires like a hand-off wheel. The pull per unit of rim
/// position error (position ±1 is half the rotation), its cap, and the damping per rim degree
/// per second (about critical for the rim's estimated inertia, untested).
const FOLLOW_STIFFNESS: f32 = 5.0;
const FOLLOW_MAX: f32 = 0.75;
const FOLLOW_DAMPER: f32 = 0.0015;
/// Smoothing of the rim speed from the device positions, s.
const RIM_SPEED_TAU: f32 = 0.015;

/// Device effect strengths (0..1 of the device maximum) parked → moving, and the speeds
/// (m/s) over which they blend. First guesses, to tune by feel.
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
/// feeds a 1.4 Hz wheel oscillation at 30+ m/s (task 08.1 result); damping on the wheel
/// itself has no lag and cancels that.
const DAMPER_HIGH_SPEED: (f32, f32) = (0.0, 0.2);
const DAMPER_HIGH_SPEEDS: (f32, f32) = (15.0, 35.0);

/// Lateral acceleration (m/s^2) for full aligning torque (1 g).
const LAT_ACCEL_FULL: f32 = 9.81;
/// Center of mass to front and rear axle, m: a fallback until the engine's wheel positions
/// have been read (`wheel_phys::Chassis::axles`).
const FRONT_AXLE: f32 = 1.4;
const REAR_AXLE: f32 = 1.4;
/// Grip limit, lateral acceleration in m/s^2: the 95th percentile of v_x * yaw rate in
/// three recorded drives with the rear gripping (rear slip under 2 deg). Learning it per car
/// from the max didn't work: both v_x * yaw rate and the velocity-derived lateral
/// acceleration spike to 2-4 g in slaloms, slides and bumps. Per car later (Phase 1 config).
const GRIP_LIMIT: f32 = 1.2 * LAT_ACCEL_FULL;
/// Rear slide: rear slip angle where it starts and reaches full (normal corners stay under
/// 2-3 deg, slides reach 8-40 deg).
const OVERSTEER_START_DEG: f32 = 4.0;
const OVERSTEER_FULL_DEG: f32 = 15.0;
/// Slip vibration: grip in use where the front buzz starts (full at 1.0), its strength and
/// frequency; the rear rumble's strength and frequency.
const FRONT_VIB_START: f32 = 0.85;
const FRONT_VIB: f32 = 0.15;
const FRONT_VIB_HZ: f32 = 40.0;
const REAR_VIB: f32 = 0.25;
const REAR_VIB_HZ: f32 = 15.0;
/// Share of the torque from mechanical trail (follows the lateral force, stays in a slide).
/// Small, so the drop at the grip limit is large (0.25 hid it).
const MECH_TRAIL: f32 = 0.1;
/// Aligning torque at 1 g with full trail, as a requested force (before the master gain).
const ALIGN_GAIN: f32 = 0.5;
/// Steering weight by car mass (setting `ffb.mass_weight`, the exponent): the steering
/// effects scale by (mass / `REFERENCE_MASS`)^exponent, within `MASS_WEIGHT_LIMITS`. The
/// reference is about the middle of the cars measured in task 10 (960, 1,750 and 1,930 kg).
const REFERENCE_MASS: f32 = 1500.0;
const MASS_WEIGHT_LIMITS: (f32, f32) = (0.7, 1.4);
/// Wheelspin: the game's wheel slip level where the vibration starts and is full (part
/// throttle reads 0.2-0.5, launches 0.75-1.0, real spin up to 5), the least throttle, and
/// the vibration's strength and frequency.
const SPIN_START: f32 = 1.5;
const SPIN_FULL: f32 = 5.0;
const SPIN_THROTTLE: f32 = 0.3;
const SPIN_VIB: f32 = 0.2;
const SPIN_HZ: f32 = 25.0;
/// Road texture (task 08.5): the front wheels' damper force minus its short average (time
/// constant `ROAD_TAU`, s; 0.3 let weight transfer under braking through) is the bumps. Its size (N) where the buzz starts and is full
/// (its mean is about 430 on asphalt and 1,060 on concrete and dirt, p99 on rough ground
/// 7,000; replayed on a recording, 2,000 to 8,000 left asphalt nearly silent), the
/// strongest buzz (it only plays when no slip cue is active) and its frequency, and the
/// speed (m/s) over which it fades in (nothing to feel when parked).
const ROAD_TAU: f32 = 0.05;
const ROAD_MIN: f32 = 2000.0;
const ROAD_FULL: f32 = 8000.0;
const ROAD_VIB: f32 = 0.12;
const ROAD_HZ: f32 = 30.0;
/// The strength holds its peaks and decays with this time constant (s), so the 30 Hz tone's
/// amplitude doesn't change faster than its period.
const ROAD_HOLD: f32 = 0.1;
const ROAD_SPEEDS: (f32, f32) = (2.0, 8.0);
/// Per-surface texture floor (task 08.5 surface survey): the damper force follows the
/// ground's shape more than its material, so each material also gets a steady texture,
/// 0..1 of the road cue's full scale, fading in over `SURFACE_SPEEDS` (m/s). Names without
/// `.physmat`. A material not listed gets `SURFACE_UNKNOWN` and is written to the triage
/// file (triage.rs) to be given a value here.
const SURFACES: [(&str, f32); 27] = [
    // A light floor so smooth roads aren't dead (2026-11-29; was 0).
    ("asphalt", 0.08),
    // Running people over: the impact cues cover it.
    ("character_flesh", 0.0),
    // Most of a drive, including roads at speed.
    ("default_material", 0.08),
    ("concrete", 0.1),
    ("fabrics", 0.1),
    ("paper", 0.15),
    ("tiles", 0.15),
    ("cardboard", 0.2),
    ("plastic", 0.2),
    ("plastic_electronics", 0.2),
    // Seen around a wall crash: probably scraping along a wall.
    ("plaster", 0.2),
    ("trash", 0.2),
    ("trash_bag", 0.2),
    ("metal", 0.25),
    ("metal_heavypiercable", 0.25),
    ("metal_hollow", 0.25),
    ("metal_painted", 0.25),
    ("metal_techpiercable", 0.25),
    ("metal_transparent", 0.25),
    // Probably driving over other cars.
    ("metal_car", 0.3),
    ("vehicle_chassis", 0.3),
    ("grass", 0.35),
    ("stone", 0.4),
    ("dirt", 0.45),
    ("metal_catwalk", 0.5),
    ("mud", 0.5),
    ("sand", 0.55),
];
const SURFACE_UNKNOWN: f32 = 0.2;
const SURFACE_SPEEDS: (f32, f32) = (2.0, 15.0);
/// Impacts: world-velocity change in one tick (m/s) that counts as a hit (normal driving
/// p99 0.42, impacts 1.9-7.1 in task 5), and the change for full strength.
const IMPACT_DV_MIN: f32 = 1.0;
const IMPACT_DV_FULL: f32 = 6.0;
/// Longest tick (s) checked for hits: the thresholds are per tick, so over a frame hitch
/// ordinary cornering or braking would pass them (1 g over 120 ms is 1.2 m/s).
const IMPACT_DT_MAX: f32 = 0.05;
/// Largest jolt (force, after the master gain; kept well below full scale for thumbs), and
/// its decay time constant, s.
const IMPACT_GAIN: f32 = 0.6;
const IMPACT_TAU: f32 = 0.08;
/// Thump on the vibration effect: strength, frequency, decay time constant (s).
const THUMP_GAIN: f32 = 0.4;
const THUMP_HZ: f32 = 10.0;
const THUMP_TAU: f32 = 0.12;
/// Stalled engine (manual gearbox, gearbox.rs): a steady low shudder until the driver shifts down.
const STALL_VIB: f32 = 0.25;
const STALL_HZ: f32 = 8.0;
/// Rev limiter (task 08.8): RPM fraction where the shudder starts (steady, like the stall's,
/// at a higher frequency), its strength and frequency. 0.93: a car held at the limiter in 1st
/// read 8,600 rpm (task 9 write test 2), 95% of the fallback 800-9,000 range.
const LIMITER_START: f32 = 0.93;
const LIMITER_VIB: f32 = 0.2;
const LIMITER_HZ: f32 = 18.0;
/// Engine buzz (task 08.8): strength and frequency at idle and at max RPM, linear in the RPM
/// fraction between; times the `ffb.engine_buzz` setting.
const ENGINE_VIB: (f32, f32) = (0.02, 0.05);
const ENGINE_HZ: (f32, f32) = (25.0, 60.0);
/// Shift kick (task 08.8): least speed (m/s; selecting a gear at a standstill gives none), the
/// pulse's strength (times the `ffb.shift_kick` setting), frequency and decay time constant (s).
const SHIFT_MIN_SPEED: f32 = 1.0;
const SHIFT_VIB: f32 = 0.3;
const SHIFT_HZ: f32 = 12.0;
const SHIFT_TAU: f32 = 0.06;
/// Vibration below this counts as none: the engine buzz plays under it, and the decaying
/// thump and shift kick are cut to 0 there (an exponential decay never reaches 0, and its
/// tail would keep the buzz off for seconds).
const CUE_FLOOR: f32 = 1e-3;
/// Landing: least time in the air (s), and the downward speed (m/s) for a full thump.
const AIR_TIME_MIN: f32 = 0.15;
const LANDING_VZ_FULL: f32 = 6.0;
/// Spring left while in the air (fraction).
const AIR_SPRING: f32 = 0.3;
/// Forward speeds (m/s) over which aligning torque and the slip cues fade in: lateral
/// acceleration and slip angles mean little near a stop.
const ALIGN_SPEEDS: (f32, f32) = (2.0, 6.0);
/// Yaw-rate smoothing time constant, s (the heading difference per tick is noisy).
const YAW_TAU: f32 = 0.05;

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

/// The minimum-force curve on a request `t` in -1..=1: past [`MIN_FORCE_RAMP`],
/// `m + (1 - m)|t|` (small forces lifted past the weak zone, full scale unchanged); below
/// it, a straight line from 0 to that value, so the curve is continuous through center.
fn shape(t: f32, m: f32) -> f32 {
    let a = t.abs();
    let lifted = |a: f32| m + (1.0 - m) * a;
    let v = if a < MIN_FORCE_RAMP {
        lifted(MIN_FORCE_RAMP) * a / MIN_FORCE_RAMP
    } else {
        lifted(a)
    };
    t.signum() * v
}

/// Engine buzz at `rpm_fraction` (0 idle .. 1 max RPM): strength (before the setting) and
/// frequency, Hz.
fn engine_buzz(rpm_fraction: f32) -> (f32, f32) {
    let t = rpm_fraction.clamp(0.0, 1.0);
    (
        ENGINE_VIB.0 + (ENGINE_VIB.1 - ENGINE_VIB.0) * t,
        ENGINE_HZ.0 + (ENGINE_HZ.1 - ENGINE_HZ.0) * t,
    )
}

fn wrap_angle(a: f32) -> f32 {
    (a + PI).rem_euclid(2.0 * PI) - PI
}

/// `parked` below `speeds.0`, `moving` above `speeds.1`, linear between.
/// The steering weight factor for a car of `mass` kg (see [`REFERENCE_MASS`]); 1 for an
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

fn by_speed(speed: f32, (parked, moving): (f32, f32), (from, to): (f32, f32)) -> f32 {
    let t = ((speed.abs() - from) / (to - from)).clamp(0.0, 1.0);
    parked + (moving - parked) * t
}

/// The texture floor under the front wheels on the ground (the rougher one; a motorcycle's one front wheel), 0..1, from
/// `SURFACES`; an unlisted material gets `SURFACE_UNKNOWN` and goes to the triage file.
fn front_surface(surfaces: &[String; 2], chassis: Option<crate::wheel_phys::Chassis>) -> f32 {
    let Some(ch) = chassis else {
        return 0.0;
    };
    ch.front_wheels()
        .iter()
        .copied()
        .filter(|&w| ch.contact[w] && !surfaces[w].is_empty())
        .map(|w| {
            surface_texture(&surfaces[w]).unwrap_or_else(|| {
                crate::triage::report("surface", &surfaces[w], || {
                    format!("unknown surface material: road texture uses {SURFACE_UNKNOWN}; give it a value in ffb::SURFACES")
                });
                SURFACE_UNKNOWN
            })
        })
        .fold(0.0, f32::max)
}

/// A surface material's texture floor (`SURFACES`), by name with or without `.physmat`.
fn surface_texture(name: &str) -> Option<f32> {
    let name = name.strip_suffix(".physmat").unwrap_or(name);
    SURFACES.iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
}

/// Soft-lock force at wheel `position` (±1, right positive) with the wall at ±`lock`, on a
/// wheel of `rotation_deg` lock to lock: zero inside, pushing back toward center past it.
fn soft_lock(position: f32, lock: f32, rotation_deg: f32) -> f32 {
    let past = position.abs() - lock;
    if past <= 0.0 {
        return 0.0;
    }
    -position.signum()
        * SOFT_LOCK_FORCE
        * (past / (SOFT_LOCK_RAMP_DEG / (rotation_deg / 2.0))).min(1.0)
}

/// High-speed centering for a wheel at `position` (±1 over the half rotation): a pull toward
/// center of up to `strength`, near linear within [`CENTER_SAT_DEG`] of center.
fn centering(position: f32, strength: f32, rotation_deg: f32) -> f32 {
    -strength * (position * rotation_deg / 2.0 / CENTER_SAT_DEG).tanh()
}

/// The vibration cue playing (one at a time), for the HUD: its number is exported.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cue {
    None = 0,
    FrontBuzz,
    RearRumble,
    Wheelspin,
    Thump,
    Stall,
    Limiter,
    Road,
    Shift,
    Engine,
}

/// Why the gate is closed, or [`Gate::Open`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gate {
    Open = 0,
    NoWheel = 1,
    Unfocused = 2,
    NotDriving = 3,
    /// The game stopped updating the car's inputs (pause, menu, photo mode, loading...).
    Watchdog = 4,
    Killed = 5,
    /// Time is slowed, the UI says a menu is open, or photo mode is on.
    Paused = 6,
}

impl Gate {
    pub fn name(self) -> &'static str {
        match self {
            Gate::Open => "open",
            Gate::NoWheel => "no wheel",
            Gate::Unfocused => "unfocused",
            Gate::NotDriving => "not driving",
            Gate::Watchdog => "watchdog (car not updated)",
            Gate::Killed => "killed (Pause or the FFB button)",
            Gate::Paused => "menu / slowed / photo mode",
        }
    }
}

/// A switchable FFB category, for testing effects one at a time (settings `ffb.fx.*`).
/// The discriminant is the bit in `Conditions::enabled`. `Settings::ffb_enabled` (settings.rs)
/// lists one switch per category in this order; its test pairs each switch with its category,
/// so adding or reordering one here fails there until both agree.
#[derive(Clone, Copy)]
pub enum Category {
    Aligning,
    SoftLock,
    Impact,
    Spring,
    Damper,
    Friction,
    FrontBuzz,
    RearRumble,
    Wheelspin,
    Thump,
    Road,
    Stall,
    Engine,
    Shift,
    Limiter,
    Centering,
}

impl Category {
    /// Every category on (the settings' default; checked by tests).
    #[cfg_attr(not(test), allow(dead_code))]
    pub const ALL_ON: u32 = (1 << (Category::Centering as u32 + 1)) - 1;

    /// Categories off on a motorcycle, whatever the settings: the car's tire model (aligning
    /// torque, and the front buzz from its grip limit, which a leaning bike reaches in ordinary
    /// corners) doesn't fit a bike. On the Arch they were at their cap on 13% of ticks and fired
    /// on 267 moving ticks (`telemetry-20261127-164155.csv`).
    pub const BIKE_OFF: [Category; 2] = [Category::Aligning, Category::FrontBuzz];

    /// `enabled` with the [`Self::BIKE_OFF`] categories cleared when on a motorcycle.
    pub fn for_vehicle(enabled: u32, bike: bool) -> u32 {
        if bike {
            Self::BIKE_OFF
                .iter()
                .fold(enabled, |mask, &c| mask & !(1 << c as u32))
        } else {
            enabled
        }
    }
}

/// What the gate needs to know this tick.
pub struct Conditions {
    /// The categories that are on, a bitmask of `Category`.
    pub enabled: u32,
    /// Master gain on the shaped force (`gain` in the FFB model; setting `ffb.gain`).
    pub gain: f32,
    /// Minimum force lifting small requests past the weak zone (setting `ffb.min_force`).
    pub min_force: f32,
    /// The wheel's lock-to-lock rotation, degrees (its profile or setting), for the soft lock.
    pub rotation_deg: f32,
    /// The wheel is open and the game focused. Read only by [`Ffb::update`] (tests): the
    /// device thread checks its own (device.rs).
    #[cfg_attr(not(test), allow(dead_code))]
    pub wheel: bool,
    #[cfg_attr(not(test), allow(dead_code))]
    pub focused: bool,
    pub driving: bool,
    /// A hub menu (via CET), slowed time or photo mode (not the time system's paused state).
    pub paused: bool,
    /// `vehicle_input`'s player-vehicle update counter; the watchdog watches it change.
    pub player_updates: u32,
    /// Wheel position, ±1 (right positive), if read this tick.
    pub position: Option<f32>,
    /// The car's forward speed, m/s.
    pub speed: f32,
    /// Soft-lock wall position (±, same scale as `position`), or `None` for no wall.
    pub lock: Option<f32>,
    /// The car's motion this tick, for aligning torque.
    pub motion: Option<Motion>,
    /// Throttle pedal, 0..1 (the wheel's pedal), for wheelspin.
    pub throttle: f32,
    /// The front road-wheel angle, rad, right positive: the engine's when `chassis` is read,
    /// else what the game is commanded to. `None` skips the front slip angle, a CSV
    /// diagnostic (unknown car lock, or not in direct mode).
    pub road_wheel: Option<f32>,
    /// The engine's chassis state (wheel_phys.rs): yaw rate, steering angles, wheel contact
    /// and axle distances. When `None`, the FFB falls back to estimates from `motion`.
    pub chassis: Option<crate::wheel_phys::Chassis>,
    /// The flat tires (bit 0 front left, 1 front right, 2 rear right, 3 rear left); 0 none.
    pub flat_tires: u8,
    /// Autodrive is steering: the rim position (same scale as `position`) that matches the
    /// front tires, for the wheel to be turned to. `None` otherwise.
    pub follow: Option<f32>,
    /// The front wheels' surface names (`physMaterial`, e.g. `dirt.physmat`; "" if none).
    pub surfaces: [String; 2],
    /// The manual gearbox has stalled the engine (gearbox.rs): no engine buzz or limiter.
    pub stalled: bool,
    /// Play the stall shudder (gearbox.rs; not for a stop stall once the car has stopped).
    pub stall_shudder: bool,
    /// The game's gear (-1 neutral, 0 reverse, 1.. forward; the vehicle blackboard), if known.
    pub gear: Option<i32>,
    /// RPM as a fraction of idle..max, `None` when unknown or the engine is off.
    pub rpm_fraction: Option<f32>,
    /// Engine buzz and shift kick strengths (settings `ffb.engine_buzz`, `ffb.shift_kick`).
    pub engine_buzz: f32,
    pub shift_kick: f32,
    /// High-speed centering and damper strengths (settings `ffb.centering`,
    /// `ffb.centering_damper`; 1 = designed level).
    pub centering: f32,
    pub centering_damper: f32,
    /// Steering weight for the car's mass ([`mass_weight`]; 1 = unchanged): scales aligning
    /// torque, spring, damper and friction.
    pub mass_weight: f32,
}

/// One tick's result, for the wheel, the overlay and the telemetry CSV.
#[derive(Clone, Copy, Debug)]
pub struct Output {
    /// Total requested force: aligning torque plus any extra request (tests).
    pub requested: f32,
    /// Front slip angle estimate, degrees (NaN when not computed).
    pub slip_angle: f32,
    /// Aligning torque part of `requested`.
    pub aligning: f32,
    /// Grip in use: lateral acceleration over the learned grip limit, 0..1.
    pub grip_use: f32,
    /// Grip limit used, g.
    pub grip_limit: f32,
    /// Rear slip angle, degrees (NaN when not computed).
    pub rear_slip: f32,
    /// Rear slide, -1..1, signed toward counter-steer (drives the rear rumble).
    pub oversteer: f32,
    /// Vibration strength (0..1, zero while the gate is closed) and frequency, Hz: slip, or
    /// an impact thump when that's stronger.
    pub vibration: f32,
    pub vibration_hz: f32,
    /// Which cue `vibration` is (None when nothing plays).
    pub cue: Cue,
    /// Road texture cue strength, 0..1 of its own full scale, after the speed fade-in and
    /// before the gate's fade.
    pub road: f32,
    /// The surface texture floor part of `road` (before the bumps are added in).
    pub surface: f32,
    /// Impact jolt part of `force` (after the fade), and the thump strength.
    pub impact: f32,
    pub thump: f32,
    /// The car is in the air.
    pub in_air: bool,
    /// Engine buzz and shift kick strengths, after their settings and switches (the engine
    /// buzz only counts when it is the cue playing).
    pub engine: f32,
    pub shift: f32,
    /// Rev limiter shudder strength (after its switch).
    pub limiter: f32,
    /// The game's wheel slip level, and how much of it counts as wheelspin (0..1).
    pub wheel_slip: f32,
    pub wheelspin: f32,
    /// Yaw rate, deg/s, right positive (the engine's, or smoothed from the heading).
    pub yaw_rate: f32,
    pub force: f32,
    pub gate: Gate,
    pub fade: f32,
    pub clipped: bool,
    /// The soft-lock part of `force` (after the fade).
    pub soft_lock: f32,
    /// The high-speed centering's pull, after the gain and the fade (before the minimum-force
    /// lift, which acts on the total).
    pub centering: f32,
    /// The high-speed damper's drag, after the gain and the fade (before the lift), and the
    /// rim speed it worked from, deg/s (right positive).
    pub speed_damper: f32,
    pub rim_speed: f32,
    /// Device effect strengths, 0..1 (zero while the gate is closed).
    pub spring: f32,
    pub damper: f32,
    pub friction: f32,
}

/// What the device stage ([`Shaper`]) needs from one game frame ([`Ffb::effects`]): the
/// effects computed from the car, before the gate, the slew limit, the gain and the fade.
/// The device thread (device.rs) shapes the latest one against the wheel's position at its
/// own rate.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    /// Total requested force (aligning torque plus any extra request), full scale ±1, unclamped.
    pub requested: f32,
    pub gain: f32,
    pub min_force: f32,
    pub rotation_deg: f32,
    /// Soft-lock wall position, `None` for no wall or the soft lock switched off.
    pub lock: Option<f32>,
    /// Autodrive: turn the rim to this position (±1 over the half rotation) instead of the
    /// aligning torque and centering.
    pub follow: Option<f32>,
    /// Impact jolt, after its switch.
    pub impact: f32,
    /// High-speed centering pull at saturation for this frame's speed, car mass and setting
    /// (0 when off); the device stage applies it to the rim position.
    pub center: f32,
    /// High-speed damper, force per rim degree per second (0 when off); the device stage
    /// applies it to the rim speed.
    pub damping: f32,
    /// The vibration cue playing, its strength and frequency, before the fade.
    pub vibration: f32,
    pub vibration_hz: f32,
    pub cue: Cue,
    /// Device effect strengths before the fade.
    pub spring: f32,
    pub damper: f32,
    pub friction: f32,
    pub gate: GateInputs,
    /// When the frame was computed: a target older than [`WATCHDOG`] closes the gate (the
    /// game loop stopped or hangs).
    pub at: Instant,
}

/// The game frame's part of the gate.
#[derive(Clone, Copy, Debug)]
pub struct GateInputs {
    pub driving: bool,
    pub paused: bool,
    pub player_updates: u32,
}

impl Conditions {
    fn gate_inputs(&self) -> GateInputs {
        GateInputs {
            driving: self.driving,
            paused: self.paused,
            player_updates: self.player_updates,
        }
    }
}

/// The device stage's result: what goes to the wheel. Merged into the frame's [`Output`]
/// for the CSV and the overlay ([`Output::apply`]).
#[derive(Clone, Copy, Debug)]
pub struct Shaped {
    pub force: f32,
    pub gate: Gate,
    pub fade: f32,
    pub clipped: bool,
    pub soft_lock: f32,
    pub centering: f32,
    pub speed_damper: f32,
    pub rim_speed: f32,
    /// How much of the frame's request is passed at this rim speed, 0..1.
    pub align_fade: f32,
    pub impact: f32,
    pub vibration: f32,
    pub vibration_hz: f32,
    pub cue: Cue,
    pub spring: f32,
    pub damper: f32,
    pub friction: f32,
}

impl Shaped {
    /// Zero everything, with `gate` saying why.
    pub fn closed(gate: Gate) -> Self {
        Shaped {
            force: 0.0,
            gate,
            fade: 0.0,
            clipped: false,
            soft_lock: 0.0,
            centering: 0.0,
            speed_damper: 0.0,
            rim_speed: 0.0,
            align_fade: 1.0,
            impact: 0.0,
            vibration: 0.0,
            vibration_hz: FRONT_VIB_HZ,
            cue: Cue::None,
            spring: 0.0,
            damper: 0.0,
            friction: 0.0,
        }
    }
}

impl From<Shaped> for Output {
    /// The device stage's values, every frame-stage value zero (NaN for the slip angles).
    fn from(s: Shaped) -> Self {
        let mut out = Output {
            requested: 0.0,
            slip_angle: f32::NAN,
            aligning: 0.0,
            grip_use: 0.0,
            grip_limit: 0.0,
            rear_slip: f32::NAN,
            oversteer: 0.0,
            vibration: 0.0,
            vibration_hz: 0.0,
            cue: Cue::None,
            road: 0.0,
            surface: 0.0,
            impact: 0.0,
            thump: 0.0,
            in_air: false,
            engine: 0.0,
            shift: 0.0,
            limiter: 0.0,
            wheel_slip: 0.0,
            wheelspin: 0.0,
            yaw_rate: 0.0,
            force: 0.0,
            gate: Gate::Open,
            fade: 0.0,
            clipped: false,
            soft_lock: 0.0,
            centering: 0.0,
            speed_damper: 0.0,
            rim_speed: 0.0,
            spring: 0.0,
            damper: 0.0,
            friction: 0.0,
        };
        out.apply(&s);
        out
    }
}

impl Output {
    /// Take the device stage's values. While the gate is closed the engine buzz, shift kick
    /// and limiter read 0 (not playing), like the vibration.
    pub fn apply(&mut self, s: &Shaped) {
        self.force = s.force;
        self.gate = s.gate;
        self.fade = s.fade;
        self.clipped = s.clipped;
        self.soft_lock = s.soft_lock;
        self.centering = s.centering;
        self.speed_damper = s.speed_damper;
        self.rim_speed = s.rim_speed;
        self.impact = s.impact;
        self.vibration = s.vibration;
        self.vibration_hz = s.vibration_hz;
        self.cue = s.cue;
        self.spring = s.spring;
        self.damper = s.damper;
        self.friction = s.friction;
        if s.gate != Gate::Open {
            (self.engine, self.shift, self.limiter) = (0.0, 0.0, 0.0);
        }
    }
}

/// The device stage: the gate, the fade-in, the slew limit, the gain and the soft lock, run
/// each device tick against the wheel's latest position.
pub struct Shaper {
    killed: bool,
    last_tick: Instant,
    last_player_updates: u32,
    last_update_seen: Option<Instant>,
    opened_at: Option<Instant>,
    shaped: f32,
    /// The rim: last position (±1) and its smoothed speed, deg/s.
    last_position: Option<f32>,
    rim_speed: f32,
}

impl Shaper {
    pub fn new() -> Self {
        Shaper {
            killed: false,
            last_tick: Instant::now(),
            last_player_updates: 0,
            last_update_seen: None,
            opened_at: None,
            shaped: 0.0,
            last_position: None,
            rim_speed: 0.0,
        }
    }

    /// Track the rim's speed, deg/s, from consecutive device positions (smoothed over
    /// [`RIM_SPEED_TAU`]); zero without a position.
    fn track_rim(&mut self, position: Option<f32>, rotation_deg: f32, dt: f32) -> f32 {
        match (position, self.last_position) {
            (Some(p), Some(last)) if dt > 0.0 => {
                let raw = (p - last) * rotation_deg / 2.0 / dt;
                self.rim_speed += (raw - self.rim_speed) * (dt / (RIM_SPEED_TAU + dt));
            }
            (None, _) => self.rim_speed = 0.0,
            _ => {}
        }
        self.last_position = position;
        self.rim_speed
    }

    /// The kill switch: while killed the force stays zero.
    pub fn set_killed(&mut self, killed: bool) {
        self.killed = killed;
    }

    fn gate(
        &mut self,
        g: &GateInputs,
        wheel: bool,
        focused: bool,
        at: Instant,
        now: Instant,
    ) -> Gate {
        if g.player_updates != self.last_player_updates {
            self.last_player_updates = g.player_updates;
            self.last_update_seen = Some(now);
        }
        let updated = self
            .last_update_seen
            .is_some_and(|t| now.saturating_duration_since(t) <= WATCHDOG);
        let fresh = now.saturating_duration_since(at) <= WATCHDOG;
        if self.killed {
            Gate::Killed
        } else if !wheel {
            Gate::NoWheel
        } else if !focused {
            Gate::Unfocused
        } else if !g.driving {
            Gate::NotDriving
        } else if g.paused {
            Gate::Paused
        } else if !updated || !fresh {
            Gate::Watchdog
        } else {
            Gate::Open
        }
    }

    /// Gate and shape `t` into the force to send, with the wheel's `position` (±1) read this
    /// device tick.
    pub fn shape(
        &mut self,
        t: &Target,
        position: Option<f32>,
        wheel: bool,
        focused: bool,
        now: Instant,
    ) -> Shaped {
        let dt = now.saturating_duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;
        // Tracked whether or not the gate is open, so opening it doesn't see a jump.
        let rim_speed = self.track_rim(position, t.rotation_deg, dt);
        let gate = self.gate(&t.gate, wheel, focused, t.at, now);
        if gate != Gate::Open {
            // Closed: zero at once (no slew down), and restart the fade-in.
            self.opened_at = None;
            self.shaped = 0.0;
            return Shaped {
                vibration_hz: t.vibration_hz,
                rim_speed,
                ..Shaped::closed(gate)
            };
        }
        let opened = *self.opened_at.get_or_insert(now);
        let fade = (now.duration_since(opened).as_secs_f32() / FADE_IN.as_secs_f32()).min(1.0);

        let align_fade = 1.0 / (1.0 + (rim_speed / ALIGN_FADE_SPEED).powi(2));
        // Following the tires (autodrive): only the servo below, no aligning torque.
        let following = t.follow.zip(position);
        let r = if t.requested.is_finite() && following.is_none() {
            t.requested.clamp(-1.0, 1.0) * align_fade
        } else {
            0.0
        };
        // The frame's request is slew-limited (it steps at the frame rate); the centering,
        // from this device tick's position, isn't. The minimum-force lift then acts on their
        // sum, so the centering still pulls inside the wheel's weak zone near center.
        let step = SLEW_PER_SECOND * dt.max(0.001);
        self.shaped += (r - self.shaped).clamp(-step, step);
        let (center, drag) = match following {
            // A spring toward the tires' angle with damping, capped so a hand can overpower it.
            Some((goal, p)) => (
                (FOLLOW_STIFFNESS * (goal - p)).clamp(-FOLLOW_MAX, FOLLOW_MAX),
                (-FOLLOW_DAMPER * rim_speed).clamp(-FOLLOW_MAX, FOLLOW_MAX),
            ),
            None => (
                position.map_or(0.0, |p| centering(p, t.center, t.rotation_deg)),
                (-t.damping * rim_speed).clamp(-SPEED_DAMPER_MAX, SPEED_DAMPER_MAX),
            ),
        };
        let total = self.shaped + center + drag;
        let clipped = t.requested.abs() > 1.0 || total.abs() > 1.0;
        let lifted = shape(total.clamp(-1.0, 1.0), t.min_force);

        let lock = match (position, t.lock) {
            (Some(position), Some(lock)) => soft_lock(position, lock, t.rotation_deg) * fade,
            _ => 0.0,
        };
        // The wall and the impact jolt go on top of the gained effects, unslewed; one clip at the end.
        let impact = t.impact * fade;
        let force = (lifted * t.gain * fade + lock + impact).clamp(-1.0, 1.0);
        let vibration = t.vibration * fade;
        Shaped {
            force,
            gate,
            fade,
            clipped,
            soft_lock: lock,
            centering: center * t.gain * fade,
            speed_damper: drag * t.gain * fade,
            rim_speed,
            align_fade,
            impact,
            vibration,
            vibration_hz: t.vibration_hz,
            cue: if vibration > 0.0 { t.cue } else { Cue::None },
            spring: t.spring * fade,
            damper: t.damper * fade,
            friction: t.friction * fade,
        }
    }
}

/// The frame stage: the effects computed from the car each game frame (they only change when
/// the game's data does). [`Ffb::update`] runs both stages at once, with a built-in
/// [`Shaper`] (tests).
pub struct Ffb {
    last_tick: Instant,
    #[cfg(test)]
    shaper: Shaper,
    last_heading: Option<f32>,
    yaw_rate: f32,
    /// Impacts: last world velocity, the decaying jolt and thump, time in the air (s).
    last_velocity: Option<[f32; 3]>,
    jolt: f32,
    thump: f32,
    air_time: f32,
    /// Road texture: each front wheel's short average of its damper force (None until it is
    /// on the ground with a finite reading), the held bump strength, and the smoothed
    /// surface floor.
    road_average: [Option<f32>; 2],
    road_level: f32,
    surface_level: f32,
    /// Shift kick: the last engaged gear (neutral skipped) and the decaying pulse.
    last_gear: Option<i32>,
    shift: f32,
}

impl Ffb {
    pub fn new() -> Self {
        Ffb {
            last_tick: Instant::now(),
            #[cfg(test)]
            shaper: Shaper::new(),
            last_heading: None,
            yaw_rate: 0.0,
            last_velocity: None,
            jolt: 0.0,
            thump: 0.0,
            air_time: 0.0,
            road_average: [None; 2],
            road_level: 0.0,
            surface_level: 0.0,
            last_gear: None,
            shift: 0.0,
        }
    }

    #[cfg(test)]
    fn toggle_kill(&mut self) {
        self.shaper.killed = !self.shaper.killed;
    }

    #[cfg(test)]
    fn gate(&mut self, c: &Conditions, now: Instant) -> Gate {
        self.shaper
            .gate(&c.gate_inputs(), c.wheel, c.focused, now, now)
    }

    /// Both stages at once: [`Ffb::effects`], then the built-in shaper with `c`'s position,
    /// wheel and focus.
    #[cfg(test)]
    pub fn update(&mut self, requested: f32, c: &Conditions) -> Output {
        let (mut out, target) = self.effects(requested, c);
        let shaped = self
            .shaper
            .shape(&target, c.position, c.wheel, c.focused, target.at);
        out.apply(&shaped);
        out
    }

    /// Detect hits and landings from the car's world velocity and update the decaying jolt
    /// and thump. Runs whether or not the gate is open, so a hit just before it opens doesn't
    /// replay.
    fn update_impacts(&mut self, motion: Option<Motion>, in_air: bool, dt: f32) {
        let Some(m) = motion else {
            (self.last_velocity, self.jolt, self.thump, self.air_time) = (None, 0.0, 0.0, 0.0);
            return;
        };
        self.jolt *= (-dt / IMPACT_TAU).exp();
        self.thump *= (-dt / THUMP_TAU).exp();
        if self.thump < CUE_FLOOR {
            self.thump = 0.0;
        }
        let [vx, vy, vz] = m.world_velocity;
        if let Some([lx, ly, lz]) = self.last_velocity {
            let (dx, dy) = (vx - lx, vy - ly);
            let [fx, fy] = m.forward;
            let side = dx * fy - dy * fx; // change toward the car's right
            let change = dx.hypot(dy);
            if !in_air && dt <= IMPACT_DT_MAX && change > IMPACT_DV_MIN {
                let strength =
                    ((change - IMPACT_DV_MIN) / (IMPACT_DV_FULL - IMPACT_DV_MIN)).clamp(0.0, 1.0);
                // Pushed left means hit on the right: jolt the wheel right (toward the hit).
                let jolt = -side.signum() * IMPACT_GAIN * (side.abs() / IMPACT_DV_FULL).min(1.0);
                if jolt.abs() > self.jolt.abs() {
                    self.jolt = jolt;
                }
                self.thump = self.thump.max(THUMP_GAIN * strength);
            }
            if in_air {
                self.air_time += dt;
            } else {
                if self.air_time > AIR_TIME_MIN {
                    // Landing: the downward speed just before touching down.
                    self.thump = self
                        .thump
                        .max(THUMP_GAIN * (-lz / LANDING_VZ_FULL).clamp(0.0, 1.0));
                }
                self.air_time = 0.0;
            }
        }
        self.last_velocity = Some([vx, vy, vz]);
    }

    /// Shift kick, 0..`SHIFT_VIB`: a pulse when the engaged gear changes while moving faster
    /// than `SHIFT_MIN_SPEED`, decaying over `SHIFT_TAU`. Neutral (-1) is skipped, so 2-N-3
    /// is one shift and 1-N-1 none; an unknown gear forgets the last one. Tracked whether or
    /// not the gate is open, so a shift isn't replayed when it opens.
    fn update_shift(&mut self, gear: Option<i32>, speed: f32, dt: f32) -> f32 {
        self.shift *= (-dt / SHIFT_TAU).exp();
        if self.shift < CUE_FLOOR {
            self.shift = 0.0;
        }
        match gear {
            None => self.last_gear = None,
            Some(-1) => {}
            Some(gear) => {
                if self.last_gear.is_some_and(|last| last != gear) && speed.abs() > SHIFT_MIN_SPEED
                {
                    self.shift = SHIFT_VIB;
                }
                self.last_gear = Some(gear);
            }
        }
        self.shift
    }

    /// Road texture, 0..1: how far the front wheels' damper force is from its short average,
    /// over the wheels on the ground, with peaks held for `ROAD_HOLD`. A wheel's average is
    /// reseeded on touchdown, so landing or a wheel dropping off a curb isn't read as a bump
    /// (the force jumps from about 0 to the static load; the landing thump covers that).
    /// Tracked whether or not the gate is open.
    fn update_road(&mut self, chassis: Option<crate::wheel_phys::Chassis>, dt: f32) -> f32 {
        let Some(ch) = chassis else {
            self.road_average = [None; 2];
            self.road_level = 0.0;
            return 0.0;
        };
        let alpha = dt / (ROAD_TAU + dt);
        let mut bump = 0.0_f32;
        for w in 0..2 {
            // A motorcycle's wheel 1 is the rear one.
            if !ch.front_wheels().contains(&w) {
                self.road_average[w] = None;
                continue;
            }
            // Per wheel, so one wheel's bad reading or lift doesn't clear the other.
            let force = ch.damper_force[w];
            if !ch.contact[w] || !force.is_finite() {
                self.road_average[w] = None;
                continue;
            }
            let average = self.road_average[w].get_or_insert(force);
            let fast = force - *average;
            *average += fast * alpha;
            bump = bump.max(fast.abs());
        }
        let raw = ((bump - ROAD_MIN) / (ROAD_FULL - ROAD_MIN)).clamp(0.0, 1.0);
        self.road_level = raw.max(self.road_level * (-dt / ROAD_HOLD).exp());
        self.road_level
    }

    /// The frame stage: the effects from this frame's car state, as the frame's [`Output`]
    /// (its device-stage fields still empty; see [`Output::apply`]) and the [`Target`] for the
    /// device stage. `requested` is an optional extra force (used by tests), full scale ±1, right positive.
    pub fn effects(&mut self, requested: f32, c: &Conditions) -> (Output, Target) {
        let on = |category: Category| c.enabled >> category as u32 & 1 == 1;
        let level = |category: Category| if on(category) { 1.0 } else { 0.0 };
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;

        // Yaw rate: the engine's when read (task 10), else from the heading change, smoothed.
        // Tracked whether or not the gate is open.
        match c.motion {
            Some(m) => {
                if let Some(last) = self.last_heading
                    && dt > 0.0
                {
                    let raw = -wrap_angle(m.heading - last) / dt;
                    self.yaw_rate += (raw - self.yaw_rate) * (dt / (YAW_TAU + dt));
                }
                self.last_heading = Some(m.heading);
            }
            None => {
                self.last_heading = None;
                self.yaw_rate = 0.0;
            }
        }
        if let (Some(ch), Some(_)) = (c.chassis, c.motion) {
            self.yaw_rate = -ch.yaw_rate;
        }
        // In the air: no wheel touching (engine), else the game's IsInAir. Aligning torque
        // also needs a front wheel on the ground.
        let in_air = match c.chassis {
            Some(ch) => ch.airborne(),
            None => c.motion.is_some_and(|m| m.in_air),
        };
        let front_off = match c.chassis {
            Some(ch) => ch.front_off(),
            None => in_air,
        };
        let (front_axle, rear_axle) = c
            .chassis
            .and_then(|ch| ch.axles)
            .unwrap_or((FRONT_AXLE, REAR_AXLE));
        self.update_impacts(c.motion, in_air, dt);
        let shift = self.update_shift(c.gear.filter(|_| c.driving), c.speed, dt)
            * c.shift_kick
            * level(Category::Shift);
        // The floor eases toward its target (time constant `ROAD_HOLD`), so a change of
        // material or a front wheel lifting doesn't step the 30 Hz tone in one tick.
        let target =
            front_surface(&c.surfaces, c.chassis) * by_speed(c.speed, (0.0, 1.0), SURFACE_SPEEDS);
        self.surface_level += (target - self.surface_level) * (dt / (ROAD_HOLD + dt));
        let surface = self.surface_level;
        let noise = if c.flat_tires != 0 { FLAT_NOISE } else { 1.0 };
        let road = (self.update_road(c.chassis, dt) * by_speed(c.speed, (0.0, 1.0), ROAD_SPEEDS))
            .max(surface)
            * noise;
        // Front slip angle: where the front tires point minus where the front axle goes.
        let slip_angle = match (c.motion, c.road_wheel) {
            (Some(m), Some(delta)) if m.v_x > 0.5 => {
                Some(delta - (m.v_y + front_axle * self.yaw_rate).atan2(m.v_x))
            }
            _ => None,
        };
        // Forward only: lateral acceleration (steady-state part, v_x * yaw rate: smooth, and zero
        // going straight), the grip in use, and the rear axle's slip angle.
        let (mut aligning, mut oversteer, mut grip_use, mut rear_slip) = (0.0, 0.0, 0.0, f32::NAN);
        if let Some(m) = c.motion.filter(|m| m.v_x > 0.5) {
            let lat_accel = m.v_x * self.yaw_rate;
            let rear = (m.v_y - rear_axle * self.yaw_rate).atan2(m.v_x);
            grip_use = (lat_accel.abs() / GRIP_LIMIT).min(1.0);
            let fade_in = by_speed(m.v_x, (0.0, 1.0), ALIGN_SPEEDS);
            // Nothing to align against with the front wheels off the ground.
            aligning = if front_off {
                0.0
            } else {
                ALIGN_GAIN * aligning_torque(lat_accel, grip_use) * fade_in * c.mass_weight
            };
            if !on(Category::Aligning) {
                aligning = 0.0;
            }
            oversteer = rear_slide(rear) * fade_in;
            rear_slip = rear.to_degrees();
        }
        let requested = requested + aligning;
        // Slip vibration: whichever is stronger, the front buzz or the rear rumble.
        let front = FRONT_VIB
            * ((grip_use - FRONT_VIB_START) / (1.0 - FRONT_VIB_START)).clamp(0.0, 1.0)
            * level(Category::FrontBuzz);
        let rear = REAR_VIB * oversteer.abs() * level(Category::RearRumble);
        let wheel_slip = c.motion.map_or(0.0, |m| m.wheel_slip);
        let wheelspin = if c.throttle > SPIN_THROTTLE && !in_air {
            ((wheel_slip - SPIN_START) / (SPIN_FULL - SPIN_START)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        // One vibration at a time: the strongest of the slip cues, the impact thump and the
        // road texture (which only plays when no slip cue is active).
        let spin_cue = SPIN_VIB * wheelspin * level(Category::Wheelspin) * noise;
        let limiter = if !c.stalled && c.rpm_fraction.is_some_and(|r| r >= LIMITER_START) {
            LIMITER_VIB * level(Category::Limiter)
        } else {
            0.0
        };
        let (mut vibration, mut vibration_hz, mut cue) = [
            (front, FRONT_VIB_HZ, Cue::FrontBuzz),
            (rear, REAR_VIB_HZ, Cue::RearRumble),
            (spin_cue, SPIN_HZ, Cue::Wheelspin),
            (self.thump * level(Category::Thump), THUMP_HZ, Cue::Thump),
            (
                if c.stall_shudder {
                    STALL_VIB * level(Category::Stall)
                } else {
                    0.0
                },
                STALL_HZ,
                Cue::Stall,
            ),
            (limiter, LIMITER_HZ, Cue::Limiter),
            // Only when no slip cue is active, so it can't hide their onsets.
            (
                if !on(Category::Road) || front > 0.0 || rear > 0.0 || spin_cue > 0.0 {
                    0.0
                } else {
                    ROAD_VIB * road
                },
                ROAD_HZ,
                Cue::Road,
            ),
            (shift, SHIFT_HZ, Cue::Shift),
        ]
        .into_iter()
        .fold((0.0, FRONT_VIB_HZ, Cue::None), |best, cue| {
            if cue.0 > best.0 { cue } else { best }
        });
        // Engine buzz: the background. It replaces only the road texture, and only when
        // stronger, so smooth roads' light floor doesn't silence it; any other cue wins.
        // None when stalled or the engine is off.
        let mut engine = 0.0;
        if (vibration < CUE_FLOOR || cue == Cue::Road)
            && !c.stalled
            && let Some(rpm) = c.rpm_fraction
        {
            let (strength, hz) = engine_buzz(rpm);
            let buzz = strength * c.engine_buzz * level(Category::Engine);
            if buzz > 0.0 && buzz >= vibration {
                engine = buzz;
                (vibration, vibration_hz, cue) = (engine, hz, Cue::Engine);
            }
        }
        let grip_limit = GRIP_LIMIT / LAT_ACCEL_FULL;
        let slip_angle = slip_angle.map_or(f32::NAN, f32::to_degrees);
        let yaw_rate = self.yaw_rate.to_degrees();

        // Cue strengths for the overlay and the CSV are after the on/off switches, so a
        // switched-off cue reads 0 (measurements such as grip use and wheel slip don't change).
        let oversteer_out = oversteer * level(Category::RearRumble);
        let wheelspin_out = wheelspin * level(Category::Wheelspin);
        let thump_out = self.thump * level(Category::Thump);
        let road_out = road * level(Category::Road);
        let surface_out = surface * level(Category::Road);

        let spring = by_speed(c.speed, SPRING, SPRING_SPEEDS)
            - by_speed(c.speed, SPRING_HANDOVER, SPRING_HANDOVER_SPEEDS);
        let target = Target {
            requested,
            gain: c.gain,
            min_force: c.min_force,
            rotation_deg: c.rotation_deg,
            lock: c.lock.filter(|_| on(Category::SoftLock)),
            follow: c.follow,
            impact: self.jolt * level(Category::Impact),
            // Forward only.
            center: CENTER_FORCE
                * by_speed(c.speed.max(0.0), (0.0, 1.0), CENTER_SPEEDS)
                * c.mass_weight
                * c.centering
                * level(Category::Centering),
            damping: SPEED_DAMPER
                * by_speed(c.speed.max(0.0), (0.0, 1.0), CENTER_SPEEDS)
                * c.mass_weight
                * c.centering_damper
                * level(Category::Centering),
            vibration,
            vibration_hz,
            cue,
            spring: spring
                * if in_air { AIR_SPRING } else { 1.0 }
                * c.mass_weight
                * level(Category::Spring),
            damper: (by_speed(c.speed, DAMPER, DAMPER_SPEEDS)
                + by_speed(c.speed, DAMPER_HIGH_SPEED, DAMPER_HIGH_SPEEDS))
                * c.mass_weight
                * level(Category::Damper),
            friction: by_speed(c.speed, FRICTION, FRICTION_SPEEDS)
                * c.mass_weight
                * level(Category::Friction),
            gate: c.gate_inputs(),
            at: now,
        };
        let out = Output {
            requested,
            slip_angle,
            aligning,
            grip_use,
            grip_limit,
            rear_slip,
            oversteer: oversteer_out,
            road: road_out,
            surface: surface_out,
            thump: thump_out,
            in_air,
            engine,
            shift,
            limiter,
            wheel_slip,
            wheelspin: wheelspin_out,
            yaw_rate,
            // The device stage's values, until [`Output::apply`].
            ..Output::from(Shaped::closed(Gate::Watchdog))
        };
        (out, target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wheel_phys::Chassis;

    fn chassis(front: [f32; 2], contact: bool) -> Chassis {
        Chassis {
            yaw_rate: 0.0,
            steer_deg: [0.0; 2],
            contact: [contact; 4],
            damper_force: [front[0], front[1], 0.0, 0.0],
            axles: None,
            two_wheels: false,
            mass: 1500.0,
        }
    }

    #[test]
    fn motorcycle_road_and_surface_ignore_rear_wheel() {
        let bike = |damper: [f32; 2]| Chassis {
            two_wheels: true,
            ..chassis(damper, true)
        };
        let surfaces = ["asphalt.physmat".to_string(), "sand.physmat".to_string()];
        assert_eq!(front_surface(&surfaces, Some(bike([0.0; 2]))), 0.08);

        let mut ffb = Ffb::new();
        ffb.update_road(Some(bike([10_000.0, 10_000.0])), 0.016);
        // A big jump on wheel 1 (the rear on a bike) isn't a front bump...
        assert_eq!(
            ffb.update_road(Some(bike([10_000.0, 30_000.0])), 0.016),
            0.0
        );
        // ...but the same jump on wheel 0 is.
        assert!(ffb.update_road(Some(bike([30_000.0, 30_000.0])), 0.016) > 0.0);
    }

    #[test]
    fn bike_turns_off_aligning_and_front_buzz_only() {
        let bit = |c: Category| 1u32 << c as u32;
        let all = Category::ALL_ON;
        assert_eq!(Category::for_vehicle(all, false), all);
        let bike = Category::for_vehicle(all, true);
        assert_eq!(
            bike,
            all & !bit(Category::Aligning) & !bit(Category::FrontBuzz)
        );
        // A category the settings turned off stays off.
        let no_road = all & !bit(Category::Road);
        assert_eq!(
            Category::for_vehicle(no_road, true) & bit(Category::Road),
            0
        );
    }

    #[test]
    fn engine_buzz_rises_with_rpm() {
        let (idle, idle_hz) = engine_buzz(0.0);
        let (max, max_hz) = engine_buzz(1.0);
        assert_eq!((idle, idle_hz), (ENGINE_VIB.0, ENGINE_HZ.0));
        assert_eq!((max, max_hz), (ENGINE_VIB.1, ENGINE_HZ.1));
        let (mid, mid_hz) = engine_buzz(0.5);
        assert!(idle < mid && mid < max && idle_hz < mid_hz && mid_hz < max_hz);
    }

    fn engine_conditions(gear: i32) -> Conditions {
        Conditions {
            enabled: Category::ALL_ON,
            gain: 0.8,
            min_force: 0.04,
            rotation_deg: 900.0,
            // Gate open: a wheel, and the car's inputs updated (the counter changed).
            wheel: true,
            focused: true,
            driving: true,
            paused: false,
            player_updates: 1,
            position: None,
            speed: 10.0,
            lock: None,
            motion: None,
            throttle: 0.0,
            road_wheel: None,
            chassis: None,
            flat_tires: 0,
            follow: None,
            surfaces: [String::new(), String::new()],
            stalled: false,
            stall_shudder: false,
            gear: Some(gear),
            rpm_fraction: Some(0.5),
            engine_buzz: 1.0,
            shift_kick: 1.0,
            centering: 1.0,
            centering_damper: 1.0,
            mass_weight: 1.0,
        }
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

    #[test]
    fn mass_weight_scales_the_steering_conditions() {
        let base = Conditions {
            speed: 3.0,
            ..engine_conditions(2)
        };
        // Gate opened long ago, so the fade-in is over.
        let faded_in = || {
            let mut ffb = Ffb::new();
            ffb.shaper.opened_at = Some(Instant::now() - FADE_IN);
            ffb
        };
        let light = faded_in().update(0.0, &base);
        let heavy = faded_in().update(
            0.0,
            &Conditions {
                mass_weight: 1.2,
                ..base
            },
        );
        assert!(light.spring > 0.0 && light.damper > 0.0 && light.friction > 0.0);
        assert!((heavy.spring - light.spring * 1.2).abs() < 1e-6);
        assert!((heavy.damper - light.damper * 1.2).abs() < 1e-6);
        assert!((heavy.friction - light.friction * 1.2).abs() < 1e-6);
    }

    #[test]
    fn engine_buzz_is_the_background_cue() {
        let mut ffb = Ffb::new();
        let out = ffb.update(0.0, &engine_conditions(2));
        assert_eq!(out.engine, engine_buzz(0.5).0);
        // Off by its setting, when stalled, with the engine off, and under a shift kick.
        let off = Conditions {
            engine_buzz: 0.0,
            ..engine_conditions(2)
        };
        assert_eq!(ffb.update(0.0, &off).engine, 0.0);
        let stalled = Conditions {
            stalled: true,
            ..engine_conditions(2)
        };
        assert_eq!(ffb.update(0.0, &stalled).engine, 0.0);
        let engine_off = Conditions {
            rpm_fraction: None,
            ..engine_conditions(2)
        };
        assert_eq!(ffb.update(0.0, &engine_off).engine, 0.0);
        let out = ffb.update(0.0, &engine_conditions(3));
        assert!(out.shift > 0.0 && out.engine == 0.0, "{out:?}");
    }

    #[test]
    fn min_force_ramps_through_center() {
        assert_eq!(shape(0.0, 0.04), 0.0);
        assert_eq!(shape(1.0, 0.04), 1.0);
        assert_eq!(shape(-1.0, 0.04), -1.0);
        // Continuous at the ramp's end, and small noise stays small.
        let at = shape(MIN_FORCE_RAMP, 0.04);
        assert!((shape(MIN_FORCE_RAMP - 1e-4, 0.04) - at).abs() < 0.01);
        assert!(shape(0.01, 0.04).abs() < 0.025, "{}", shape(0.01, 0.04));
        // Past the ramp: lifted by m.
        assert!((shape(0.25, 0.04) - (0.04 + 0.96 * 0.25)).abs() < 1e-6);
        // No minimum force: the request itself.
        assert_eq!(shape(0.02, 0.0), 0.02);
        assert_eq!(shape(-0.5, 0.0), -0.5);
    }

    #[test]
    fn engine_buzz_plays_over_a_light_road_floor() {
        let on_road = |surface: &str| Conditions {
            speed: 20.0,
            chassis: Some(chassis([0.0; 2], true)),
            surfaces: [format!("{surface}.physmat"), format!("{surface}.physmat")],
            ..engine_conditions(2)
        };
        // Smooth asphalt's floor (0.08 of the road cue) is under the buzz: the buzz plays.
        // Gate opened long ago, so the fade-in is over.
        let mut ffb = Ffb::new();
        ffb.shaper.opened_at = Some(Instant::now() - FADE_IN);
        ffb.surface_level = 0.08;
        let out = ffb.update(0.0, &on_road("asphalt"));
        assert!(out.road > 0.0 && out.cue == Cue::Engine, "{out:?}");
        // Sand's texture is stronger than the buzz: the road plays.
        let mut ffb = Ffb::new();
        ffb.shaper.opened_at = Some(Instant::now() - FADE_IN);
        ffb.surface_level = 0.55;
        let out = ffb.update(0.0, &on_road("sand"));
        assert!(out.cue == Cue::Road && out.engine == 0.0, "{out:?}");
    }

    #[test]
    fn engine_buzz_returns_after_a_shift_kick() {
        let mut ffb = Ffb::new();
        ffb.update(0.0, &engine_conditions(2));
        assert!(ffb.update(0.0, &engine_conditions(3)).shift > 0.0);
        // The kick fades within half a second, then the buzz is back.
        for _ in 0..30 {
            ffb.update_shift(Some(3), 10.0, 0.016);
        }
        let out = ffb.update(0.0, &engine_conditions(3));
        assert_eq!(out.shift, 0.0);
        assert!(out.engine > 0.0, "{out:?}");
    }

    #[test]
    fn closed_gate_reports_no_cues() {
        let mut ffb = Ffb::new();
        let out = ffb.update(
            0.0,
            &Conditions {
                rpm_fraction: Some(1.0),
                wheel: false,
                ..engine_conditions(2)
            },
        );
        assert_ne!(out.gate, Gate::Open);
        assert_eq!((out.engine, out.shift, out.limiter), (0.0, 0.0, 0.0));
    }

    #[test]
    fn rev_limiter_shudders_at_the_top_of_the_range() {
        let mut ffb = Ffb::new();
        let at = |rpm, stalled| Conditions {
            rpm_fraction: Some(rpm),
            stalled,
            ..engine_conditions(2)
        };
        assert_eq!(ffb.update(0.0, &at(0.9, false)).limiter, 0.0);
        let out = ffb.update(0.0, &at(1.0, false));
        assert_eq!(out.limiter, LIMITER_VIB);
        assert_eq!(out.engine, 0.0);
        assert_eq!(out.vibration_hz, LIMITER_HZ);
        assert_eq!(ffb.update(0.0, &at(1.0, true)).limiter, 0.0);
    }

    #[test]
    fn shift_kick_on_engaged_gear_changes_while_moving() {
        let dt = 0.016;
        let mut ffb = Ffb::new();
        // The first gear seen doesn't kick; a change at speed does, then decays.
        assert_eq!(ffb.update_shift(Some(1), 10.0, dt), 0.0);
        let kick = ffb.update_shift(Some(2), 10.0, dt);
        assert_eq!(kick, SHIFT_VIB);
        let mut last = kick;
        for _ in 0..30 {
            last = ffb.update_shift(Some(2), 10.0, dt);
        }
        assert!(last < 0.01, "{last}");
        // Through neutral: 2-N-3 is one shift, 3-N-3 none.
        let mut ffb = Ffb::new();
        ffb.update_shift(Some(2), 10.0, dt);
        assert_eq!(ffb.update_shift(Some(-1), 10.0, dt), 0.0);
        assert_eq!(ffb.update_shift(Some(3), 10.0, dt), SHIFT_VIB);
        let mut ffb = Ffb::new();
        ffb.update_shift(Some(3), 10.0, dt);
        ffb.update_shift(Some(-1), 10.0, dt);
        assert_eq!(ffb.update_shift(Some(3), 10.0, dt), 0.0);
        // At a standstill, and after the gear was unknown: none.
        let mut ffb = Ffb::new();
        ffb.update_shift(Some(0), 0.0, dt);
        assert_eq!(ffb.update_shift(Some(1), 0.0, dt), 0.0);
        ffb.update_shift(None, 10.0, dt);
        assert_eq!(ffb.update_shift(Some(2), 10.0, dt), 0.0);
    }

    #[test]
    fn surface_texture_by_name() {
        assert_eq!(surface_texture("asphalt.physmat"), Some(0.08));
        assert_eq!(surface_texture("dirt"), Some(0.45));
        assert_eq!(surface_texture("gravel.physmat"), None);
        let surfaces = ["dirt.physmat".to_string(), "sand.physmat".to_string()];
        assert_eq!(
            front_surface(&surfaces, Some(chassis([0.0; 2], true))),
            0.55
        );
        assert_eq!(
            front_surface(&surfaces, Some(chassis([0.0; 2], false))),
            0.0
        );
        let unknown = ["gravel.physmat".to_string(), String::new()];
        assert_eq!(
            front_surface(&unknown, Some(chassis([0.0; 2], true))),
            SURFACE_UNKNOWN
        );
    }

    #[test]
    fn road_texture_follows_bumps_not_load() {
        let mut ffb = Ffb::new();
        // A steady (even large) damper force is load, not texture.
        for _ in 0..200 {
            assert_eq!(
                ffb.update_road(Some(chassis([20_000.0; 2], true)), 0.016),
                0.0
            );
        }
        // A sudden jump is a bump; the cue is full for a big one.
        let bump = ffb.update_road(Some(chassis([30_000.0, 20_000.0], true)), 0.016);
        assert!(bump > 0.9, "{bump}");
        // Then it decays back as the average follows.
        let mut last = bump;
        for _ in 0..200 {
            last = ffb.update_road(Some(chassis([30_000.0, 20_000.0], true)), 0.016);
        }
        assert!(last < 0.01, "{last}");
    }

    #[test]
    fn road_texture_ignores_touchdown() {
        let mut ffb = Ffb::new();
        for _ in 0..50 {
            ffb.update_road(Some(chassis([0.0; 2], false)), 0.016);
        }
        // Back on the ground at the static load: no bump.
        assert_eq!(
            ffb.update_road(Some(chassis([15_000.0; 2], true)), 0.016),
            0.0
        );
        assert_eq!(
            ffb.update_road(Some(chassis([15_000.0; 2], true)), 0.016),
            0.0
        );
    }

    #[test]
    fn road_texture_holds_its_peak_briefly() {
        let mut ffb = Ffb::new();
        ffb.update_road(Some(chassis([10_000.0; 2], true)), 0.016);
        let peak = ffb.update_road(Some(chassis([20_000.0; 2], true)), 0.016);
        let next = ffb.update_road(Some(chassis([20_000.0; 2], true)), 0.016);
        assert!(peak > 0.9 && next > 0.5 && next < peak, "{peak} {next}");
    }

    #[test]
    fn road_texture_ignores_wheels_in_the_air_and_missing_data() {
        let mut ffb = Ffb::new();
        ffb.update_road(Some(chassis([0.0; 2], false)), 0.016);
        assert_eq!(
            ffb.update_road(Some(chassis([30_000.0; 2], false)), 0.016),
            0.0
        );
        assert_eq!(
            ffb.update_road(Some(chassis([f32::NAN; 2], true)), 0.016),
            0.0
        );
        assert_eq!(ffb.update_road(None, 0.016), 0.0);
    }

    #[test]
    fn gate_kill_switch_beats_everything() {
        let mut ffb = Ffb::new();
        ffb.toggle_kill();
        let closed = Conditions {
            wheel: false,
            focused: false,
            driving: false,
            paused: true,
            ..engine_conditions(2)
        };
        let now = Instant::now();
        assert_eq!(ffb.gate(&engine_conditions(2), now), Gate::Killed);
        assert_eq!(ffb.gate(&closed, now), Gate::Killed);
        let out = ffb.update(1.0, &engine_conditions(2));
        assert_eq!((out.gate, out.force), (Gate::Killed, 0.0));
    }

    #[test]
    fn gate_closes_for_each_condition() {
        let open = || engine_conditions(2);
        let now = Instant::now();
        let gate = |c: Conditions| Ffb::new().gate(&c, now);
        assert_eq!(gate(open()), Gate::Open);
        assert_eq!(
            gate(Conditions {
                wheel: false,
                ..open()
            }),
            Gate::NoWheel
        );
        assert_eq!(
            gate(Conditions {
                focused: false,
                ..open()
            }),
            Gate::Unfocused
        );
        assert_eq!(
            gate(Conditions {
                driving: false,
                ..open()
            }),
            Gate::NotDriving
        );
        assert_eq!(
            gate(Conditions {
                paused: true,
                ..open()
            }),
            Gate::Paused
        );
        // A fresh Ffb has never seen the counter, so 0 (unchanged) never opens it.
        assert_eq!(
            gate(Conditions {
                player_updates: 0,
                ..open()
            }),
            Gate::Watchdog
        );
    }

    #[test]
    fn gate_watchdog_closes_when_updates_stop() {
        let mut ffb = Ffb::new();
        let c = engine_conditions(2);
        let start = Instant::now();
        assert_eq!(ffb.gate(&c, start), Gate::Open);
        assert_eq!(ffb.gate(&c, start + WATCHDOG), Gate::Open);
        let late = start + WATCHDOG + Duration::from_millis(1);
        assert_eq!(ffb.gate(&c, late), Gate::Watchdog);
        let resumed = Conditions {
            player_updates: 2,
            ..c
        };
        assert_eq!(ffb.gate(&resumed, late), Gate::Open);
    }

    #[test]
    fn centering_pulls_back_at_speed_from_the_device_position() {
        let at = |speed: f32| Conditions {
            speed,
            motion: None,
            ..engine_conditions(2)
        };
        let (_, slow) = Ffb::new().effects(0.0, &at(5.0));
        let (_, fast) = Ffb::new().effects(0.0, &at(30.0));
        assert_eq!(slow.center, 0.0);
        assert!((fast.center - CENTER_FORCE).abs() < 1e-6);
        let mut shaper = Shaper::new();
        shaper.opened_at = Some(fast.at - FADE_IN);
        // 10 degrees right on a 900-degree wheel: pulled left, and harder further out.
        let ten = 10.0 / 450.0;
        let near = shaper.shape(&fast, Some(ten), true, true, fast.at);
        let far = shaper.shape(&fast, Some(4.0 * ten), true, true, fast.at);
        assert!(near.force < 0.0 && near.centering < 0.0);
        assert!(far.force < near.force);
        // Inside the wheel's weak zone the minimum-force lift still gives a pull.
        let tiny = shaper.shape(&fast, Some(1.0 / 450.0), true, true, fast.at);
        assert!(tiny.force < 0.0);
        let switched_off = Conditions {
            enabled: Category::ALL_ON & !(1 << Category::Centering as u32),
            ..at(30.0)
        };
        assert_eq!(Ffb::new().effects(0.0, &switched_off).1.center, 0.0);
    }

    #[test]
    fn speed_damper_drags_against_the_rim() {
        let at = |speed: f32| {
            Ffb::new()
                .effects(
                    0.0,
                    &Conditions {
                        speed,
                        ..engine_conditions(2)
                    },
                )
                .1
        };
        assert_eq!(at(5.0).damping, 0.0);
        // The centering off, to see the drag alone.
        let t = Target {
            center: 0.0,
            ..at(30.0)
        };
        let mut shaper = Shaper::new();
        shaper.opened_at = Some(t.at - FADE_IN);
        // The rim turning right at 300 deg/s (2 ms ticks on a 900-degree wheel).
        let step = 300.0 * 0.002 / 450.0;
        let mut now = t.at;
        let mut out = shaper.shape(&t, Some(0.0), true, true, now);
        for i in 1..50 {
            now += Duration::from_millis(2);
            out = shaper.shape(&t, Some(step * i as f32), true, true, now);
        }
        assert!((out.rim_speed - 300.0).abs() < 5.0, "{}", out.rim_speed);
        assert!(out.speed_damper < 0.0 && out.force < 0.0);
        // Held still: the drag goes away.
        for _ in 0..50 {
            now += Duration::from_millis(2);
            out = shaper.shape(&t, Some(step * 49.0), true, true, now);
        }
        assert!(out.speed_damper.abs() < 0.01);
    }

    #[test]
    fn fast_rim_fades_the_frame_request() {
        let (_, t) = Ffb::new().effects(
            0.5,
            &Conditions {
                speed: 30.0,
                ..engine_conditions(2)
            },
        );
        let t = Target {
            center: 0.0,
            damping: 0.0,
            ..t
        };
        let run = |deg_per_s: f32| {
            let mut shaper = Shaper::new();
            shaper.opened_at = Some(t.at - FADE_IN);
            let step = deg_per_s * 0.002 / 450.0;
            let mut now = t.at;
            let mut out = shaper.shape(&t, Some(0.0), true, true, now);
            for i in 1..200 {
                now += Duration::from_millis(2);
                // A fresh frame and car update each tick, so the watchdog stays open.
                let t = Target {
                    at: now,
                    gate: GateInputs {
                        player_updates: i,
                        ..t.gate
                    },
                    ..t
                };
                out = shaper.shape(&t, Some(step * i as f32), true, true, now);
            }
            out
        };
        let still = run(0.0);
        let fast = run(400.0);
        assert!((still.align_fade - 1.0).abs() < 1e-3);
        assert!((fast.align_fade - 0.2).abs() < 0.02, "{:?}", fast);
        assert!(fast.force < still.force * 0.5);
    }

    #[test]
    fn centering_pulls_toward_center_and_is_capped() {
        assert_eq!(centering(0.0, 0.3, 900.0), 0.0);
        assert!(centering(0.1, 0.3, 900.0) < 0.0 && centering(-0.1, 0.3, 900.0) > 0.0);
        assert!(centering(1.0, 0.3, 900.0).abs() <= 0.3);
    }

    #[test]
    fn stale_target_closes_the_gate() {
        let (_, target) = Ffb::new().effects(0.5, &engine_conditions(2));
        let mut shaper = Shaper::new();
        let open = shaper.shape(&target, None, true, true, target.at);
        assert_eq!(open.gate, Gate::Open);
        // The car's inputs keep updating, but the game frame that made the target is old:
        // the game loop stopped, so the device thread must not keep the force on.
        let late = target.at + WATCHDOG + Duration::from_millis(1);
        let still_updating = Target {
            gate: GateInputs {
                player_updates: 2,
                ..target.gate
            },
            ..target
        };
        let stale = shaper.shape(&still_updating, None, true, true, late);
        assert_eq!((stale.gate, stale.force), (Gate::Watchdog, 0.0));
    }

    #[test]
    fn follow_turns_the_rim_toward_the_tires() {
        let (_, mut target) = Ffb::new().effects(0.0, &engine_conditions(2));
        target.follow = Some(0.2);
        target.gain = 1.0;
        target.min_force = 0.0;
        let mut shaper = Shaper::new();
        let mut now = target.at;
        // Each step is a fresh frame (the car updated, the target new), 50 ms apart, until the
        // fade-in is over.
        let mut run = |position: f32| {
            let mut last = None;
            for i in 0..40 {
                now += Duration::from_millis(50);
                target.at = now;
                target.gate.player_updates = 10 + i;
                last = Some(shaper.shape(&target, Some(position), true, true, now));
            }
            last.unwrap()
        };
        // Rim left of the goal: pushed right, capped.
        let left = run(0.0);
        assert!(
            left.force > 0.0 && left.force <= FOLLOW_MAX,
            "{}",
            left.force
        );
        let right = run(0.5);
        assert!(right.force < 0.0, "{}", right.force);
        let on = run(0.2);
        assert!(on.force.abs() < 0.05, "{}", on.force);
    }

    #[test]
    fn flat_tires_make_the_road_and_wheelspin_noisier() {
        let mut ffb = Ffb::new();
        let mut c = engine_conditions(2);
        c.speed = 20.0;
        c.throttle = 1.0;
        c.motion = Some(Motion {
            v_x: 20.0,
            v_y: 0.0,
            heading: 0.0,
            world_velocity: [20.0, 0.0, 0.0],
            forward: [1.0, 0.0],
            in_air: false,
            wheel_slip: 5.0,
        });
        let (_, plain) = ffb.effects(0.0, &c);
        c.flat_tires = 0b0001;
        let (_, flat) = Ffb::new().effects(0.0, &c);
        assert!(plain.vibration > 0.0);
        assert!((flat.vibration / plain.vibration - FLAT_NOISE).abs() < 1e-3);
    }

    #[test]
    fn closed_gate_sends_no_force() {
        let mut ffb = Ffb::new();
        let c = Conditions {
            focused: false,
            ..engine_conditions(2)
        };
        let out = ffb.update(1.0, &c);
        assert_eq!(
            (out.gate, out.force, out.vibration),
            (Gate::Unfocused, 0.0, 0.0)
        );
    }
}
