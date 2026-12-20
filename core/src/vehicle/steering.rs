use std::cmp::min;

struct SteeringParams {
    epsilon: f32,
    cabin_lock_deg: f32,
    cabin_linear_deg: f32,
    cabin_cubic_deg: f32,
    // cabin_half_lock_deg: linear_deg + cubic_deg = 162.5
}

impl SteeringParams {
    pub const DEFAULT: Self = Self {
        epsilon: 0.002,
        cabin_lock_deg: 325f32,
        cabin_linear_deg: 112.375,
        cabin_cubic_deg: 50.125,
    };
    pub const fn cabin_half_lock_deg(&self) -> f32 {
        self.cabin_linear_deg + self.cabin_cubic_deg
    }

    /// cabin_deg curve
    pub fn cabin_deg(&self, n: f32) -> f32 {
        self.cabin_linear_deg * n + self.cabin_cubic_deg * n * n * n // opt'd n^3
    }

    pub fn cabin_input_for_angle(&self, degrees: f32) -> f32 {
        if !degrees.is_finite() || degrees == 0f32 {
            0f32
        } else {
            let hl = SteeringParams::DEFAULT.cabin_half_lock_deg();
            let target = degrees.abs().min(hl);
            let mut n = target / hl;
            for _ in 0..4 {
                let err = self.cabin_deg(n) - target;
                let der = self.cabin_linear_deg + 3.0 * self.cabin_cubic_deg * n * n; // opt'd n^2
                n -= err / der;
            }
            n.clamp(0f32, 1f32).copysign(degrees)
        }
    }
}

impl Default for SteeringParams {
    fn default() -> Self {
        Self::DEFAULT
    }
}
