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
    /// From the wheel's preset; 0 if unreadable.
    pub tire_radius_m: f32,
    pub suspension_travel_m: f32,
    pub driven: bool,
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
    /// The rigid body's velocity, world space (z up).
    pub velocity_m_s: Vec3,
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

    /// No wheel carries any load, whatever the contact flags say; false if a load can't be
    /// read.
    pub fn unloaded(&self) -> bool {
        self.each()
            .all(|(_, w)| w.load_n.is_finite() && w.load_n < 1.0)
    }

    /// The front axle's share of the car's weight standing still, N.
    pub fn static_front_load(&self) -> Option<f32> {
        let (front, rear) = self.axles_m?;
        let ok = self.mass_kg.is_finite() && self.mass_kg > 0.0 && front > 0.0 && rear > 0.0;
        ok.then(|| self.mass_kg * 9.81 * rear / (front + rear))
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
