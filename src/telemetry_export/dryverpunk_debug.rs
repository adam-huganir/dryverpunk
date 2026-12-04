//! Dryverpunk's `dryverpunk-debug` v1 binary UDP telemetry format
//! (`telemetry.protocol = dryverpunk_debug`).
//!
//! All multi-byte values are little-endian and 4-byte aligned.
//!
//! Layout (`236` bytes total):
//! - **Header (`0..8`)**: `"DRVP"` magic (`[u8; 4]`), protocol version (`u16 = 1`), packet length
//!   (`u16 = 236`).
//! - **Forza-equivalent real channels (`8..184`)**: every field Forza Data Out carries that
//!   Cyberpunk actually provides, in the same logical order, omitting unavailable Forza fields
//!   (no lap/race/AI/fuel/tire-temp/boost/power/torque/car-class/cylinder/drivetrain/pitch-roll-rate
//!   stubs) and keeping full `f32` precision for pedals/steering and native scalar values for slip.
//! - **Dryverpunk-specific channels (`184..236`)**: forward gear count, physical steering-rim
//!   angle, front road-wheel angle, vehicle mass, per-wheel tire radii, per-wheel damper forces,
//!   flat-tire bitmask and active FFB vibration cue.
//!
//! | Offset | Type | Field | Notes |
//! | --- | --- | --- | --- |
//! | `0` | `[u8; 4]` | `magic` | `"DRVP"` |
//! | `4` | `u16` | `version` | `1` |
//! | `6` | `u16` | `packet_len` | `236` |
//! | `8` | `u32` | `flags` | bit 0 `active`, 1 `in_air`, 2 `stalled`, 3 `bike`, 4..7 `contact[FL,FR,RL,RR]` |
//! | `12` | `u32` | `timestamp_ms` | Monotonic ms |
//! | `16` | `f32` | `rpm_max` | Engine redline RPM |
//! | `20` | `f32` | `rpm_idle` | Engine idle RPM |
//! | `24` | `f32` | `rpm` | Current engine RPM |
//! | `28` | `[f32; 3]` | `accel_local` | `[right, up, forward]` m/s^2 |
//! | `40` | `[f32; 3]` | `vel_local` | `[right, up, forward]` m/s |
//! | `52` | `f32` | `yaw_rate` | rad/s, right positive |
//! | `56` | `[f32; 3]` | `orientation` | `[yaw (heading), pitch, roll]` rad |
//! | `68` | `[f32; 4]` | `suspension_norm` | `[FL, FR, RL, RR]` 0..1 |
//! | `84` | `[f32; 4]` | `suspension_meters` | `[FL, FR, RL, RR]` m |
//! | `100` | `[f32; 4]` | `wheel_rotation_rad_s` | `[FL, FR, RL, RR]` rad/s |
//! | `116` | `[f32; 4]` | `surface_rumble` | `[FL, FR, RL, RR]` 0..1 |
//! | `132` | `f32` | `wheel_slip` | Longitudinal `IsSkidding` threshold |
//! | `136` | `f32` | `body_slip` | Vehicle body slip angle, rad |
//! | `140` | `[f32; 3]` | `world_pos` | `[x, y, z]` m (Cyberpunk z-up) |
//! | `152` | `f32` | `speed` | Signed forward speed, m/s (negative in reverse) |
//! | `156` | `f32` | `distance_m` | Cumulative distance traveled, m |
//! | `160` | `f32` | `throttle` | `0..1` |
//! | `164` | `f32` | `brake` | `0..1` |
//! | `168` | `f32` | `clutch` | `0..1` |
//! | `172` | `f32` | `handbrake` | `0..1` |
//! | `176` | `f32` | `steer` | `-1..1`, right positive |
//! | `180` | `i32` | `gear` | `0` = R, `-1` = N, `1..` = forward |
//! | `184` | `i32` | `gear_count` | Forward gear count (0 if unknown) |
//! | `188` | `f32` | `steer_deg` | Physical rim angle, deg, right positive |
//! | `192` | `f32` | `road_wheel_deg` | Front road-wheel angle, deg, right positive |
//! | `196` | `f32` | `mass` | Vehicle total mass, kg |
//! | `200` | `[f32; 4]` | `tire_radius` | `[FL, FR, RL, RR]` m (0 if unknown) |
//! | `216` | `[f32; 4]` | `damper_force` | `[FL, FR, RL, RR]` N |
//! | `232` | `u8` | `flat_tires` | Flat-tire bitmask |
//! | `233` | `u8` | `ffb_cue` | Active FFB vibration cue enum value |
//! | `234` | `[u8; 2]` | `reserved` | Zero |

use super::{Sample, finite, forza};

/// 4-byte packet magic (`"DRVP"`).
pub const MAGIC: [u8; 4] = *b"DRVP";
/// Wire protocol version.
pub const VERSION: u16 = 1;
/// Total size of a v1 `dryverpunk-debug` packet, bytes.
pub const PACKET_LEN: usize = 236;

/// Bit flags in the `u32` at offset `8`.
pub mod flag {
    pub const ACTIVE: u32 = 1 << 0;
    pub const IN_AIR: u32 = 1 << 1;
    pub const STALLED: u32 = 1 << 2;
    pub const BIKE: u32 = 1 << 3;
    pub const CONTACT_FL: u32 = 1 << 4;
    pub const CONTACT_FR: u32 = 1 << 5;
    pub const CONTACT_RL: u32 = 1 << 6;
    pub const CONTACT_RR: u32 = 1 << 7;
}

fn write_u16(buf: &mut [u8], offset: usize, value: u16) {
    buf[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(buf: &mut [u8], offset: usize, value: u32) {
    buf[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write_i32(buf: &mut [u8], offset: usize, value: i32) {
    buf[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write_f32(buf: &mut [u8], offset: usize, value: f32) {
    buf[offset..offset + 4].copy_from_slice(&finite(value).to_le_bytes());
}

fn write_f32x3(buf: &mut [u8], offset: usize, values: [f32; 3]) {
    for (i, v) in values.into_iter().enumerate() {
        write_f32(buf, offset + i * 4, v);
    }
}

fn write_f32x4(buf: &mut [u8], offset: usize, values: [f32; 4]) {
    for (i, v) in values.into_iter().enumerate() {
        write_f32(buf, offset + i * 4, v);
    }
}

/// Encode `sample` into a fixed 236-byte v1 `dryverpunk-debug` packet.
pub fn encode_packet(s: &Sample) -> [u8; PACKET_LEN] {
    let mut buf = [0u8; PACKET_LEN];

    // Header (0..8)
    buf[0..4].copy_from_slice(&MAGIC);
    write_u16(&mut buf, 4, VERSION);
    write_u16(&mut buf, 6, PACKET_LEN as u16);

    // Part 1: Forza-equivalent real channels (8..184)
    let mut flags = 0u32;
    if s.active {
        flags |= flag::ACTIVE;
    }
    if s.in_air {
        flags |= flag::IN_AIR;
    }
    if s.stalled {
        flags |= flag::STALLED;
    }
    if s.bike {
        flags |= flag::BIKE;
    }
    for (i, &on) in s.contact.iter().enumerate() {
        if on {
            flags |= 1 << (4 + i);
        }
    }
    write_u32(&mut buf, 8, flags);
    write_u32(&mut buf, 12, s.timestamp_ms);

    write_f32(&mut buf, 16, s.rpm_max.max(0.0));
    write_f32(&mut buf, 20, s.rpm_idle.max(0.0));
    write_f32(&mut buf, 24, s.rpm.max(0.0));

    write_f32x3(&mut buf, 28, s.accel_local);
    write_f32x3(&mut buf, 40, s.vel_local);
    write_f32(&mut buf, 52, s.yaw_rate);
    write_f32x3(&mut buf, 56, [s.heading, s.pitch, s.roll]);

    let (suspension_norm, suspension_meters) = forza::suspension_values(s);
    write_f32x4(&mut buf, 68, suspension_norm);
    write_f32x4(&mut buf, 84, suspension_meters);
    write_f32x4(&mut buf, 100, forza::wheel_rotation_speeds(s));
    write_f32x4(
        &mut buf,
        116,
        s.surface_rumble.map(|v| finite(v).clamp(0.0, 1.0)),
    );

    write_f32(&mut buf, 132, finite(s.wheel_slip).max(0.0));
    write_f32(&mut buf, 136, s.body_slip);
    write_f32x3(&mut buf, 140, s.world_pos);
    write_f32(&mut buf, 152, s.speed);
    write_f32(&mut buf, 156, finite(s.distance_m).max(0.0));

    write_f32(&mut buf, 160, finite(s.throttle).clamp(0.0, 1.0));
    write_f32(&mut buf, 164, finite(s.brake).clamp(0.0, 1.0));
    write_f32(&mut buf, 168, finite(s.clutch).clamp(0.0, 1.0));
    write_f32(&mut buf, 172, finite(s.handbrake).clamp(0.0, 1.0));
    write_f32(&mut buf, 176, finite(s.steer).clamp(-1.0, 1.0));
    write_i32(&mut buf, 180, s.gear);

    // Part 2: Dryverpunk-specific channels (184..236)
    write_i32(&mut buf, 184, s.gear_count);
    write_f32(&mut buf, 188, s.steer_deg);
    write_f32(&mut buf, 192, s.road_wheel_deg);
    write_f32(&mut buf, 196, finite(s.mass).max(0.0));
    write_f32x4(&mut buf, 200, s.tire_radius.map(|r| finite(r).max(0.0)));
    write_f32x4(&mut buf, 216, s.damper_force);
    buf[232] = s.flat_tires;
    buf[233] = s.ffb_cue;
    // 234..236: reserved zero bytes

    buf
}

/// Encode `sample` into `out` using Dryverpunk's `dryverpunk-debug` v1 binary format.
pub fn encode(sample: &Sample, out: &mut Vec<u8>) -> bool {
    out.extend_from_slice(&encode_packet(sample));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_u16(buf: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes(buf[offset..offset + 2].try_into().unwrap())
    }

    fn read_u32(buf: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(buf[offset..offset + 4].try_into().unwrap())
    }

    fn read_i32(buf: &[u8], offset: usize) -> i32 {
        i32::from_le_bytes(buf[offset..offset + 4].try_into().unwrap())
    }

    fn read_f32(buf: &[u8], offset: usize) -> f32 {
        f32::from_le_bytes(buf[offset..offset + 4].try_into().unwrap())
    }

    #[test]
    fn encodes_header_forza_channels_and_dryverpunk_extras() {
        let s = Sample {
            active: true,
            timestamp_ms: 98_765,
            speed: -8.5,
            rpm: 4100.0,
            rpm_idle: 800.0,
            rpm_max: 7200.0,
            gear: 0,
            gear_count: 6,
            throttle: 0.6,
            brake: 0.2,
            clutch: 0.1,
            handbrake: 0.0,
            steer: -0.45,
            steer_deg: -202.5,
            road_wheel_deg: -18.0,
            accel_local: [2.1, -0.3, -4.5],
            vel_local: [0.4, 0.0, -8.5],
            yaw_rate: -0.35,
            heading: 1.5,
            pitch: 0.04,
            roll: -0.02,
            world_pos: [12.0, -34.0, 5.5],
            body_slip: 0.09,
            wheel_slip: 0.75,
            in_air: false,
            contact: [true, true, false, true],
            damper_force: [100.0, -200.0, 0.0, 50.0],
            suspension_compression: [0.24, 0.18, 0.10, 0.30],
            suspension_max_travel: [0.60, 0.60, 0.60, 0.60],
            tire_radius: [0.34, 0.34, 0.38, 0.38],
            surface_rumble: [0.08, 0.45, 0.0, 0.08],
            distance_m: 420.5,
            stalled: true,
            bike: false,
            mass: 1650.0,
            flat_tires: 0b0100,
            ffb_cue: 3,
        };

        let pkt = encode_packet(&s);
        assert_eq!(pkt.len(), PACKET_LEN);
        assert_eq!(&pkt[0..4], b"DRVP");
        assert_eq!(read_u16(&pkt, 4), VERSION);
        assert_eq!(read_u16(&pkt, 6), PACKET_LEN as u16);

        let expected_flags =
            flag::ACTIVE | flag::STALLED | flag::CONTACT_FL | flag::CONTACT_FR | flag::CONTACT_RR;
        assert_eq!(read_u32(&pkt, 8), expected_flags);
        assert_eq!(read_u32(&pkt, 12), 98_765);
        assert_eq!(read_f32(&pkt, 16), 7200.0);
        assert_eq!(read_f32(&pkt, 20), 800.0);
        assert_eq!(read_f32(&pkt, 24), 4100.0);
        assert_eq!(read_f32(&pkt, 28), 2.1);
        assert_eq!(read_f32(&pkt, 40), 0.4);
        assert_eq!(read_f32(&pkt, 52), -0.35);
        assert_eq!(read_f32(&pkt, 56), 1.5);
        assert_eq!(read_f32(&pkt, 60), 0.04);
        assert_eq!(read_f32(&pkt, 64), -0.02);
        // Suspension: RL airborne -> 0.0; FL 0.24 / 0.60 = 0.4.
        assert!((read_f32(&pkt, 68) - 0.4).abs() < 1e-6);
        assert_eq!(read_f32(&pkt, 76), 0.0);
        assert!((read_f32(&pkt, 84) - 0.24).abs() < 1e-6);
        assert_eq!(read_f32(&pkt, 92), 0.0);
        // Wheel rotation speed: signed speed / per-wheel tire radius.
        assert!((read_f32(&pkt, 100) - (-8.5 / 0.34)).abs() < 1e-4);
        assert!((read_f32(&pkt, 108) - (-8.5 / 0.38)).abs() < 1e-4);
        assert_eq!(read_f32(&pkt, 120), 0.45);
        assert_eq!(read_f32(&pkt, 132), 0.75);
        assert_eq!(read_f32(&pkt, 136), 0.09);
        assert_eq!(read_f32(&pkt, 140), 12.0);
        assert_eq!(read_f32(&pkt, 144), -34.0);
        assert_eq!(read_f32(&pkt, 148), 5.5);
        assert_eq!(read_f32(&pkt, 152), -8.5); // signed forward speed preserved
        assert_eq!(read_f32(&pkt, 156), 420.5);
        assert_eq!(read_f32(&pkt, 160), 0.6);
        assert_eq!(read_f32(&pkt, 176), -0.45);
        assert_eq!(read_i32(&pkt, 180), 0);

        // Part 2: Dryverpunk extras
        assert_eq!(read_i32(&pkt, 184), 6);
        assert_eq!(read_f32(&pkt, 188), -202.5);
        assert_eq!(read_f32(&pkt, 192), -18.0);
        assert_eq!(read_f32(&pkt, 196), 1650.0);
        assert_eq!(read_f32(&pkt, 200), 0.34);
        assert_eq!(read_f32(&pkt, 208), 0.38);
        assert_eq!(read_f32(&pkt, 220), -200.0);
        assert_eq!(pkt[232], 0b0100);
        assert_eq!(pkt[233], 3);
        assert_eq!(&pkt[234..236], &[0, 0]);
    }
}
