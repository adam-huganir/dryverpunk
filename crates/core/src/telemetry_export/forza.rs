//! Forza Data Out UDP binary encoders:
//! - **Car Dash** ([`DASH_LEN`] = 311 bytes): Forza Motorsport 7 / Forza Motorsport (2023).
//! - **Horizon Dash** ([`HORIZON_LEN`] = 324 bytes): Forza Horizon 4 / 5, identical to Car Dash
//!   except for a 12-byte placeholder block between the 232-byte Sled section and the 79-byte
//!   Dash tail, plus 1 trailing byte.
//!
//! All multi-byte fields are little-endian. Coordinate convention in the Forza Sled section is
//! local car space with X = right, Y = up, Z = forward.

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
/// Encode a 311-byte Forza Motorsport "Car Dash" packet.
pub fn encode_dash(sample: &Sample) -> [u8; DASH_LEN] {
    let mut buf = [0u8; DASH_LEN];
    write_sled(&mut buf, sample);
    write_dash_tail(&mut buf, SLED_LEN, sample);
    buf
}

/// Encode a 324-byte Forza Horizon 4 / 5 packet.
pub fn encode_horizon(sample: &Sample) -> [u8; HORIZON_LEN] {
    let mut buf = [0u8; HORIZON_LEN];
    write_sled(&mut buf, sample);
    write_dash_tail(&mut buf, SLED_LEN + HORIZON_GAP, sample);
    buf
}

fn write_i32(buf: &mut [u8], offset: usize, value: i32) {
    buf[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(buf: &mut [u8], offset: usize, value: u32) {
    buf[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write_f32(buf: &mut [u8], offset: usize, value: f32) {
    buf[offset..offset + 4].copy_from_slice(&finite(value).to_le_bytes());
}

fn write_f32x4(buf: &mut [u8], offset: usize, values: [f32; 4]) {
    for (i, v) in values.into_iter().enumerate() {
        write_f32(buf, offset + i * 4, v);
    }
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

/// Write the 232-byte Sled physics header into `buf[0..232]`.
fn write_sled(buf: &mut [u8], s: &Sample) {
    // 0: s32 IsRaceOn (1 when actively driving, 0 in menus/paused/on foot)
    write_i32(buf, 0, i32::from(s.active));
    // 4: u32 TimestampMS
    write_u32(buf, 4, s.timestamp_ms);
    // 8..20: f32 EngineMaxRpm, EngineIdleRpm, CurrentEngineRpm
    write_f32(buf, 8, s.rpm_max.max(0.0));
    write_f32(buf, 12, s.rpm_idle.max(0.0));
    write_f32(buf, 16, s.rpm.max(0.0));
    // 20..32: f32 AccelerationX (right), Y (up), Z (forward), m/s^2
    write_f32(buf, 20, s.accel_local[0]);
    write_f32(buf, 24, s.accel_local[1]);
    write_f32(buf, 28, s.accel_local[2]);
    // 32..44: f32 VelocityX (right), Y (up), Z (forward), m/s
    write_f32(buf, 32, s.vel_local[0]);
    write_f32(buf, 36, s.vel_local[1]);
    write_f32(buf, 40, s.vel_local[2]);
    // 44..56: f32 AngularVelocityX (pitch), Y (yaw, right+), Z (roll), rad/s.
    // Pitch and roll rates stay 0.0: PhysicsData +0x24/+0x28 are unchecked on game 2.50
    // (docs/internals/memory-layout.md#rigid-body) and the script API has no GetAngularVelocity.
    write_f32(buf, 44, 0.0);
    write_f32(buf, 48, s.yaw_rate);
    write_f32(buf, 52, 0.0);
    // 56..68: f32 Yaw, Pitch, Roll, rad. Forza's yaw turns clockwise from +Z (Cyberpunk +y,
    // see the position mapping) in -pi..pi; Cyberpunk's heading turns counter-clockwise from +x.
    let yaw = (std::f32::consts::FRAC_PI_2 - finite(s.heading) + std::f32::consts::PI)
        .rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI;
    write_f32(buf, 56, yaw);
    write_f32(buf, 60, s.pitch);
    write_f32(buf, 64, s.roll);

    // 68..84: f32 NormalizedSuspensionTravel[FL, FR, RL, RR] (0 = full droop / air, 1 = bump)
    // 196..212: f32 SuspensionTravelMeters[FL, FR, RL, RR]
    let (suspension_norm, suspension_meters) = suspension_values(s);
    write_f32x4(buf, 68, suspension_norm);

    // 84..100: f32 TireSlipRatio[FL, FR, RL, RR] (0 = grip, >1 = slip).
    // Broadcast from global IsSkidding threshold: VehicleDef.MeanSlipRatio stays 0 and per-wheel
    // memory +0x118 (`slip?`) still has unconfirmed scale/sign (docs/internals/memory-layout.md).
    let slip = finite(s.wheel_slip).max(0.0);
    write_f32x4(buf, 84, [slip; 4]);

    // 100..116: f32 WheelRotationSpeed[FL, FR, RL, RR], rad/s
    write_f32x4(buf, 100, wheel_rotation_speeds(s));

    // 116..132: s32 WheelOnRumbleStrip[4] — left 0 (Cyberpunk has no track rumble-strip flag).
    // 132..148: f32 WheelInPuddleDepth[4] — left 0 (VehicleDef.IsInWater stays 0; no puddle depth).
    // 148..164: f32 SurfaceRumble[FL, FR, RL, RR] — 0..1 from per-wheel physMaterial roughness.
    let rumble = s.surface_rumble.map(|v| finite(v).clamp(0.0, 1.0));
    write_f32x4(buf, 148, rumble);

    // 164..180: f32 TireSlipAngle[FL, FR, RL, RR].
    // Broadcast from chassis body_slip: Cyberpunk exposes no per-wheel slip angle.
    let slip_angle = finite(s.body_slip);
    write_f32x4(buf, 164, [slip_angle; 4]);

    // 180..196: f32 TireCombinedSlip[FL, FR, RL, RR]
    let combined = slip.hypot(slip_angle);
    write_f32x4(buf, 180, [combined; 4]);

    // 196..212: f32 SuspensionTravelMeters[FL, FR, RL, RR]
    write_f32x4(buf, 196, suspension_meters);

    // 212..232: Car metadata.
    // CarOrdinal: Cyberpunk cars have no Forza IDs; emit 1 while active (0 otherwise) because
    // some Forza receivers ignore packets with CarOrdinal == 0.
    write_i32(buf, 212, i32::from(s.active));
    // 216: CarClass — left 0 (Forza-only class rating; no Cyberpunk equivalent).
    // 220: CarPerformanceIndex — left 0 (Forza-only PI score; no Cyberpunk equivalent).
    // 224: DrivetrainType — left 0 (VehicleUIData.DriveLayout / VehicleWheelRole.IsDrive are not
    //      plumbed from TweakDB to the plugin yet).
    // 228: NumCylinders — left 0 (not present in Cyberpunk's vehicle TweakDB records).
}

/// Write the 79-byte Dash tail starting at `base` (`232` for Motorsport, `244` for Horizon).
fn write_dash_tail(buf: &mut [u8], base: usize, s: &Sample) {
    // base + 0..12: f32 PositionX, PositionY (altitude), PositionZ, m.
    // Convert Cyberpunk world z-up (x, y, z) to Forza world y-up (x, z, y).
    write_f32(buf, base, s.world_pos[0]);
    write_f32(buf, base + 4, s.world_pos[2]);
    write_f32(buf, base + 8, s.world_pos[1]);
    // base + 12: f32 Speed, m/s (non-negative magnitude)
    write_f32(buf, base + 12, finite(s.speed).abs());
    // base + 16: f32 Power (W) — left 0 (no live engine power readout; TweakDB Horsepower is static).
    // base + 20: f32 Torque (Nm) — left 0 (wheel +0xEC driveTorque? units/scale are unconfirmed).
    // base + 24..40: f32 TireTemp[4] — left 0 (Cyberpunk does not simulate tire temperature).
    // base + 40: f32 Boost (PSI) — left 0 (Cyberpunk does not simulate turbo/supercharger boost).
    // base + 44: f32 Fuel (0..1) — constant FULL_FUEL (no fuel system in Cyberpunk).
    write_f32(buf, base + 44, FULL_FUEL);
    // base + 48: f32 DistanceTraveled, m
    write_f32(buf, base + 48, finite(s.distance_m).max(0.0));
    // base + 52..64: BestLap, LastLap, CurrentLap — left 0 (open-world driving; no lap timer).
    // base + 64: f32 CurrentRaceTime, s
    write_f32(buf, base + 64, s.timestamp_ms as f32 / 1000.0);
    // base + 68..70: u16 LapNumber — left 0 (no laps).
    // base + 70: u8 RacePosition — left 0 (no race grid).
    // base + 71..75: u8 Accel, Brake, Clutch, HandBrake (0..255)
    buf[base + 71] = unit_u8(s.throttle);
    buf[base + 72] = unit_u8(s.brake);
    buf[base + 73] = unit_u8(s.clutch);
    buf[base + 74] = unit_u8(s.handbrake);
    // base + 75: u8 Gear (0 = R, 1..10 = forward, 11 = N)
    buf[base + 75] = forza_gear(s.gear);
    // base + 76: s8 Steer (-127..127, right positive)
    let steer_i8 = (finite(s.steer).clamp(-1.0, 1.0) * 127.0).round() as i8;
    buf[base + 76] = steer_i8 as u8;
    // base + 77: s8 NormalizedDrivingLine — left 0 (no racing line telemetry).
    // base + 78: s8 NormalizedAIBrakeDifference — left 0 (no AI braking line telemetry).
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
