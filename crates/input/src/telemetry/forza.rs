//! Forza Data Out UDP binary encoders:
//! - **Car Dash** ([`DASH_LEN`] = 311 bytes): Forza Motorsport 7 / Forza Motorsport (2023).
//! - **Horizon Dash** ([`HORIZON_LEN`] = 324 bytes): Forza Horizon 4 / 5, identical to Car Dash
//!   except for a 12-byte placeholder block between the 232-byte Sled section and the 79-byte
//!   Dash tail, plus 1 trailing byte.
//!
//! Each packet is a `#[repr(C, packed)]` struct cast to bytes, little-endian. The Sled section is
//! in local car space: X right, Y up, Z forward.

use bytemuck::{Pod, Zeroable};

use super::{Sample, finite};

/// Size of the base Forza "Sled" physics section, bytes.
pub const SLED_LEN: usize = 232;
/// Extra padding inserted between Sled and Dash in Forza Horizon 4/5 packets, bytes.
pub const HORIZON_GAP: usize = 12;
/// Size of the Forza Motorsport 7 / 2023 "Car Dash" packet, bytes.
pub const DASH_LEN: usize = 311;
/// Size of the Forza Horizon 4 / 5 "Dash" packet, bytes.
pub const HORIZON_LEN: usize = 324;
/// Common default UDP port for Forza telemetry receivers (SimHub default; configurable in SIM
/// Dashboard).
pub const DEFAULT_PORT: u16 = 5300;

/// Fallback wheel radius (m) used only when per-wheel `tire_radius` is unreadable (`<= 0`, e.g.
/// before `WheeledPhysics` initializes or if a game patch moves wheel setup offsets).
const FALLBACK_WHEEL_RADIUS_M: f32 = 0.33;
/// Fallback suspension stroke (m) used only when per-wheel `suspension_max_travel` is unreadable.
const FALLBACK_SUSPENSION_TRAVEL_M: f32 = 0.50;
/// Damper force scale (N) used only for the fallback suspension estimate when `springCompression`
/// is unavailable (matches `ffb::road::ROAD_FULL`).
const DAMPER_TRAVEL_SCALE_N: f32 = 8000.0;
/// Cyberpunk vehicles have no fuel system; report full fuel so dashboards don't flash a permanent
/// low-fuel warning.
const FULL_FUEL: f32 = 1.0;

/// Compute `(normalized_0_to_1, meters)` per wheel `[FL, FR, RL, RR]` from `sample`, using real
/// `springCompression` and `suspension_max_travel` when readable and falling back to
/// `damper_force` otherwise.
pub(crate) fn suspension_values(s: &Sample) -> ([f32; 4], [f32; 4]) {
    let mut norm = [0.0f32; 4];
    let mut meters = [0.0f32; 4];
    for i in 0..4 {
        if s.in_air || !s.contact[i] {
            continue;
        }
        let max_travel = finite(s.suspension_max_travel[i]);
        let compression = finite(s.suspension_compression[i]).max(0.0);
        if max_travel > 0.01 {
            meters[i] = compression;
            norm[i] = (compression / max_travel).clamp(0.0, 1.0);
        } else if compression > 0.0 {
            meters[i] = compression;
            norm[i] = (compression / FALLBACK_SUSPENSION_TRAVEL_M).clamp(0.0, 1.0);
        } else {
            let delta = (finite(s.damper_force[i]) / DAMPER_TRAVEL_SCALE_N).clamp(-0.25, 0.25);
            norm[i] = (0.5 + delta).clamp(0.0, 1.0);
            meters[i] = norm[i] * FALLBACK_SUSPENSION_TRAVEL_M;
        }
    }
    (norm, meters)
}

/// Compute per-wheel angular speed (`rad/s`) from `speed / tire_radius`, falling back to
/// [`FALLBACK_WHEEL_RADIUS_M`] when a wheel's radius is unknown.
pub(crate) fn wheel_rotation_speeds(s: &Sample) -> [f32; 4] {
    let speed = finite(s.speed);
    std::array::from_fn(|i| {
        let r = finite(s.tire_radius[i]);
        let radius = if r > 0.05 { r } else { FALLBACK_WHEEL_RADIUS_M };
        speed / radius
    })
}
/// The Sled physics section, shared by both packets.
#[repr(C, packed)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Sled {
    /// 1 while driving, 0 in menus, paused or on foot.
    is_race_on: i32,
    timestamp_ms: u32,
    engine_max_rpm: f32,
    engine_idle_rpm: f32,
    current_engine_rpm: f32,
    /// Right, up, forward; m/s^2.
    acceleration: [f32; 3],
    /// Right, up, forward; m/s.
    velocity: [f32; 3],
    /// Pitch, yaw (right positive), roll; rad/s. Pitch and roll aren't read: 0.
    angular_velocity: [f32; 3],
    /// Clockwise from +Z, -pi..pi.
    yaw: f32,
    pitch: f32,
    roll: f32,
    /// 0 droop or in the air, 1 bump.
    normalized_suspension_travel: [f32; 4],
    /// The car's skid ratio on every wheel: no per-wheel ratio is read.
    tire_slip_ratio: [f32; 4],
    wheel_rotation_speed: [f32; 4],
    wheel_on_rumble_strip: [i32; 4],
    wheel_in_puddle_depth: [f32; 4],
    surface_rumble: [f32; 4],
    /// The body's slip angle on every wheel.
    tire_slip_angle: [f32; 4],
    tire_combined_slip: [f32; 4],
    suspension_travel_meters: [f32; 4],
    /// 1 while driving: some receivers drop packets with 0.
    car_ordinal: i32,
    car_class: i32,
    car_performance_index: i32,
    drivetrain_type: i32,
    num_cylinders: i32,
}

/// The Dash tail, shared by both packets.
#[repr(C, packed)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Dash {
    /// Forza's world is y-up: x, altitude, z.
    position: [f32; 3],
    speed: f32,
    power: f32,
    torque: f32,
    tire_temp: [f32; 4],
    boost: f32,
    /// 0..1; full, as Cyberpunk has no fuel.
    fuel: f32,
    distance_traveled: f32,
    best_lap: f32,
    last_lap: f32,
    current_lap: f32,
    current_race_time: f32,
    lap_number: u16,
    race_position: u8,
    accel: u8,
    brake: u8,
    clutch: u8,
    hand_brake: u8,
    /// 0 R, 1..=10 forward, 11 N.
    gear: u8,
    /// -127..127, right positive.
    steer: i8,
    normalized_driving_line: i8,
    normalized_ai_brake_difference: i8,
}

#[repr(C, packed)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MotorsportPacket {
    sled: Sled,
    dash: Dash,
}

#[repr(C, packed)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct HorizonPacket {
    sled: Sled,
    gap: [u8; HORIZON_GAP],
    dash: Dash,
    tail: u8,
}

const _: () = assert!(size_of::<Sled>() == SLED_LEN);
const _: () = assert!(size_of::<MotorsportPacket>() == DASH_LEN);
const _: () = assert!(size_of::<HorizonPacket>() == HORIZON_LEN);
const _: () = assert!(
    cfg!(target_endian = "little"),
    "Forza packets are little-endian"
);

/// Encode a 311-byte Forza Motorsport "Car Dash" packet.
pub fn encode_dash(sample: &Sample) -> [u8; DASH_LEN] {
    bytemuck::cast(MotorsportPacket {
        sled: Sled::new(sample),
        dash: Dash::new(sample),
    })
}

/// Encode a 324-byte Forza Horizon 4 / 5 packet.
pub fn encode_horizon(sample: &Sample) -> [u8; HORIZON_LEN] {
    bytemuck::cast(HorizonPacket {
        sled: Sled::new(sample),
        gap: [0; HORIZON_GAP],
        dash: Dash::new(sample),
        tail: 0,
    })
}

fn finite4(values: [f32; 4]) -> [f32; 4] {
    values.map(finite)
}

fn unit_u8(value: f32) -> u8 {
    (finite(value).clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Map Dryverpunk's gear convention (`0` = reverse, `-1` = neutral, `1..` = forward) to Forza's
/// `u8` gear byte (`0` = reverse, `1..=10` = forward, `11` = neutral).
pub fn forza_gear(gear: i32) -> u8 {
    match gear {
        0 => 0,
        g if g > 0 => g.min(10) as u8,
        _ => 11,
    }
}

/// Cyberpunk's heading turns counter-clockwise from +x; Forza's yaw clockwise from +Z
/// (Cyberpunk +y), in -pi..pi.
fn forza_yaw(heading: f32) -> f32 {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    (FRAC_PI_2 - finite(heading) + PI).rem_euclid(TAU) - PI
}

impl Sled {
    fn new(s: &Sample) -> Self {
        let (suspension_norm, suspension_meters) = suspension_values(s);
        let slip = finite(s.wheel_slip).max(0.0);
        let slip_angle = finite(s.body_slip);
        Self {
            is_race_on: i32::from(s.active),
            timestamp_ms: s.timestamp_ms,
            engine_max_rpm: finite(s.rpm_max).max(0.0),
            engine_idle_rpm: finite(s.rpm_idle).max(0.0),
            current_engine_rpm: finite(s.rpm).max(0.0),
            acceleration: s.accel_local.map(finite),
            velocity: s.vel_local.map(finite),
            angular_velocity: [0.0, finite(s.yaw_rate), 0.0],
            yaw: forza_yaw(s.heading),
            pitch: finite(s.pitch),
            roll: finite(s.roll),
            normalized_suspension_travel: finite4(suspension_norm),
            tire_slip_ratio: [slip; 4],
            wheel_rotation_speed: finite4(wheel_rotation_speeds(s)),
            surface_rumble: s.surface_rumble.map(|v| finite(v).clamp(0.0, 1.0)),
            tire_slip_angle: [slip_angle; 4],
            tire_combined_slip: [slip.hypot(slip_angle); 4],
            suspension_travel_meters: finite4(suspension_meters),
            car_ordinal: i32::from(s.active),
            ..Zeroable::zeroed()
        }
    }
}

impl Dash {
    fn new(s: &Sample) -> Self {
        Self {
            position: [s.world_pos[0], s.world_pos[2], s.world_pos[1]].map(finite),
            speed: finite(s.speed).abs(),
            fuel: FULL_FUEL,
            distance_traveled: finite(s.distance_m).max(0.0),
            current_race_time: s.timestamp_ms as f32 / 1000.0,
            accel: unit_u8(s.throttle),
            brake: unit_u8(s.brake),
            clutch: unit_u8(s.clutch),
            hand_brake: unit_u8(s.handbrake),
            gear: forza_gear(s.gear),
            steer: (finite(s.steer).clamp(-1.0, 1.0) * 127.0).round() as i8,
            ..Zeroable::zeroed()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_i32(buf: &[u8], offset: usize) -> i32 {
        i32::from_le_bytes(buf[offset..offset + 4].try_into().unwrap())
    }

    fn read_u32(buf: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(buf[offset..offset + 4].try_into().unwrap())
    }

    fn read_f32(buf: &[u8], offset: usize) -> f32 {
        f32::from_le_bytes(buf[offset..offset + 4].try_into().unwrap())
    }

    fn fixture() -> Sample {
        Sample {
            active: true,
            timestamp_ms: 12_345,
            speed: 33.5,
            rpm: 5200.0,
            rpm_idle: 850.0,
            rpm_max: 7500.0,
            gear: 4,
            gear_count: 6,
            throttle: 0.75,
            brake: 0.25,
            clutch: 0.5,
            handbrake: 1.0,
            steer: -0.5,
            accel_local: [4.9, 0.2, -3.1],
            vel_local: [1.5, 0.0, 33.5],
            yaw_rate: 0.42,
            heading: 1.23,
            pitch: 0.08,
            roll: -0.05,
            world_pos: [100.0, -250.0, 12.5],
            body_slip: 0.12,
            wheel_slip: 1.5,
            in_air: false,
            contact: [true, true, true, false],
            damper_force: [0.0; 4],
            suspension_compression: [0.30, 0.15, 0.24, 0.10],
            suspension_max_travel: [0.60, 0.60, 0.60, 0.60],
            tire_radius: [0.35, 0.35, 0.40, 0.40],
            surface_rumble: [0.08, 0.45, 0.08, 0.0],
            distance_m: 1500.0,
            ..Sample::default()
        }
    }

    #[test]
    fn dash_packet_layout_and_offsets() {
        let pkt = encode_dash(&fixture());
        assert_eq!(pkt.len(), 311);
        assert_eq!(read_i32(&pkt, 0), 1);
        assert_eq!(read_u32(&pkt, 4), 12_345);
        assert_eq!(read_f32(&pkt, 8), 7500.0);
        assert_eq!(read_f32(&pkt, 12), 850.0);
        assert_eq!(read_f32(&pkt, 16), 5200.0);
        assert_eq!(read_f32(&pkt, 20), 4.9);
        assert_eq!(read_f32(&pkt, 24), 0.2);
        assert_eq!(read_f32(&pkt, 28), -3.1);
        assert_eq!(read_f32(&pkt, 32), 1.5);
        assert_eq!(read_f32(&pkt, 40), 33.5);
        assert_eq!(read_f32(&pkt, 48), 0.42);
        assert!((read_f32(&pkt, 56) - (std::f32::consts::FRAC_PI_2 - 1.23)).abs() < 1e-6);
        assert_eq!(read_f32(&pkt, 60), 0.08);
        assert_eq!(read_f32(&pkt, 64), -0.05);
        // Suspension: real compression / max_travel for grounded wheels, 0.0 for airborne RR.
        assert!((read_f32(&pkt, 68) - 0.5).abs() < 1e-6); // 0.30 / 0.60
        assert!((read_f32(&pkt, 72) - 0.25).abs() < 1e-6); // 0.15 / 0.60
        assert_eq!(read_f32(&pkt, 80), 0.0); // RR airborne
        assert!((read_f32(&pkt, 196) - 0.30).abs() < 1e-6); // SuspensionTravelMeters FL
        assert_eq!(read_f32(&pkt, 208), 0.0); // SuspensionTravelMeters RR airborne
        // SurfaceRumble from per-wheel physMaterial roughness.
        assert_eq!(read_f32(&pkt, 148), 0.08);
        assert_eq!(read_f32(&pkt, 152), 0.45);
        // WheelRotationSpeed uses per-wheel tire_radius (0.35 front, 0.40 rear).
        assert!((read_f32(&pkt, 100) - 33.5 / 0.35).abs() < 1e-4);
        assert!((read_f32(&pkt, 108) - 33.5 / 0.40).abs() < 1e-4);
        assert_eq!(read_f32(&pkt, 84), 1.5);
        assert_eq!(read_i32(&pkt, 212), 1);
        assert_eq!(read_i32(&pkt, 216), 0); // CarClass unavailable

        // Dash tail starts at 232: Position (x, z, y)=232..244, Speed=244, Fuel=276, Distance=280.
        assert_eq!(read_f32(&pkt, 232), 100.0);
        assert_eq!(read_f32(&pkt, 236), 12.5);
        assert_eq!(read_f32(&pkt, 240), -250.0);
        assert_eq!(read_f32(&pkt, 244), 33.5);
        assert_eq!(read_f32(&pkt, 276), 1.0);
        assert_eq!(read_f32(&pkt, 280), 1500.0);
        assert_eq!(pkt[303], 191); // round(0.75 * 255)
        assert_eq!(pkt[304], 64); // round(0.25 * 255)
        assert_eq!(pkt[305], 128); // round(0.50 * 255)
        assert_eq!(pkt[306], 255); // handbrake
        assert_eq!(pkt[307], 4); // 4th gear
        assert_eq!(pkt[308] as i8, -64); // round(-0.5 * 127)
    }

    #[test]
    fn horizon_packet_shifts_dash_tail_by_12_bytes() {
        let s = fixture();
        let dash = encode_dash(&s);
        let horizon = encode_horizon(&s);
        assert_eq!(horizon.len(), 324);
        assert_eq!(&horizon[..232], &dash[..232]);
        assert_eq!(&horizon[232..244], &[0u8; 12]);
        assert_eq!(&horizon[244..323], &dash[232..311]);
        assert_eq!(horizon[323], 0);
        // Spot-check FH5 offsets: Speed=256, Accel=315, Gear=319, Steer=320.
        assert_eq!(read_f32(&horizon, 256), 33.5);
        assert_eq!(horizon[315], 191);
        assert_eq!(horizon[319], 4);
        assert_eq!(horizon[320] as i8, -64);
    }

    #[test]
    fn yaw_is_clockwise_from_forza_z() {
        use std::f32::consts::{FRAC_PI_2, PI};
        let yaw = |heading: f32| {
            read_f32(
                &encode_dash(&Sample {
                    heading,
                    ..Sample::default()
                }),
                56,
            )
        };
        // Facing Cyberpunk +y (Forza +Z): 0. Facing +x (Forza +X, a quarter turn right): pi/2.
        assert!(yaw(FRAC_PI_2).abs() < 1e-6);
        assert!((yaw(0.0) - FRAC_PI_2).abs() < 1e-6);
        assert!((yaw(PI) + FRAC_PI_2).abs() < 1e-6);
        // A right turn lowers the heading and raises the yaw, like AngularVelocityY.
        assert!(yaw(0.1) < yaw(0.0));
    }

    #[test]
    fn gear_mapping_covers_reverse_neutral_and_forward() {
        assert_eq!(forza_gear(0), 0); // Reverse
        assert_eq!(forza_gear(-1), 11); // Neutral
        assert_eq!(forza_gear(1), 1);
        assert_eq!(forza_gear(6), 6);
        assert_eq!(forza_gear(12), 10); // Clamped to Forza's 10 forward gears
    }

    #[test]
    fn non_finite_inputs_encode_as_zero_and_reverse_speed_is_positive() {
        let s = Sample {
            active: true,
            speed: -12.0,
            rpm: f32::NAN,
            accel_local: [f32::INFINITY, f32::NEG_INFINITY, f32::NAN],
            throttle: f32::NAN,
            steer: f32::NAN,
            gear: 0,
            ..Sample::default()
        };
        let pkt = encode_dash(&s);
        assert_eq!(read_f32(&pkt, 16), 0.0);
        assert_eq!(read_f32(&pkt, 20), 0.0);
        assert_eq!(read_f32(&pkt, 244), 12.0);
        assert_eq!(pkt[303], 0);
        assert_eq!(pkt[307], 0);
        assert_eq!(pkt[308], 0);
    }
}
