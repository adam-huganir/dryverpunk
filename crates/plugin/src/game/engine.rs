//! Live engine RPM and RPM range read directly from the player vehicle's `Engine` struct
//! (`[vehicle + ENGINE]`, docs/internals/memory-layout.md#engine).
//!
//! Replaces the CET TweakDB `Dryverpunk_SetRpmRange` push and the vehicle blackboard `RPMValue`
//! read with unsmoothed physics-tick engine state. Every read checks the struct's back-pointer
//! to `vehicle` and value ranges before trusting the fields.

use super::mem::{f32_at, ptr_at, u8_at};
use super::offsets::{
    ENGINE, ENGINE_DISPLAY_RPM, ENGINE_MAX_RPM, ENGINE_MIN_RPM, ENGINE_ON, ENGINE_RPM,
    ENGINE_VEHICLE,
};

/// Fallback idle and max RPM when the engine struct cannot be read.
pub const RPM_IDLE_DEFAULT: f32 = 800.0;
pub const RPM_MAX_DEFAULT: f32 = 9000.0;

const MAX_PLAUSIBLE_RPM: f32 = 30_000.0;

/// Snapshot of the player vehicle's native `Engine` state for one tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineState {
    pub engine_on: bool,
    /// Live physics-tick simulated RPM (`+0x14`).
    pub rpm: f32,
    /// Smoothed/jittered display RPM (`+0x18`).
    pub display_rpm: f32,
    /// TweakDB `minRPM` (`+0x68`).
    pub min_rpm: f32,
    /// TweakDB `maxRPM` (`+0x6C`).
    pub max_rpm: f32,
}

impl EngineState {
    /// Live RPM (`0.0` when the engine is off).
    pub fn live_rpm(self) -> f32 {
        if self.engine_on { self.rpm } else { 0.0 }
    }

    /// Validated `(idle, max)` RPM range.
    pub fn range(self) -> (f32, f32) {
        (self.min_rpm, self.max_rpm)
    }
}

fn plausible(
    on_byte: u8,
    rpm: f32,
    display_rpm: f32,
    min_rpm: f32,
    max_rpm: f32,
) -> Option<EngineState> {
    if on_byte > 1 {
        return None;
    }
    if !(min_rpm.is_finite()
        && max_rpm.is_finite()
        && min_rpm >= 0.0
        && max_rpm > min_rpm
        && max_rpm <= MAX_PLAUSIBLE_RPM)
    {
        return None;
    }
    if !(rpm.is_finite()
        && (0.0..=MAX_PLAUSIBLE_RPM).contains(&rpm)
        && display_rpm.is_finite()
        && (0.0..=MAX_PLAUSIBLE_RPM).contains(&display_rpm))
    {
        return None;
    }
    Some(EngineState {
        engine_on: on_byte != 0,
        rpm,
        display_rpm,
        min_rpm,
        max_rpm,
    })
}

/// Read and validate `[vehicle + ENGINE]`. Returns `None` when not driving or when the pointer,
/// back-pointer or values don't match the expected layout.
pub fn read(vehicle: usize) -> Option<EngineState> {
    if vehicle == 0 {
        return None;
    }
    let base = ptr_at(vehicle + ENGINE)?;
    if ptr_at(base + ENGINE_VEHICLE) != Some(vehicle) {
        return None;
    }
    let on_byte = u8_at(base + ENGINE_ON)?;
    let rpm = f32_at(base + ENGINE_RPM);
    let display_rpm = f32_at(base + ENGINE_DISPLAY_RPM);
    let min_rpm = f32_at(base + ENGINE_MIN_RPM);
    let max_rpm = f32_at(base + ENGINE_MAX_RPM);
    plausible(on_byte, rpm, display_rpm, min_rpm, max_rpm)
}

/// `rpm` as a fraction of `idle..max`, 0..1 (engine buzz); `None` when unknown or 0 (engine
/// off). A missing or inverted range uses [`RPM_IDLE_DEFAULT`] and [`RPM_MAX_DEFAULT`].
pub fn rpm_fraction(rpm: f32, idle: f32, max: f32) -> Option<f32> {
    if !rpm.is_finite() || rpm <= 0.0 {
        return None;
    }
    let (idle, max) = if idle.is_finite() && max.is_finite() && idle >= 0.0 && max > idle {
        (idle, max)
    } else {
        (RPM_IDLE_DEFAULT, RPM_MAX_DEFAULT)
    };
    Some(((rpm - idle) / (max - idle)).clamp(0.0, 1.0))
}

/// `rpm` as a fraction of `idle..shift_point`, 0..1 (rev lights): the shift point is the gear's
/// `maxEngineRPM` (`gear_max`) when the engine range is known and `gear_max` lies above idle,
/// capped at the engine's max; otherwise the engine's max.
pub fn shift_fraction(rpm: f32, idle: f32, max: f32, gear_max: Option<f32>) -> Option<f32> {
    let range_known = idle.is_finite() && max.is_finite() && idle >= 0.0 && max > idle;
    let shift = gear_max
        .filter(|g| range_known && g.is_finite() && *g > idle)
        .map_or(max, |g| g.min(max));
    rpm_fraction(rpm, idle, shift)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plausible_accepts_valid_engine_and_rejects_garbage() {
        let on = plausible(1, 3200.0, 3180.0, 800.0, 7500.0).unwrap();
        assert_eq!(on.live_rpm(), 3200.0);
        assert_eq!(on.range(), (800.0, 7500.0));

        let off = plausible(0, 800.0, 0.0, 800.0, 7500.0).unwrap();
        assert_eq!(off.live_rpm(), 0.0);

        // Non-bool engineOn byte
        assert!(plausible(2, 3200.0, 3180.0, 800.0, 7500.0).is_none());
        // Inverted or out-of-range limits
        assert!(plausible(1, 3200.0, 3180.0, 7500.0, 7500.0).is_none());
        assert!(plausible(1, 3200.0, 3180.0, -10.0, 7500.0).is_none());
        assert!(plausible(1, 3200.0, 3180.0, 800.0, 50_000.0).is_none());
        // NaN or negative RPM
        assert!(plausible(1, f32::NAN, 3180.0, 800.0, 7500.0).is_none());
        assert!(plausible(1, -5.0, 0.0, 800.0, 7500.0).is_none());
    }

    #[test]
    fn shift_fraction_uses_the_gear_shift_point() {
        assert_eq!(
            shift_fraction(5500.0, 1000.0, 7000.0, Some(5500.0)),
            Some(1.0)
        );
        assert_eq!(
            shift_fraction(3250.0, 1000.0, 7000.0, Some(5500.0)),
            Some(0.5)
        );
        assert_eq!(
            shift_fraction(4000.0, 1000.0, 7000.0, Some(9000.0)),
            Some(0.5)
        );
        assert_eq!(
            shift_fraction(4000.0, 1000.0, 7000.0, Some(f32::NAN)),
            Some(0.5)
        );
        assert_eq!(
            shift_fraction(4000.0, 1000.0, 7000.0, Some(500.0)),
            Some(0.5)
        );
        assert_eq!(shift_fraction(4000.0, 1000.0, 7000.0, None), Some(0.5));
        assert_eq!(
            shift_fraction(4000.0, f32::NAN, f32::NAN, Some(5000.0)),
            rpm_fraction(4000.0, f32::NAN, f32::NAN)
        );
    }

    #[test]
    fn rpm_fraction_falls_back_to_defaults() {
        assert_eq!(rpm_fraction(4000.0, 1000.0, 7000.0), Some(0.5));
        assert_eq!(rpm_fraction(9999.0, 1000.0, 7000.0), Some(1.0));
        assert_eq!(rpm_fraction(f32::NAN, 1000.0, 7000.0), None);
        assert_eq!(rpm_fraction(0.0, 1000.0, 7000.0), None);
        let fallback = rpm_fraction(4900.0, RPM_IDLE_DEFAULT, RPM_MAX_DEFAULT);
        assert_eq!(rpm_fraction(4900.0, f32::NAN, 7000.0), fallback);
        assert_eq!(rpm_fraction(4900.0, 7000.0, 7000.0), fallback);
        assert_eq!(rpm_fraction(4900.0, 0.0, 0.0), fallback);
    }
}
