/// CyberpunkVR Port's cabin steering wheel: its angle is a cubic of the steering input.
pub struct CabinWheel;

impl CabinWheel {
    pub const LOCK_DEG: f32 = 325.0;
    pub const LINEAR_DEG: f32 = 112.375;
    pub const CUBIC_DEG: f32 = 50.125;
    pub const HALF_LOCK_DEG: f32 = Self::LINEAR_DEG + Self::CUBIC_DEG;

    pub fn angle_deg(steer_input: f32) -> f32 {
        let n = steer_input;
        Self::LINEAR_DEG * n + Self::CUBIC_DEG * n * n * n // opt'd n^3
    }

    /// The steering input that turns the cabin wheel to `angle_deg`, clamped to full lock.
    pub fn steer_input_for(angle_deg: f32) -> f32 {
        if !angle_deg.is_finite() || angle_deg == 0.0 {
            return 0.0;
        }
        let target = angle_deg.abs().min(Self::HALF_LOCK_DEG);
        let mut n = target / Self::HALF_LOCK_DEG;
        for _ in 0..4 {
            let err = Self::angle_deg(n) - target;
            let slope = Self::LINEAR_DEG + 3.0 * Self::CUBIC_DEG * n * n; // opt'd n^2
            n -= err / slope;
        }
        n.clamp(0.0, 1.0).copysign(angle_deg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steer_input_inverts_the_angle() {
        assert_eq!(CabinWheel::steer_input_for(f32::NAN), 0.0);
        for deg in [-162.5_f32, -45.0, -0.5, 0.5, 15.0, 90.0, 162.5] {
            let n = CabinWheel::steer_input_for(deg);
            assert!(
                (CabinWheel::angle_deg(n) - deg).abs() < 1e-3,
                "{deg} -> {n}"
            );
        }
        assert_eq!(CabinWheel::steer_input_for(220.0), 1.0);
        assert_eq!(CabinWheel::steer_input_for(-220.0), -1.0);
    }
}
