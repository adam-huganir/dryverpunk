//! Reading and writing the player vehicle's native `Transmission` struct at
//! `[vehicle + TRANSMISSION]` (docs/internals/memory-layout.md#transmission).
//!
//! [`read_state`] snapshots the inline `GearData[8]` table and live gear fields (`targetGear`,
//! `engagedGear`, `prevGear`) after checking the back-pointer to `vehicle` and value ranges.
//! `gear_writer.rs` writes the gears.

use dryverpunk_logic::car::GearSpec;

use super::mem::{ptr_at, read};
use super::offsets::{
    ENGAGED_GEAR, GEAR_DATA_SIZE, GEAR_IS_REVERSE, GEAR_MAX_RPM, GEAR_MAX_SPEED, GEAR_MIN_RPM,
    GEAR_MIN_SPEED, GEAR_TORQUE_MUL, MAX_GEARS, PREV_GEAR, TARGET_GEAR, TRANSMISSION,
    TRANSMISSION_GEAR_COUNT, TRANSMISSION_GEARS, TRANSMISSION_TIRE_RADIUS, TRANSMISSION_VEHICLE,
};

/// Maximum forward gears stored in `Transmission::gears[8]` (index `0` is reverse).
pub const MAX_FORWARD_GEARS: usize = MAX_GEARS - 1;

/// Bytes read from `Transmission` in a single snapshot (through `PREV_GEAR`).
const SNAPSHOT_SIZE: usize = PREV_GEAR + 4;
const MAX_PLAUSIBLE_SPEED_MPS: f32 = 500.0;
const MAX_PLAUSIBLE_RPM: f32 = 30_000.0;
const MAX_PLAUSIBLE_TORQUE_MUL: f32 = 100.0;
const MAX_PLAUSIBLE_TIRE_RADIUS_M: f32 = 5.0;

/// Snapshot of the player vehicle's native `Transmission` state for one tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransmissionState {
    forward_count: usize,
    min_speeds: [f32; MAX_FORWARD_GEARS],
    max_speeds: [f32; MAX_FORWARD_GEARS],
    min_rpms: [f32; MAX_FORWARD_GEARS],
    max_rpms: [f32; MAX_FORWARD_GEARS],
    torque_muls: [f32; MAX_FORWARD_GEARS],
    /// Target gear (`+0x1C4`): `-1` neutral, `0` reverse, `1..=forward_count`.
    pub target_gear: i32,
    /// Engaged gear (`+0x1C8`): `-1` neutral/shifting, `0` reverse, `1..=forward_count`.
    pub engaged_gear: i32,
    /// Previous engaged gear (`+0x1CC`).
    pub prev_gear: i32,
    /// Driven tire radius cached on the transmission (m, `+0x1A0`).
    pub driven_tire_radius: f32,
}

impl TransmissionState {
    /// Number of forward gears (`1..=MAX_FORWARD_GEARS`).
    pub fn forward_count(&self) -> i32 {
        self.forward_count as i32
    }

    /// Forward gears' `maxEngineRPM`, 1st first.
    pub fn max_rpms(&self) -> &[f32] {
        &self.max_rpms[..self.forward_count]
    }

    /// The forward gears, 1st first.
    pub fn gears(&self) -> Vec<GearSpec> {
        (0..self.forward_count)
            .map(|i| GearSpec {
                min_speed_m_s: self.min_speeds[i],
                max_speed_m_s: self.max_speeds[i],
                min_rpm: self.min_rpms[i],
                max_rpm: self.max_rpms[i],
                torque_multiplier: self.torque_muls[i],
            })
            .collect()
    }

    /// Forward gear `gear`'s `maxEngineRPM` (1st is `1`), if in range.
    pub fn gear_max_rpm(&self, gear: i32) -> Option<f32> {
        let index = usize::try_from(gear).ok()?.checked_sub(1)?;
        self.max_rpms().get(index).copied()
    }

    /// The gear the transmission is in or going into: `engaged_gear`, or `target_gear` while
    /// the automatic is mid-shift (`engaged_gear == -1` with a target gear set).
    pub fn live_gear(&self) -> i32 {
        if self.engaged_gear == -1 && self.target_gear >= 0 {
            self.target_gear
        } else {
            self.engaged_gear
        }
    }

    /// Forward gear to adopt when switching manual gearbox on while moving: prefers
    /// `engaged_gear`, falling back to `target_gear` if the automatic is mid-shift.
    pub fn adopt_gear(&self) -> Option<u8> {
        let gear = if self.engaged_gear >= 1 {
            self.engaged_gear
        } else if self.target_gear >= 1 {
            self.target_gear
        } else {
            return None;
        };
        u8::try_from(gear).ok()
    }
}

fn le_usize(buf: &[u8; SNAPSHOT_SIZE], off: usize) -> usize {
    usize::from_le_bytes(buf[off..off + 8].try_into().unwrap())
}

fn le_i32(buf: &[u8; SNAPSHOT_SIZE], off: usize) -> i32 {
    i32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn le_f32(buf: &[u8; SNAPSHOT_SIZE], off: usize) -> f32 {
    f32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn parse_snapshot(buf: &[u8; SNAPSHOT_SIZE], vehicle: usize) -> Option<TransmissionState> {
    if vehicle == 0 || le_usize(buf, TRANSMISSION_VEHICLE) != vehicle {
        return None;
    }
    let gear_count = le_i32(buf, TRANSMISSION_GEAR_COUNT);
    if !(2..=(MAX_GEARS as i32)).contains(&gear_count) {
        return None;
    }
    let forward_count = (gear_count - 1) as usize;
    let max_gear = gear_count - 1;
    let target_gear = le_i32(buf, TARGET_GEAR);
    let engaged_gear = le_i32(buf, ENGAGED_GEAR);
    let prev_gear = le_i32(buf, PREV_GEAR);
    if !(-1..=max_gear).contains(&target_gear)
        || !(-1..=max_gear).contains(&engaged_gear)
        || !(-1..=max_gear).contains(&prev_gear)
    {
        return None;
    }
    let driven_tire_radius = le_f32(buf, TRANSMISSION_TIRE_RADIUS);
    if !(driven_tire_radius.is_finite()
        && (0.0..=MAX_PLAUSIBLE_TIRE_RADIUS_M).contains(&driven_tire_radius))
    {
        return None;
    }
    // Index 0 is reverse (`Transmission::PrecomputeGears` sets `gears[0].isReverse = true`).
    if buf[TRANSMISSION_GEARS + GEAR_IS_REVERSE] != 1 {
        return None;
    }

    let mut min_speeds = [0.0; MAX_FORWARD_GEARS];
    let mut max_speeds = [0.0; MAX_FORWARD_GEARS];
    let mut min_rpms = [0.0; MAX_FORWARD_GEARS];
    let mut max_rpms = [0.0; MAX_FORWARD_GEARS];
    let mut torque_muls = [0.0; MAX_FORWARD_GEARS];

    for i in 0..forward_count {
        let entry = TRANSMISSION_GEARS + (i + 1) * GEAR_DATA_SIZE;
        if buf[entry + GEAR_IS_REVERSE] != 0 {
            return None;
        }
        let min_s = le_f32(buf, entry + GEAR_MIN_SPEED);
        let max_s = le_f32(buf, entry + GEAR_MAX_SPEED);
        let min_r = le_f32(buf, entry + GEAR_MIN_RPM);
        let max_r = le_f32(buf, entry + GEAR_MAX_RPM);
        let tq = le_f32(buf, entry + GEAR_TORQUE_MUL);
        if !(min_s.is_finite()
            && max_s.is_finite()
            && min_s >= 0.0
            && max_s >= min_s
            && max_s <= MAX_PLAUSIBLE_SPEED_MPS)
        {
            return None;
        }
        if !(min_r.is_finite()
            && max_r.is_finite()
            && min_r >= 0.0
            && max_r >= min_r
            && max_r <= MAX_PLAUSIBLE_RPM)
        {
            return None;
        }
        if !(tq.is_finite() && (0.0..=MAX_PLAUSIBLE_TORQUE_MUL).contains(&tq)) {
            return None;
        }
        min_speeds[i] = min_s;
        max_speeds[i] = max_s;
        min_rpms[i] = min_r;
        max_rpms[i] = max_r;
        torque_muls[i] = tq;
    }
    if max_speeds[0] <= 0.0 {
        return None;
    }

    Some(TransmissionState {
        forward_count,
        min_speeds,
        max_speeds,
        min_rpms,
        max_rpms,
        torque_muls,
        target_gear,
        engaged_gear,
        prev_gear,
        driven_tire_radius,
    })
}

/// Read and validate `[vehicle + TRANSMISSION]` in a single snapshot. Returns `None` when not
/// driving or when the pointer, back-pointer, gear table or gear indices don't match the
/// expected layout.
pub fn read_state(vehicle: usize) -> Option<TransmissionState> {
    if vehicle == 0 {
        return None;
    }
    let base = ptr_at(vehicle + TRANSMISSION)?;
    let mut buf = [0u8; SNAPSHOT_SIZE];
    if !read(base, &mut buf) {
        return None;
    }
    parse_snapshot(&buf, vehicle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put_usize(buf: &mut [u8; SNAPSHOT_SIZE], off: usize, v: usize) {
        buf[off..off + 8].copy_from_slice(&v.to_le_bytes());
    }

    fn put_i32(buf: &mut [u8; SNAPSHOT_SIZE], off: usize, v: i32) {
        buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn put_f32(buf: &mut [u8; SNAPSHOT_SIZE], off: usize, v: f32) {
        buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn valid_snapshot(vehicle: usize) -> [u8; SNAPSHOT_SIZE] {
        let mut buf = [0u8; SNAPSHOT_SIZE];
        put_usize(&mut buf, TRANSMISSION_VEHICLE, vehicle);
        // 1 reverse + 5 forward gears (gearCount = 6).
        put_i32(&mut buf, TRANSMISSION_GEAR_COUNT, 6);
        put_f32(&mut buf, TRANSMISSION_TIRE_RADIUS, 0.34);
        put_i32(&mut buf, TARGET_GEAR, 3);
        put_i32(&mut buf, ENGAGED_GEAR, 3);
        put_i32(&mut buf, PREV_GEAR, 2);
        // Reverse entry at index 0.
        buf[TRANSMISSION_GEARS + GEAR_IS_REVERSE] = 1;
        // 5 forward gears at indices 1..=5.
        let gears = [
            (0.0f32, 12.0f32, 800.0f32, 6500.0f32, 1.0f32),
            (8.0, 22.0, 2200.0, 6800.0, 0.85),
            (16.0, 34.0, 2800.0, 7000.0, 0.72),
            (26.0, 46.0, 3200.0, 7200.0, 0.62),
            (38.0, 60.0, 3600.0, 7500.0, 0.54),
        ];
        for (i, (min_s, max_s, min_r, max_r, tq)) in gears.into_iter().enumerate() {
            let entry = TRANSMISSION_GEARS + (i + 1) * GEAR_DATA_SIZE;
            put_f32(&mut buf, entry + GEAR_MIN_SPEED, min_s);
            put_f32(&mut buf, entry + GEAR_MAX_SPEED, max_s);
            put_f32(&mut buf, entry + GEAR_MIN_RPM, min_r);
            put_f32(&mut buf, entry + GEAR_MAX_RPM, max_r);
            put_f32(&mut buf, entry + GEAR_TORQUE_MUL, tq);
            buf[entry + GEAR_IS_REVERSE] = 0;
        }
        buf
    }

    #[test]
    fn parse_snapshot_reads_valid_table_and_gears() {
        let vehicle = 0x1234_5678_0000usize;
        let buf = valid_snapshot(vehicle);
        let state = parse_snapshot(&buf, vehicle).unwrap();
        assert_eq!(state.forward_count(), 5);
        let gears = state.gears();
        assert_eq!(gears.len(), 5);
        assert_eq!(
            gears[1],
            GearSpec {
                min_speed_m_s: 8.0,
                max_speed_m_s: 22.0,
                min_rpm: 2200.0,
                max_rpm: 6800.0,
                torque_multiplier: 0.85,
            }
        );
        assert_eq!(gears[4].max_speed_m_s, 60.0);
        assert_eq!(state.gear_max_rpm(0), None);
        assert_eq!(state.gear_max_rpm(1), Some(6500.0));
        assert_eq!(state.gear_max_rpm(5), Some(7500.0));
        assert_eq!(state.gear_max_rpm(6), None);
        assert_eq!(state.adopt_gear(), Some(3));
        assert_eq!(state.target_gear, 3);
        assert_eq!(state.engaged_gear, 3);
        assert_eq!(state.prev_gear, 2);
        assert_eq!(state.driven_tire_radius, 0.34);
    }

    #[test]
    fn live_gear_reports_target_mid_shift() {
        let vehicle = 0x1234_5678_0000usize;
        let mut buf = valid_snapshot(vehicle);
        put_i32(&mut buf, ENGAGED_GEAR, -1);
        put_i32(&mut buf, TARGET_GEAR, 3);
        assert_eq!(parse_snapshot(&buf, vehicle).unwrap().live_gear(), 3);

        put_i32(&mut buf, TARGET_GEAR, 0);
        assert_eq!(parse_snapshot(&buf, vehicle).unwrap().live_gear(), 0);

        put_i32(&mut buf, TARGET_GEAR, -1);
        assert_eq!(parse_snapshot(&buf, vehicle).unwrap().live_gear(), -1);

        put_i32(&mut buf, ENGAGED_GEAR, 2);
        put_i32(&mut buf, TARGET_GEAR, 3);
        assert_eq!(parse_snapshot(&buf, vehicle).unwrap().live_gear(), 2);
    }

    #[test]
    fn adopt_gear_falls_back_to_target_mid_shift() {
        let vehicle = 0x1234_5678_0000usize;
        let mut buf = valid_snapshot(vehicle);
        put_i32(&mut buf, ENGAGED_GEAR, -1);
        put_i32(&mut buf, TARGET_GEAR, 4);
        assert_eq!(parse_snapshot(&buf, vehicle).unwrap().adopt_gear(), Some(4));

        put_i32(&mut buf, TARGET_GEAR, 0);
        assert_eq!(parse_snapshot(&buf, vehicle).unwrap().adopt_gear(), None);
    }

    #[test]
    fn parse_snapshot_rejects_corrupt_or_mismatched_data() {
        let vehicle = 0x1234_5678_0000usize;
        // Back-pointer mismatch or null vehicle
        let buf = valid_snapshot(vehicle);
        assert!(parse_snapshot(&buf, 0).is_none());
        assert!(parse_snapshot(&buf, vehicle + 8).is_none());

        // Bad gear count (< 2 or > 8)
        for bad_count in [-1, 0, 1, 9, 100] {
            let mut b = valid_snapshot(vehicle);
            put_i32(&mut b, TRANSMISSION_GEAR_COUNT, bad_count);
            assert!(parse_snapshot(&b, vehicle).is_none());
        }

        // Gear index out of bounds
        let mut b = valid_snapshot(vehicle);
        put_i32(&mut b, ENGAGED_GEAR, 6);
        assert!(parse_snapshot(&b, vehicle).is_none());

        let mut b = valid_snapshot(vehicle);
        put_i32(&mut b, TARGET_GEAR, -2);
        assert!(parse_snapshot(&b, vehicle).is_none());

        // Missing reverse flag on entry 0, or reverse flag set on forward gear
        let mut b = valid_snapshot(vehicle);
        b[TRANSMISSION_GEARS + GEAR_IS_REVERSE] = 0;
        assert!(parse_snapshot(&b, vehicle).is_none());

        let mut b = valid_snapshot(vehicle);
        b[TRANSMISSION_GEARS + GEAR_DATA_SIZE + GEAR_IS_REVERSE] = 1;
        assert!(parse_snapshot(&b, vehicle).is_none());

        // Inverted speeds, NaN RPM, or all-zero 1st gear
        let mut b = valid_snapshot(vehicle);
        put_f32(
            &mut b,
            TRANSMISSION_GEARS + GEAR_DATA_SIZE + GEAR_MIN_SPEED,
            20.0,
        );
        assert!(parse_snapshot(&b, vehicle).is_none());

        let mut b = valid_snapshot(vehicle);
        put_f32(
            &mut b,
            TRANSMISSION_GEARS + 2 * GEAR_DATA_SIZE + GEAR_MAX_RPM,
            f32::NAN,
        );
        assert!(parse_snapshot(&b, vehicle).is_none());

        let mut b = valid_snapshot(vehicle);
        put_f32(
            &mut b,
            TRANSMISSION_GEARS + GEAR_DATA_SIZE + GEAR_MAX_SPEED,
            0.0,
        );
        assert!(parse_snapshot(&b, vehicle).is_none());
    }
}
