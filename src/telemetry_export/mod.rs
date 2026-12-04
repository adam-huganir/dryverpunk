//! External telemetry export over UDP for dashboard and sim-racing apps (Stryder-IT SIM
//! Dashboard, SimHub, and custom receivers).
//!
//! Pure protocol encoding ([`forza`], [`dryverpunk_debug`]), local acceleration tracking
//! ([`AccelTracker`]), and a non-blocking rate-limited [`Exporter`] live here in the core crate
//! so unit tests and the standalone `telemetry_probe` example share the exact same wire format
//! as the game plugin.

pub mod dryverpunk_debug;
pub mod forza;
mod recorder;
mod sender;

pub use recorder::{CONTAINER_VERSION, CarMetadata, FILE_MAGIC, FinishedDump, Recorder};
pub use sender::{Config, Exporter, Stats, parse_target};

use std::time::{Duration, Instant};

use crate::car::Motion;

/// Wire protocol selected by the `telemetry.protocol` setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Protocol {
    /// Disabled; no socket is opened and no packets are sent.
    #[default]
    Off = 0,
    /// Forza Data Out "Car Dash" format (311 bytes: Forza Motorsport 7 / Forza Motorsport 2023).
    ForzaDash = 1,
    /// Forza Horizon Data Out format (324 bytes: Forza Horizon 4 / 5, with the 12-byte gap
    /// between the Sled and Dash sections and one trailing byte).
    ForzaHorizon = 2,
    /// Dryverpunk's `dryverpunk-debug` v1 binary UDP format (`DRVP`, 236 bytes): all real
    /// Forza-equivalent channels first (skipping unavailable fields), followed by
    /// Dryverpunk-specific channels.
    DryverpunkDebug = 3,
}

impl Protocol {
    pub fn from_i32(value: i32) -> Self {
        match value {
            1 => Protocol::ForzaDash,
            2 => Protocol::ForzaHorizon,
            3 => Protocol::DryverpunkDebug,
            _ => Protocol::Off,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Protocol::Off => "off",
            Protocol::ForzaDash => "forza_dash",
            Protocol::ForzaHorizon => "forza_horizon",
            Protocol::DryverpunkDebug => "dryverpunk-debug",
        }
    }
}

/// One tick's vehicle and control snapshot, in protocol-neutral SI / Dryverpunk units.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    /// Player is actively driving and not paused / in menus.
    pub active: bool,
    /// Monotonic milliseconds since the exporter started (wraps naturally on `u32`).
    pub timestamp_ms: u32,
    /// Signed forward speed, m/s (negative in reverse).
    pub speed: f32,
    /// Current engine RPM.
    pub rpm: f32,
    /// Engine idle RPM.
    pub rpm_idle: f32,
    /// Engine redline / max RPM.
    pub rpm_max: f32,
    /// Current gear in Dryverpunk's convention: `0` = reverse, `-1` = neutral, `1..` = forward.
    pub gear: i32,
    /// Number of forward gears (0 if unknown).
    pub gear_count: i32,
    /// Throttle input, 0..1.
    pub throttle: f32,
    /// Brake input, 0..1.
    pub brake: f32,
    /// Clutch input, 0..1.
    pub clutch: f32,
    /// Handbrake input, 0..1.
    pub handbrake: f32,
    /// Steering input, -1..1 (right positive).
    pub steer: f32,
    /// Steering wheel rim angle, degrees (right positive).
    pub steer_deg: f32,
    /// Front road-wheel steering angle, degrees (right positive).
    pub road_wheel_deg: f32,
    /// Local-space linear acceleration `[right, up, forward]`, m/s^2.
    pub accel_local: [f32; 3],
    /// Local-space linear velocity `[right, up, forward]`, m/s.
    pub vel_local: [f32; 3],
    /// Yaw rate, rad/s (right turn positive).
    pub yaw_rate: f32,
    /// World heading, rad.
    pub heading: f32,
    /// Vehicle pitch, rad (nose up positive).
    pub pitch: f32,
    /// Vehicle roll, rad (right-side down positive).
    pub roll: f32,
    /// World position `[x, y, z]`, m (Cyberpunk z-up coordinates).
    pub world_pos: [f32; 3],
    /// Vehicle body slip angle, rad.
    pub body_slip: f32,
    /// Longitudinal / driven wheel slip estimate (0 = none, >1 = spinning).
    pub wheel_slip: f32,
    /// Whether the vehicle is airborne.
    pub in_air: bool,
    /// Wheel ground contact `[FL, FR, RL, RR]`.
    pub contact: [bool; 4],
    /// Per-wheel suspension damper force `[FL, FR, RL, RR]`, N.
    pub damper_force: [f32; 4],
    /// Per-wheel spring compression `[FL, FR, RL, RR]`, m (0 when airborne or unknown).
    pub suspension_compression: [f32; 4],
    /// Per-wheel total suspension travel `[FL, FR, RL, RR]`, m (0 if unknown).
    pub suspension_max_travel: [f32; 4],
    /// Per-wheel tire radius `[FL, FR, RL, RR]`, m (0 if unknown).
    pub tire_radius: [f32; 4],
    /// Per-wheel surface rumble `[FL, FR, RL, RR]`, `0..1`, from each wheel's `physMaterial`.
    pub surface_rumble: [f32; 4],
    /// Cumulative distance traveled while driving, meters.
    pub distance_m: f32,
    /// Manual gearbox engine stall state.
    pub stalled: bool,
    /// Riding a motorcycle.
    pub bike: bool,
    /// Vehicle mass, kg (0 if unknown).
    pub mass: f32,
    /// Flat-tire bitmask from the game.
    pub flat_tires: u8,
    /// Active FFB vibration cue enum value.
    pub ffb_cue: u8,
}

/// Encode `sample` into `out` using `protocol`. Clears `out` first and returns `true` if a
/// packet was written (`false` for [`Protocol::Off`]).
pub fn encode(protocol: Protocol, sample: &Sample, out: &mut Vec<u8>) -> bool {
    out.clear();
    match protocol {
        Protocol::Off => false,
        Protocol::ForzaDash => {
            out.extend_from_slice(&forza::encode_dash(sample));
            true
        }
        Protocol::ForzaHorizon => {
            out.extend_from_slice(&forza::encode_horizon(sample));
            true
        }
        Protocol::DryverpunkDebug => dryverpunk_debug::encode(sample, out),
    }
}

/// Smoothing time constant for derived linear acceleration, seconds.
const ACCEL_TAU: f32 = 0.05;
/// Clamp derived acceleration spikes (e.g. teleports or huge collisions) to keep dashboards sane.
const MAX_ACCEL_MPS2: f32 = 60.0;

/// Tracks local-space linear acceleration `[right, up, forward]` (m/s^2) from world-velocity
/// differences between ticks, projected onto the car's own (tilted) axes, avoiding
/// frame-rotation artifacts.
#[derive(Clone, Copy, Debug, Default)]
pub struct AccelTracker {
    last_world_vel: Option<[f32; 3]>,
    smoothed: [f32; 3],
}

impl AccelTracker {
    pub fn reset(&mut self) {
        self.last_world_vel = None;
        self.smoothed = [0.0; 3];
    }

    /// Update with this tick's [`Motion`] and elapsed `dt` (seconds), returning smoothed local
    /// acceleration `[right, up, forward]` in m/s^2.
    pub fn update(&mut self, motion: Option<Motion>, dt: f32) -> [f32; 3] {
        let Some(m) = motion else {
            self.reset();
            return [0.0; 3];
        };
        if !(dt.is_finite() && dt > 1e-4 && dt < 0.5) {
            self.last_world_vel = Some(m.world_velocity);
            return self.smoothed;
        }
        if let Some(prev) = self.last_world_vel {
            let dv = [0, 1, 2].map(|i| (m.world_velocity[i] - prev[i]) / dt);
            let raw = m
                .to_local(dv)
                .map(|a| a.clamp(-MAX_ACCEL_MPS2, MAX_ACCEL_MPS2));
            let alpha = dt / (ACCEL_TAU + dt);
            for (smoothed, r) in self.smoothed.iter_mut().zip(raw) {
                if r.is_finite() {
                    *smoothed += alpha * (r - *smoothed);
                }
            }
        }
        self.last_world_vel = Some(m.world_velocity);
        self.smoothed
    }
}

/// Paces packets at a target rate when it is only checked once per game frame.
///
/// Each send is due at the previous due time plus one interval rather than one interval
/// after the frame that sent, so frames arriving slightly early don't lose a whole frame and
/// the average rate matches the target whenever the frame rate is at least as high. Up to
/// two intervals late it keeps the schedule (one frame sends a little early to make up);
/// further behind (a hitch, a pause, a lower frame rate) it restarts from now instead of
/// sending a burst to catch up.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pacer {
    next: Option<Instant>,
}

impl Pacer {
    /// Whether a packet is due at `now` for `rate_hz` (clamped to `1..=240`); when it is, the
    /// next due time is scheduled.
    pub fn due(&mut self, now: Instant, rate_hz: u16) -> bool {
        let interval = Duration::from_secs_f64(1.0 / f64::from(rate_hz.clamp(1, 240)));
        let next = match self.next {
            None => now + interval,
            Some(next) if now < next => return false,
            Some(next) if now.saturating_duration_since(next) > interval * 2 => now + interval,
            Some(next) => next + interval,
        };
        self.next = Some(next);
        true
    }

    pub fn reset(&mut self) {
        self.next = None;
    }
}

/// Replace non-finite floats (`NaN`, `±inf`) with `0.0` before writing to wire formats.
pub(crate) fn finite(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_round_trip() {
        assert_eq!(Protocol::from_i32(0), Protocol::Off);
        assert_eq!(Protocol::from_i32(1), Protocol::ForzaDash);
        assert_eq!(Protocol::from_i32(2), Protocol::ForzaHorizon);
        assert_eq!(Protocol::from_i32(3), Protocol::DryverpunkDebug);
        assert_eq!(Protocol::from_i32(99), Protocol::Off);
        assert_eq!(Protocol::from_i32(-1), Protocol::Off);
    }

    #[test]
    fn encode_dispatches_each_protocol() {
        let sample = Sample {
            active: true,
            speed: 20.0,
            rpm: 4000.0,
            rpm_idle: 800.0,
            rpm_max: 7000.0,
            gear: 3,
            ..Sample::default()
        };
        let mut buf = Vec::new();
        assert!(!encode(Protocol::Off, &sample, &mut buf));
        assert!(buf.is_empty());

        assert!(encode(Protocol::ForzaDash, &sample, &mut buf));
        assert_eq!(buf.len(), forza::DASH_LEN);

        assert!(encode(Protocol::ForzaHorizon, &sample, &mut buf));
        assert_eq!(buf.len(), forza::HORIZON_LEN);

        assert!(encode(Protocol::DryverpunkDebug, &sample, &mut buf));
        assert_eq!(buf.len(), dryverpunk_debug::PACKET_LEN);
    }

    #[test]
    fn accel_tracker_projects_into_car_frame() {
        let mut tracker = AccelTracker::default();
        // Facing +y: forward = (0, 1), right = (1, 0).
        let base = Motion {
            v_x: 0.0,
            v_y: 0.0,
            heading: std::f32::consts::FRAC_PI_2,
            pitch: 0.0,
            roll: 0.0,
            world_velocity: [0.0, 10.0, 0.0],
            forward: [0.0, 1.0],
            axes: Motion::flat_axes([0.0, 1.0]),
            in_air: false,
            wheel_slip: 0.0,
        };
        assert_eq!(tracker.update(Some(base), 0.05), [0.0, 0.0, 0.0]);
        // Accelerate +5 m/s^2 right (+x) and +10 m/s^2 forward (+y) over 0.05 s.
        let next = Motion {
            world_velocity: [0.25, 10.5, 0.1],
            ..base
        };
        // With dt == ACCEL_TAU (0.05), alpha = 0.5.
        let a = tracker.update(Some(next), 0.05);
        assert!((a[0] - 2.5).abs() < 1e-4, "right accel: {}", a[0]);
        assert!((a[1] - 1.0).abs() < 1e-4, "up accel: {}", a[1]);
        assert!((a[2] - 5.0).abs() < 1e-4, "forward accel: {}", a[2]);

        // Leaving vehicle resets state.
        assert_eq!(tracker.update(None, 0.05), [0.0, 0.0, 0.0]);
    }

    #[test]
    fn accel_tracker_uses_the_tilted_car_frame() {
        // Nose 30 degrees up, facing +x: climbing at a steady speed reads no vertical accel,
        // and speeding up along the slope reads as forward only.
        let (s, c) = (0.5f32, 0.75f32.sqrt());
        let axes = [[0.0, -1.0, 0.0], [-s, 0.0, c], [c, 0.0, s]];
        let base = Motion {
            v_x: 10.0 * c,
            v_y: 0.0,
            heading: 0.0,
            pitch: s.asin(),
            roll: 0.0,
            world_velocity: [10.0 * c, 0.0, 10.0 * s],
            forward: [1.0, 0.0],
            axes,
            in_air: false,
            wheel_slip: 0.0,
        };
        assert!(base.to_local(base.world_velocity)[1].abs() < 1e-5);
        let mut tracker = AccelTracker::default();
        tracker.update(Some(base), 0.05);
        let next = Motion {
            world_velocity: [10.1 * c, 0.0, 10.1 * s],
            ..base
        };
        let a = tracker.update(Some(next), 0.05);
        assert!(a[1].abs() < 1e-3, "up accel: {}", a[1]);
        assert!((a[2] - 1.0).abs() < 1e-3, "forward accel: {}", a[2]);
    }

    #[test]
    fn pacer_holds_the_target_rate_at_a_matching_frame_rate() {
        let t0 = Instant::now();
        let mut pacer = Pacer::default();
        // 60 fps with +-0.3 ms jitter against a 60 Hz target.
        let mut t = Duration::ZERO;
        let mut sent = 0;
        for i in 0..600 {
            let jitter = if i % 2 == 0 { -300 } else { 300 };
            let frame = Duration::from_micros((16_667 + jitter) as u64);
            t += frame;
            if pacer.due(t0 + t, 60) {
                sent += 1;
            }
        }
        assert!(sent >= 595, "sent {sent} of 600");

        // 144 fps against 60 Hz: 60 per second, not 48.
        let mut pacer = Pacer::default();
        let frame = Duration::from_micros(6_944);
        let sent = (1..=1440)
            .filter(|i| pacer.due(t0 + frame * *i, 60))
            .count();
        assert!((598..=601).contains(&sent), "sent {sent} in 10 s");
    }

    #[test]
    fn pacer_restarts_after_a_hitch_instead_of_bursting() {
        let t0 = Instant::now();
        let mut pacer = Pacer::default();
        assert!(pacer.due(t0, 10));
        // One second late: sends once, then waits a full interval.
        let late = t0 + Duration::from_secs(1);
        assert!(pacer.due(late, 10));
        assert!(!pacer.due(late + Duration::from_millis(50), 10));
        assert!(pacer.due(late + Duration::from_millis(100), 10));
    }
}
