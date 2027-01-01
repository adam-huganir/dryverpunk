//! Slip, engine and drivetrain vibrations: how strong each is, as a share of its track's volume
//! (`sounds.rs`).

/// Grip in use where the front buzz starts, full at 1.0.
pub(super) const FRONT_VIB_START: f32 = 0.85;
/// RPM fraction where the limiter's shudder starts, just below where cars sit at the limiter.
const LIMITER_START: f32 = 0.93;
/// Engine buzz at idle and at max RPM, linear in between.
const ENGINE_STRENGTH: (f32, f32) = (0.4, 1.0);
const ENGINE_HZ: (f32, f32) = (25.0, 60.0);
/// Selecting a gear slower than this (m/s) gives no kick.
const SHIFT_MIN_SPEED: f32 = 1.0;

pub(super) fn front_buzz(grip_use: f32) -> f32 {
    ((grip_use - FRONT_VIB_START) / (1.0 - FRONT_VIB_START)).clamp(0.0, 1.0)
}

pub(super) fn at_limiter(stalled: bool, rpm_fraction: Option<f32>) -> bool {
    !stalled && rpm_fraction.is_some_and(|rpm| rpm >= LIMITER_START)
}

/// `rpm_fraction` is 0 at idle, 1 at max RPM.
pub(super) fn engine_strength(rpm_fraction: f32) -> f32 {
    between(ENGINE_STRENGTH, rpm_fraction)
}

pub(super) fn engine_hz(rpm_fraction: f32) -> f32 {
    between(ENGINE_HZ, rpm_fraction)
}

fn between((idle, max): (f32, f32), rpm_fraction: f32) -> f32 {
    idle + (max - idle) * rpm_fraction.clamp(0.0, 1.0)
}

#[derive(Default)]
pub(super) struct ShiftKick {
    last_gear: Option<i32>,
}

impl ShiftKick {
    /// Whether the engaged gear changed while moving. Neutral (-1) is skipped, so 2-N-3 is one
    /// shift and 1-N-1 none; an unknown gear forgets the last one.
    pub(super) fn update(&mut self, gear: Option<i32>, speed: f32) -> bool {
        if gear == Some(-1) {
            return false;
        }
        let last_gear = std::mem::replace(&mut self.last_gear, gear);
        let shifted = last_gear.is_some() && gear.is_some() && last_gear != gear;
        shifted && speed.abs() > SHIFT_MIN_SPEED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_buzz_rises_with_rpm() {
        let at = |rpm| (engine_strength(rpm), engine_hz(rpm));
        assert_eq!(at(0.0), (ENGINE_STRENGTH.0, ENGINE_HZ.0));
        assert_eq!(at(1.0), (ENGINE_STRENGTH.1, ENGINE_HZ.1));
        let (middle, middle_hz) = at(0.5);
        assert!(ENGINE_STRENGTH.0 < middle && middle < ENGINE_STRENGTH.1);
        assert!(ENGINE_HZ.0 < middle_hz && middle_hz < ENGINE_HZ.1);
    }

    #[test]
    fn kicks_once_per_engaged_gear_while_moving() {
        let kicks = |gears: &[Option<i32>], speed| {
            let mut kick = ShiftKick::default();
            let kicks = gears.iter().filter(|gear| kick.update(**gear, speed));
            kicks.count()
        };
        assert_eq!(kicks(&[Some(1), Some(2), Some(2)], 10.0), 1);
        assert_eq!(kicks(&[Some(2), Some(-1), Some(3)], 10.0), 1);
        assert_eq!(kicks(&[Some(3), Some(-1), Some(3)], 10.0), 0);
        assert_eq!(kicks(&[Some(0), Some(1)], 0.0), 0);
        assert_eq!(kicks(&[Some(1), None, Some(2)], 10.0), 0);
    }
}
