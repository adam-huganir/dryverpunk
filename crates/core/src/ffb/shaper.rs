//! The device stage (`docs/design/ffb/model.md`): run on the device thread at the
//! device rate, on the latest frame [`Target`] and the rim position read that tick. It applies
//! the gate, the fade-in, the slew limit, the gain, the soft lock and the rim-position effects
//! (high-speed centering and damper, autodrive follow). Every force goes through it before it
//! reaches the wheel.
//!
//! Shaping: clamp to ±1 (counted as clipping), lift small forces past the wheel's weak zone
//! ([`shape`], the wheel profile's or setting `wheel.min_force`), limit the slew rate, then
//! apply the master gain and the fade. The vibrations' waves (`wave.rs`) go on top.

use std::time::{Duration, Instant};

use super::impact::{RATTLE_HZ, THUMP_HZ};
use super::safety::{Gate, Safety};
use super::types::{Cue, Side, Target, Waveform};
use super::vibration::FRONT_VIB_HZ;
use super::wave::Wave;

/// Time to fade from zero to full force after the gate opens.
pub const FADE_IN: Duration = Duration::from_millis(500);
/// Requests up to this size ramp linearly from zero up to the lifted force (see [`shape`]),
/// so the minimum force (the wheel profile's or setting `wheel.min_force`, `m` in the FFB
/// model) has no step at center: ±0.01 of noise gives ±0.02 out.
const MIN_FORCE_RAMP: f32 = 0.04;
/// Largest output change per second (the model's 0.15 per tick at about 60 Hz).
const SLEW_PER_SECOND: f32 = 9.0;

/// The wall's damper: force per rim degree per second past the lock (at full strength), so
/// the wall soaks up the rim's speed instead of bouncing it back.
const SOFT_LOCK_DAMPER: f32 = 0.004;
/// Degrees past the lock over which the wall's damper comes in, so it doesn't step on at the
/// edge when the rim arrives fast.
const SOFT_LOCK_DAMPER_IN_DEG: f32 = 4.0;
/// Rim angle (degrees from center) where the centering is at 76% (tanh 1) of its pull; it
/// is close to linear inside that, and spread wide so the pull doesn't gather at center.
const CENTER_SAT_DEG: f32 = 90.0;
/// The high-speed damper's cap.
const SPEED_DAMPER_MAX: f32 = 0.8;
/// Rim speed (deg/s) at which the frame's request is halved; a quarter at twice that.
/// Ordinary steering stays well under it (median about 30 deg/s at speed).
const ALIGN_FADE_SPEED: f32 = 200.0;

/// Autodrive: the rim follows the tires like a hand-off wheel. The pull per unit of rim
/// position error (position ±1 is half the rotation), its cap, and the damping per rim degree
/// per second (about critical for the rim's estimated inertia).
const FOLLOW_STIFFNESS: f32 = 5.0;
pub(super) const FOLLOW_MAX: f32 = 0.75;
const FOLLOW_DAMPER: f32 = 0.0015;
/// Smoothing of the rim speed from the device positions, s.
const RIM_SPEED_TAU: f32 = 0.015;

/// The firmware's friction eases while a thump or rattle plays, and is gone at this strength: the friction
/// of a slow or stopped car would swallow the thump of a curb, or of the crash that stopped it.
const THUMP_WITHOUT_FRICTION: f32 = 0.2;

/// The minimum-force curve on a request `t` in -1..=1: past `MIN_FORCE_RAMP`,
/// `m + (1 - m)|t|` (small forces lifted past the weak zone, full scale unchanged); below
/// it, a straight line from 0 to that value, so the curve is continuous through center.
pub fn shape(t: f32, m: f32) -> f32 {
    let a = t.abs();
    let lifted = |a: f32| m + (1.0 - m) * a;
    let v = if a < MIN_FORCE_RAMP {
        lifted(MIN_FORCE_RAMP) * a / MIN_FORCE_RAMP
    } else {
        lifted(a)
    };
    t.signum() * v
}

/// Soft-lock force at wheel `position` (±1, right positive) turning at `rim_speed` (deg/s)
/// with the wall at ±`lock`, on a wheel of `rotation_deg` lock to lock: zero inside; past it,
/// a push back toward center rising to `strength` over `ramp_deg`, and a damper
/// against the rim's motion either way, so it neither hits the wall at full force nor is
/// thrown back off it. Capped at `strength`.
fn soft_lock(
    position: f32,
    rim_speed: f32,
    lock: f32,
    rotation_deg: f32,
    strength: f32,
    ramp_deg: f32,
) -> f32 {
    let past_deg = (position.abs() - lock) * rotation_deg / 2.0;
    if past_deg <= 0.0 {
        return 0.0;
    }
    let push = -position.signum() * (past_deg / ramp_deg.max(1.0)).min(1.0);
    let damp = -SOFT_LOCK_DAMPER * rim_speed * (past_deg / SOFT_LOCK_DAMPER_IN_DEG).min(1.0);
    (strength * (push + damp)).clamp(-strength, strength)
}

/// High-speed centering for a wheel at `position` (±1 over the half rotation): a pull toward
/// center of up to `strength`, near linear within [`CENTER_SAT_DEG`] of center.
fn centering(position: f32, strength: f32, rotation_deg: f32) -> f32 {
    -strength * (position * rotation_deg / 2.0 / CENTER_SAT_DEG).tanh()
}

/// The device stage's result: what goes to the wheel. Merged into the frame's
/// [`Output`](super::Output) for the CSV and the overlay ([`Output::apply`](super::Output::apply)).
#[derive(Clone, Copy, Debug)]
pub struct Shaped {
    /// The steering force, without the vibrations.
    pub force: f32,
    /// The force to send: `force` and the vibrations' waves. They are added to the clamped
    /// `force`, so half of a vibration is still felt when the steering is at full force.
    pub sent: f32,
    pub gate: Gate,
    pub fade: f32,
    pub clipped: bool,
    /// `force` as it would be without its clamps to ±1: the frame's request in full, then the
    /// lift, gain, fade, soft lock and impact (equal to `force` when nothing clips).
    pub unclipped: f32,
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
    /// The wave the vibration plays.
    pub waveform: Waveform,
    /// The thump's strength; it plays along with the vibration.
    pub thump: f32,
    /// The strength of a hit's rattle.
    pub rattle: f32,
    pub spring: f32,
    pub damper: f32,
    pub friction: f32,
}

impl Shaped {
    /// Set the vibration, the thump and the rattle from `t`: at this result's fade, so none while the gate
    /// is closed (fade 0).
    pub fn play(&mut self, t: &Target) {
        self.vibration = t.vibration * self.fade;
        self.vibration_hz = t.vibration_hz;
        self.cue = if self.vibration > 0.0 {
            t.cue
        } else {
            Cue::None
        };
        self.waveform = t.cue.waveform();
        self.thump = t.thump * self.fade;
        self.rattle = t.rattle * self.fade;
    }

    /// Zero everything, with `gate` saying why.
    pub fn closed(gate: Gate) -> Self {
        Shaped {
            force: 0.0,
            sent: 0.0,
            unclipped: 0.0,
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
            waveform: Waveform::Sine,
            thump: 0.0,
            rattle: 0.0,
            spring: 0.0,
            damper: 0.0,
            friction: 0.0,
        }
    }
}

/// The device stage: the gate, the fade-in, the slew limit, the gain and the soft lock, run
/// each device tick against the wheel's latest position.
pub struct Shaper {
    safety: Safety,
    last_tick: Instant,
    pub(super) opened_at: Option<Instant>,
    shaped: f32,
    /// The rim: last position (±1) and its smoothed speed, deg/s.
    last_position: Option<f32>,
    rim_speed: f32,
    vibration: Wave,
    thump: Wave,
    rattle: Wave,
}

impl Default for Shaper {
    fn default() -> Self {
        Self::new()
    }
}

impl Shaper {
    pub fn new() -> Self {
        Shaper {
            safety: Safety::new(),
            last_tick: Instant::now(),
            opened_at: None,
            shaped: 0.0,
            last_position: None,
            rim_speed: 0.0,
            vibration: Wave::default(),
            thump: Wave::default(),
            rattle: Wave::default(),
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

    /// Play `t`'s vibrations on top of `shaped`'s force.
    fn vibrate(&mut self, mut shaped: Shaped, t: &Target, dt: f32) -> Shaped {
        shaped.play(t);
        shaped.friction *= 1.0 - ((shaped.thump + shaped.rattle) / THUMP_WITHOUT_FRICTION).min(1.0);
        let vibration = self.vibration.update(
            shaped.vibration,
            shaped.vibration_hz,
            shaped.waveform,
            shaped.cue.first_pull(),
            dt,
        );
        // With the jolt: against it, the two would cancel out.
        let side = if shaped.impact < 0.0 {
            Side::Left
        } else {
            Cue::Thump.first_pull()
        };
        let thump = self
            .thump
            .update(shaped.thump, THUMP_HZ, Cue::Thump.waveform(), side, dt);
        let rattle = self
            .rattle
            .update(shaped.rattle, RATTLE_HZ, Waveform::Square, side, dt);
        let waves = vibration + thump + rattle;
        shaped.sent = (shaped.force + waves).clamp(-1.0, 1.0);
        shaped
    }

    /// The kill switch: while killed the force stays zero.
    pub fn set_killed(&mut self, killed: bool) {
        self.safety.killed = killed;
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
        let gate = self.safety.check(&t.gate, wheel, focused, t.at, now);
        if gate != Gate::Open {
            // Closed: zero at once (no slew down), and restart the fade-in.
            self.opened_at = None;
            self.shaped = 0.0;
            let closed = Shaped {
                rim_speed,
                ..Shaped::closed(gate)
            };
            return self.vibrate(closed, t, dt);
        }
        let opened = *self.opened_at.get_or_insert(now);
        let fade = (now.duration_since(opened).as_secs_f32() / FADE_IN.as_secs_f32()).min(1.0);

        let align_fade = 1.0 / (1.0 + (rim_speed / ALIGN_FADE_SPEED).powi(2));
        // Following the tires (autodrive): only the servo below, no aligning torque.
        let following = t.follow.zip(position);
        let (r, cut) = if t.requested.is_finite() && following.is_none() {
            let r = t.requested.clamp(-1.0, 1.0);
            (r * align_fade, (t.requested - r) * align_fade)
        } else {
            (0.0, 0.0)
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
            (Some(position), Some(lock)) => {
                soft_lock(
                    position,
                    rim_speed,
                    lock,
                    t.rotation_deg,
                    t.lock_strength,
                    t.lock_ramp_deg,
                ) * fade
            }
            _ => 0.0,
        };
        // The wall and the impact jolt go on top of the gained effects, unslewed; one clip at the end.
        let impact = t.impact * fade;
        let force = (lifted * t.gain * fade + lock + impact).clamp(-1.0, 1.0);
        // The same sum with nothing clamped: the lift is continuous past ±1.
        let unclipped = shape(total + cut, t.min_force) * t.gain * fade + lock + impact;
        let shaped = Shaped {
            force,
            gate,
            fade,
            clipped,
            unclipped,
            soft_lock: lock,
            centering: center * t.gain * fade,
            speed_damper: drag * t.gain * fade,
            rim_speed,
            align_fade,
            impact,
            spring: t.spring * fade,
            damper: t.damper * fade,
            friction: t.friction * fade,
            ..Shaped::closed(gate)
        };
        self.vibrate(shaped, t, dt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn soft_lock_ramps_up_damps_and_is_capped() {
        // A 900-degree wheel with the wall at 270 degrees (0.6).
        let at = |deg: f32, speed: f32, strength: f32| {
            soft_lock(deg / 450.0, speed, 0.6, 900.0, strength, 20.0)
        };
        // Inside: nothing, whatever the rim does.
        assert_eq!(at(269.0, 500.0, 1.0), 0.0);
        // Held still: half force half way up the ramp, full by its end, pushing back.
        assert!((at(280.0, 0.0, 1.0) + 0.5).abs() < 1e-4);
        assert!((at(-280.0, 0.0, 1.0) - 0.5).abs() < 1e-4);
        assert!((at(300.0, 0.0, 1.0) + 1.0).abs() < 1e-4);
        // The strength scales it.
        assert!((at(300.0, 0.0, 0.4) + 0.4).abs() < 1e-4);
        // Arriving fast: the damper adds to the push, but comes in gradually at the edge.
        assert!(at(270.5, 300.0, 1.0).abs() < 0.2);
        assert!(at(280.0, 100.0, 1.0) < at(280.0, 0.0, 1.0));
        // Thrown back toward center: the damper holds against it.
        assert!(at(280.0, -100.0, 1.0) > at(280.0, 0.0, 1.0));
        // Never past the strength.
        assert!((at(285.0, 1000.0, 0.5) + 0.5).abs() < 1e-4);
        // A 10° ramp (the Logitech profiles') reaches the full wall twice as soon.
        assert!((soft_lock(280.0 / 450.0, 0.0, 0.6, 900.0, 1.0, 10.0) + 1.0).abs() < 1e-4);
    }

    #[test]
    fn centering_pulls_toward_center_and_is_capped() {
        assert_eq!(centering(0.0, 0.3, 900.0), 0.0);
        assert!(centering(0.1, 0.3, 900.0) < 0.0 && centering(-0.1, 0.3, 900.0) > 0.0);
        assert!(centering(1.0, 0.3, 900.0).abs() <= 0.3);
    }
}
