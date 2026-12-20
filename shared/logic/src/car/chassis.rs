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
    pub suspension_travel_m: f32,
    pub tire_radius_m: f32,
    pub angular_velocity_rad_s: f32,
    pub driven: bool,
}

impl WheelState {
    /// Tread speed, if the radius and angular velocity are known.
    pub fn linear_speed_m_s(&self) -> Option<f32> {
        let omega = self.angular_velocity_rad_s;
        (self.tire_radius_m > 0.0 && omega.is_finite()).then_some(omega * self.tire_radius_m)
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
    pub mass_kg: f32,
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

    /// Mean tread speed of the driven wheels that have one.
    pub fn driven_wheel_speed_m_s(&self) -> Option<f32> {
        let speeds = self
            .each()
            .filter(|(_, w)| w.driven)
            .filter_map(|(_, w)| w.linear_speed_m_s());
        let (sum, count) = speeds.fold((0.0, 0usize), |(s, c), v| (s + v, c + 1));
        (count > 0).then(|| sum / count as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn driven_wheel_speed_uses_driven_wheels_with_a_radius() {
        let mut car = Chassis::default();
        for (wheel, (radius, omega, driven)) in Wheel::ALL.into_iter().zip([
            (0.35, 20.0, false),
            (0.35, 20.0, false),
            (0.40, 50.0, true),
            (0.40, 60.0, true),
        ]) {
            car.wheels[wheel] = WheelState {
                tire_radius_m: radius,
                angular_velocity_rad_s: omega,
                driven,
                ..WheelState::default()
            };
        }
        assert_eq!(car.wheels[Wheel::FrontLeft].linear_speed_m_s(), Some(7.0));
        assert_eq!(car.driven_wheel_speed_m_s(), Some(22.0));

        car.wheels = car.wheels.map(|w| WheelState {
            tire_radius_m: 0.0,
            ..w
        });
        assert_eq!(car.driven_wheel_speed_m_s(), None);
    }
}
