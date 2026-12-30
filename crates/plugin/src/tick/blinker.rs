//! Self-cancelling blinkers (docs/using/input-mappings.md#vehicle-binds): a left or right
//! blinker goes off once the wheel has turned its way past a set angle and come back toward
//! center, as a real car's does. The hazards never cancel.

/// The blinker the script reports flashing, and how far the wheel has turned its way.
#[derive(Debug, Default)]
pub struct BlinkerCancel {
    /// -1 left, 1 right, 0 none (or the hazards).
    side: i8,
    /// The furthest the wheel has turned the blinker's way since it came on, degrees at the rim.
    furthest: f32,
}

impl BlinkerCancel {
    /// The script's blinker now (`DryverpunkVehicleLights.blinker`: 0 none, 1 left, 2 right,
    /// 3 hazards).
    pub fn set(&mut self, blinker: i32) {
        let side = match blinker {
            1 => -1,
            2 => 1,
            _ => 0,
        };
        if side != self.side {
            self.side = side;
            self.furthest = f32::NEG_INFINITY;
        }
    }

    /// The wheel at `wheel_deg` (degrees at the rim, + right): whether to cancel the blinker,
    /// having turned at least `turn_deg` its way and come back within `center_deg` of center.
    pub fn update(&mut self, wheel_deg: f32, turn_deg: f32, center_deg: f32) -> bool {
        if self.side == 0 || !wheel_deg.is_finite() {
            return false;
        }
        let toward = wheel_deg * f32::from(self.side);
        self.furthest = self.furthest.max(toward);
        if self.furthest >= turn_deg && toward <= center_deg {
            self.side = 0;
            return true;
        }
        false
    }

    /// The blinker the script reported in a vehicle action's result (`blinker 2`), if any.
    pub fn reported(done: &str) -> Option<i32> {
        done.strip_prefix("blinker ")?.trim().parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(b: &mut BlinkerCancel, angles: &[f32]) -> bool {
        angles.iter().any(|&a| b.update(a, 90.0, 20.0))
    }

    #[test]
    fn a_turn_and_back_cancels() {
        let mut b = BlinkerCancel::default();
        b.set(1);
        // Left is negative: past 90° left, then back near center.
        assert!(!run(&mut b, &[0.0, -40.0, -120.0, -60.0]));
        assert!(run(&mut b, &[-15.0]));
        // Cancelled once: nothing more until the blinker comes on again.
        assert!(!run(&mut b, &[-120.0, 0.0]));
    }

    #[test]
    fn small_moves_and_the_other_way_dont_cancel() {
        let mut b = BlinkerCancel::default();
        b.set(2);
        assert!(!run(&mut b, &[10.0, 60.0, 0.0, -150.0, 0.0]));
        // Hazards never cancel.
        b.set(3);
        assert!(!run(&mut b, &[-150.0, 0.0, 150.0, 0.0]));
    }

    #[test]
    fn the_script_reports_the_blinker() {
        assert_eq!(BlinkerCancel::reported("blinker 2"), Some(2));
        assert_eq!(BlinkerCancel::reported("blinker 0"), Some(0));
        assert_eq!(BlinkerCancel::reported("headlights on"), None);
    }
}
