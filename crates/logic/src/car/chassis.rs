use super::{Layout, PerWheel, Vec3, Wheel};

/// One wheel, from the engine's physics. Values the game doesn't have read 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelState {
    pub contact: bool,
    /// Left positive; 0 on rear wheels.
    pub steer_deg: f32,
    pub load_n: f32,
    pub damper_force_n: f32,
    /// `[along, across]` the wheel at the contact patch; stale while off the ground.
    pub ground_speed_m_s: [f32; 2],
    pub spring_compression_m: f32,
    /// NaN if unreadable: 0 would read as a locked wheel.
    pub angular_velocity_rad_s: f32,
    pub tire_radius_m: f32,
}

/// The least ground speed a slip ratio is taken against: near a stop the ratio means little.
const SLIP_RATIO_MIN_SPEED_M_S: f32 = 2.0;

impl WheelState {
    /// How much faster than the road the wheel turns, as a share of the road's speed: -1
    /// locked, 0 rolling, above 0 spinning. Which way each goes doesn't matter: a car rolling
    /// back with its wheels spinning forward spins them too. `None` off the ground or unreadable.
    pub fn slip_ratio(&self) -> Option<f32> {
        let [along_m_s, _] = self.ground_speed_m_s;
        if !self.contact || self.tire_radius_m <= 0.0 {
            return None;
        }
        let tread_m_s = self.angular_velocity_rad_s.abs() * self.tire_radius_m;
        let ground_m_s = along_m_s.abs();
        let ratio = (tread_m_s - ground_m_s) / ground_m_s.max(SLIP_RATIO_MIN_SPEED_M_S);
        ratio.is_finite().then_some(ratio)
    }
}

/// The car's state, from the engine's physics.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Chassis {
    pub layout: Layout,
    pub wheels: PerWheel<WheelState>,
    /// Left turn positive.
    pub yaw_rate_rad_s: f32,
    /// Center of mass, world space.
    pub position: Vec3,
    /// Center of mass to the front and rear axle.
    pub axles_m: Option<(f32, f32)>,
}

impl Chassis {
    /// The layout's wheels with their state.
    pub fn each(&self) -> impl Iterator<Item = (Wheel, &WheelState)> {
        self.layout.wheels().iter().map(|&w| (w, &self.wheels[w]))
    }

    pub fn front(&self) -> impl Iterator<Item = &WheelState> {
        self.layout.front().iter().map(|&w| &self.wheels[w])
    }

    /// No wheel on the ground.
    pub fn airborne(&self) -> bool {
        self.wheels.iter().all(|w| !w.contact)
    }

    /// No front wheel on the ground.
    pub fn front_off(&self) -> bool {
        self.front().all(|w| !w.contact)
    }

    /// Mean front road-wheel angle, right positive.
    pub fn road_wheel_rad(&self) -> f32 {
        let front = self.layout.front();
        -self.front().map(|w| w.steer_deg).sum::<f32>().to_radians() / front.len() as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slip_ratio_from_locked_to_spinning() {
        let wheel = |angular_velocity_rad_s, along_m_s| WheelState {
            contact: true,
            ground_speed_m_s: [along_m_s, 0.0],
            tire_radius_m: 0.5,
            angular_velocity_rad_s,
            ..WheelState::default()
        };
        assert_eq!(wheel(0.0, 10.0).slip_ratio(), Some(-1.0));
        assert_eq!(wheel(20.0, 10.0).slip_ratio(), Some(0.0));
        assert_eq!(wheel(40.0, 10.0).slip_ratio(), Some(1.0));
        // The same backwards.
        assert_eq!(wheel(-20.0, -10.0).slip_ratio(), Some(0.0));
        assert_eq!(wheel(0.0, -10.0).slip_ratio(), Some(-1.0));
        // Spinning forward while rolling back, and from a stop either way.
        assert_eq!(wheel(40.0, -10.0).slip_ratio(), Some(1.0));
        assert_eq!(wheel(20.0, -0.0).slip_ratio(), Some(5.0));
        assert_eq!(wheel(-20.0, 0.0).slip_ratio(), Some(5.0));
        // A locked wheel that trembles is still locked.
        assert!(wheel(-0.1, 10.0).slip_ratio().unwrap() < -0.9);
        // Nearly stopped it stays small.
        assert_eq!(wheel(0.0, 0.2).slip_ratio(), Some(-0.1));

        assert_eq!(wheel(f32::NAN, 10.0).slip_ratio(), None);
        assert_eq!(wheel(20.0, f32::NAN).slip_ratio(), None);
        let off_the_ground = WheelState {
            contact: false,
            ..wheel(0.0, 10.0)
        };
        assert_eq!(off_the_ground.slip_ratio(), None);
        let unknown_radius = WheelState {
            tire_radius_m: 0.0,
            ..wheel(0.0, 10.0)
        };
        assert_eq!(unknown_radius.slip_ratio(), None);
    }
}
