//! The player car's state as the plugin reads it from the game each tick: what the force
//! feedback and the manual gearbox work from.

/// The player car's motion in its own frame, from the game's vehicle API.
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    /// Forward speed, m/s.
    pub v_x: f32,
    /// Lateral speed, m/s, right positive.
    pub v_y: f32,
    /// Heading, radians, counter-clockwise from world +x (a right turn lowers it).
    pub heading: f32,
    /// Vehicle pitch, radians (nose up positive), from `GetWorldForward().z`.
    pub pitch: f32,
    /// Vehicle roll, radians (right-side down positive), from `GetWorldRight()`/`GetWorldUp()`.
    pub roll: f32,
    /// World-space velocity, m/s (z up), for impacts: its change between ticks doesn't
    /// include the frame rotating with the car, unlike v_x/v_y.
    pub world_velocity: [f32; 3],
    /// Flat forward unit vector (x, y), world space.
    pub forward: [f32; 2],
    /// The car's own unit axes `[right, up, forward]` in world space (z up), from
    /// `GetWorldRight`/`GetWorldUp`/`GetWorldForward`: they tilt with pitch and roll.
    pub axes: [[f32; 3]; 3],
    /// `IsInAir()`.
    pub in_air: bool,
    /// The highest `IsSkidding(threshold)` threshold the car exceeds (0 if none): the game's
    /// own wheel slip, mostly driven-wheel spin.
    pub wheel_slip: f32,
    /// `GetCollisionForce()`, world space: non-zero only in collisions, about the velocity
    /// change (m/s) the hit causes, pushing the car.
    pub collision_force: [f32; 3],
}

impl Motion {
    /// A world-space vector in the car's frame, `[right, up, forward]`.
    pub fn to_local(&self, v: [f32; 3]) -> [f32; 3] {
        self.axes
            .map(|axis| axis[0] * v[0] + axis[1] * v[1] + axis[2] * v[2])
    }

    /// Unit axes for a car on flat ground facing the flat `forward` (x, y).
    pub fn flat_axes(forward: [f32; 2]) -> [[f32; 3]; 3] {
        let [fx, fy] = forward;
        [[fy, -fx, 0.0], [0.0, 0.0, 1.0], [fx, fy, 0.0]]
    }
}

/// The car state read straight from the engine's physics. Wheels: 0 front left, 1 front
/// right, 2 rear right, 3 rear left; on a motorcycle 0 front and 1 rear, with 2 and 3 all
/// zeros (docs/internals/memory-layout.md#motorcycles).
#[derive(Clone, Copy, Debug)]
pub struct Chassis {
    /// Yaw rate, rad/s, counter-clockwise from above (left turn positive).
    pub yaw_rate: f32,
    /// Front wheels' steering angles, degrees, left positive.
    pub steer_deg: [f32; 2],
    /// Each wheel touching the ground (contact above 0; the engine's value is a fraction, 0..1,
    /// below 1 on rough ground).
    pub contact: [bool; 4],
    /// Each wheel's damped spring force, N (`dampedSpringForce`): its fast part is the road's
    /// bumps and texture (docs/tasks/08-ffb/08.5-road-suspension.md).
    pub damper_force: [f32; 4],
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
    /// Each wheel's total vertical suspension travel, m (wheel setup `+0x64`, or `0` if
    /// unreadable).
    pub suspension_travel: [f32; 4],
    /// Each wheel's tire radius, m (wheel setup `+0x6C`, or `0` if unreadable).
    pub tire_radius: [f32; 4],
    /// Each wheel's angular velocity, rad/s (wheel runtime `+0xE4`; NaN if unreadable, since 0
    /// would read as a locked wheel).
    pub angular_vel: [f32; 4],
    /// Whether each wheel is driven (wheel setup `+0xE0 != 0`).
    pub driven: [bool; 4],
    /// Rigid body center-of-mass world position `[x, y, z]` (m, z up; `PhysicsData + 0x170`).
    pub position: [f32; 3],
    /// Center of mass to the front and rear axle, m (`None` until the wheel positions have
    /// been readable).
    pub axles: Option<(f32, f32)>,
    /// Two wheels (a motorcycle): wheels 2 and 3 sit at exactly (0, 0, 0).
    pub two_wheels: bool,
    /// The rigid body's total mass, kg (docs/internals/memory-layout.md#rigid-body).
    pub mass: f32,
}

impl Chassis {
    /// No wheel on the ground.
    pub fn airborne(&self) -> bool {
        self.contact.iter().all(|c| !c)
    }

    /// No wheel carries any load (N), whatever the contact flags say; false if a load can't
    /// be read.
    pub fn unloaded(&self) -> bool {
        self.wheels()
            .iter()
            .all(|&w| self.load[w].is_finite() && self.load[w] < 1.0)
    }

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

    /// No front wheel on the ground.
    pub fn front_off(&self) -> bool {
        self.front_wheels().iter().all(|&w| !self.contact[w])
    }

    /// Mean front road-wheel angle, rad, right positive (the FFB's convention).
    pub fn road_wheel(&self) -> f32 {
        let front = self.front_wheels();
        -front
            .iter()
            .map(|&w| self.steer_deg[w])
            .sum::<f32>()
            .to_radians()
            / front.len() as f32
    }

    /// Wheel `w`'s tread linear speed (`angular_vel * tire_radius`, m/s), if its tire radius
    /// and angular velocity are known.
    pub fn wheel_linear_speed(&self, w: usize) -> Option<f32> {
        let radius = *self.tire_radius.get(w)?;
        let omega = *self.angular_vel.get(w)?;
        (radius > 0.0 && omega.is_finite()).then_some(omega * radius)
    }

    /// Mean linear tread speed (m/s) across driven wheels whose radius and angular velocity are
    /// known (`None` if no driven wheel has both).
    pub fn driven_wheel_speed(&self) -> Option<f32> {
        let mut sum = 0.0;
        let mut count = 0usize;
        for &w in self.wheels() {
            if self.driven[w]
                && let Some(v) = self.wheel_linear_speed(w)
            {
                sum += v;
                count += 1;
            }
        }
        (count > 0).then(|| sum / count as f32)
    }
}

#[cfg(test)]
pub(crate) fn test_chassis(front_damper: [f32; 2], contact: bool) -> Chassis {
    Chassis {
        yaw_rate: 0.0,
        steer_deg: [0.0; 2],
        contact: [contact; 4],
        damper_force: [front_damper[0], front_damper[1], 0.0, 0.0],
        ground_speed: [[0.0; 2]; 4],
        load: [3700.0; 4],
        velocity: [0.0; 3],
        spring_compression: [0.0; 4],
        suspension_travel: [0.0; 4],
        tire_radius: [0.0; 4],
        angular_vel: [0.0; 4],
        driven: [false; 4],
        position: [0.0; 3],
        axles: None,
        two_wheels: false,
        mass: 1500.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_linear_and_driven_speeds_use_driven_wheels_with_radius() {
        let mut car = test_chassis([0.0; 2], true);
        car.tire_radius = [0.35, 0.35, 0.40, 0.40];
        car.angular_vel = [20.0, 20.0, 50.0, 60.0];
        car.driven = [false, false, true, true];
        assert_eq!(car.wheel_linear_speed(0), Some(7.0));
        assert_eq!(car.wheel_linear_speed(2), Some(20.0));
        assert_eq!(car.wheel_linear_speed(3), Some(24.0));
        assert_eq!(car.driven_wheel_speed(), Some(22.0));

        // Zero radius or no driven wheels returns None.
        car.tire_radius = [0.0; 4];
        assert_eq!(car.wheel_linear_speed(2), None);
        assert_eq!(car.driven_wheel_speed(), None);
    }
}
