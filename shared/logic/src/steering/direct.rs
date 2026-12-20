use super::{CENTER_EPSILON, CabinWheel};

/// Direct steering: the rim's position (±1 over half a rotation) to the game's steering input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DirectSteering {
    /// Rim position at full lock.
    pub range: f32,
    /// Response exponent, 1 linear.
    pub curve: f32,
    /// Turn the VR cabin wheel 1:1 with the rim instead of using `curve`.
    pub match_cabin: bool,
}

impl Default for DirectSteering {
    fn default() -> Self {
        DirectSteering {
            range: 1.0,
            curve: 1.0,
            match_cabin: false,
        }
    }
}

impl DirectSteering {
    pub fn steer_input(&self, rim: f32) -> f32 {
        let fraction = (rim / self.range).clamp(-1.0, 1.0);
        if self.match_cabin {
            CabinWheel::steer_input_for(fraction * CabinWheel::HALF_LOCK_DEG)
        } else {
            self.curved(fraction)
        }
    }

    /// The rim position that matches the front tires at `road_wheel_rad` (right positive).
    pub fn rim_for(&self, road_wheel_rad: f32, max_turn_deg: f32) -> f32 {
        let n = (road_wheel_rad.to_degrees() / max_turn_deg).clamp(-1.0, 1.0);
        let fraction = if self.match_cabin {
            CabinWheel::angle_deg(n) / CabinWheel::HALF_LOCK_DEG
        } else {
            n
        };
        fraction * self.range
    }

    /// Rescaled past the center band so the output starts at [`CENTER_EPSILON`] with no step.
    fn curved(&self, fraction: f32) -> f32 {
        let size = fraction.abs();
        if size <= CENTER_EPSILON {
            return 0.0;
        }
        let scaled = (size - CENTER_EPSILON) / (1.0 - CENTER_EPSILON);
        fraction.signum()
            * (CENTER_EPSILON + (1.0 - CENTER_EPSILON) * scaled.powf(1.0 / self.curve))
    }
}
