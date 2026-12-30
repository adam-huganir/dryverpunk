//! The part of the chassis the wheel effects (`tires.rs`) read, as flat per-wheel arrays:
//! converted once a frame from [`dryverpunk_logic::car::Chassis`].

use dryverpunk_logic::car::{Chassis as Live, Layout};

/// The car state read straight from the engine's physics. Wheels: 0 front left, 1 front
/// right, 2 rear right, 3 rear left; on a motorcycle 0 front and 1 rear, with 2 and 3 all
/// zeros (docs/internals/memory-layout.md#motorcycles).
#[derive(Clone, Copy, Debug)]
pub struct Chassis {
    /// Each wheel touching the ground (contact above 0; the engine's value is a fraction, 0..1,
    /// below 1 on rough ground).
    pub contact: [bool; 4],
    /// Each wheel's ground speed at its contact patch, m/s: `[along, across]` the wheel
    /// (`+0xF4`, `+0xF8`). Across has no established sign, so only its size is used. A wheel
    /// off the ground holds stale values.
    pub ground_speed: [[f32; 2]; 4],
    /// Each wheel's vertical load, N (`+0xFC`).
    pub load: [f32; 4],
    /// The rigid body's world velocity, m/s (z up; `PhysicsData + 0x18`).
    pub velocity: [f32; 3],
    /// Each wheel's logical spring compression, m (`springCompression`, `+0x120`).
    pub spring_compression: [f32; 4],
    /// Each wheel's tire radius, m (wheel setup `+0x6C`, or `0` if unreadable).
    pub tire_radius: [f32; 4],
    /// Each wheel's angular velocity, rad/s (wheel runtime `+0xE4`; NaN if unreadable, since 0
    /// would read as a locked wheel).
    pub angular_vel: [f32; 4],
    /// Center of mass to the front and rear axle, m (`None` until the wheel positions have
    /// been readable).
    pub axles: Option<(f32, f32)>,
    /// Two wheels (a motorcycle): wheels 2 and 3 sit at exactly (0, 0, 0).
    pub two_wheels: bool,
    /// The rigid body's total mass, kg (docs/internals/memory-layout.md#rigid-body).
    pub mass: f32,
}

impl Chassis {
    /// The front axle's share of the car's weight standing still, N, from the mass and the
    /// axles' distances from the center of mass.
    pub fn static_front_load(&self) -> Option<f32> {
        let (front, rear) = self.axles?;
        let ok = self.mass.is_finite() && self.mass > 0.0 && front > 0.0 && rear > 0.0;
        ok.then(|| self.mass * 9.81 * rear / (front + rear))
    }

    /// The front wheels: 0 and 1 on a car, 0 on a motorcycle.
    pub fn front_wheels(&self) -> &'static [usize] {
        if self.two_wheels { &[0] } else { &[0, 1] }
    }

    /// Every wheel: 0..4 on a car, 0 (front) and 1 (rear) on a motorcycle.
    pub fn wheels(&self) -> &'static [usize] {
        if self.two_wheels {
            &[0, 1]
        } else {
            &[0, 1, 2, 3]
        }
    }
}

impl From<&Live> for Chassis {
    fn from(live: &Live) -> Self {
        let each = |f: fn(&dryverpunk_logic::car::WheelState) -> f32| live.wheels.map(|w| f(&w)).0;
        Chassis {
            contact: live.wheels.map(|w| w.contact).0,
            ground_speed: live.wheels.map(|w| w.ground_speed_m_s).0,
            load: each(|w| w.load_n),
            velocity: live.velocity_m_s.into(),
            spring_compression: each(|w| w.spring_compression_m),
            tire_radius: each(|w| w.tire_radius_m),
            angular_vel: each(|w| w.angular_velocity_rad_s),
            axles: live.axles_m,
            two_wheels: live.layout == Layout::Motorcycle,
            mass: live.mass_kg,
        }
    }
}

#[cfg(test)]
pub(crate) fn test_chassis(contact: bool) -> Chassis {
    Chassis {
        contact: [contact; 4],
        ground_speed: [[0.0; 2]; 4],
        load: [3700.0; 4],
        velocity: [0.0; 3],
        spring_compression: [0.0; 4],
        tire_radius: [0.0; 4],
        angular_vel: [0.0; 4],
        axles: None,
        two_wheels: false,
        mass: 1500.0,
    }
}
