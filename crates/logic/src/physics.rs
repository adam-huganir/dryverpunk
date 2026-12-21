#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Vec3 { x, y, z }
    }

    pub fn dot(self, other: Vec3) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }
}

impl From<[f32; 3]> for Vec3 {
    fn from([x, y, z]: [f32; 3]) -> Self {
        Vec3 { x, y, z }
    }
}

impl From<Vec3> for [f32; 3] {
    fn from(v: Vec3) -> Self {
        [v.x, v.y, v.z]
    }
}

/// The car's unit axes in world space (z up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axes {
    pub right: Vec3,
    pub up: Vec3,
    pub forward: Vec3,
}

impl Axes {
    /// A world vector in the car's frame: x right, y up, z forward.
    pub fn to_local(&self, world: Vec3) -> Vec3 {
        Vec3::new(
            self.right.dot(world),
            self.up.dot(world),
            self.forward.dot(world),
        )
    }

    /// `[right, up, forward]`.
    pub fn rows(&self) -> [[f32; 3]; 3] {
        [self.right.into(), self.up.into(), self.forward.into()]
    }

    /// Axes of a car on flat ground facing `forward` (x, y).
    pub fn flat(forward: [f32; 2]) -> Self {
        let [x, y] = forward;
        Axes {
            right: Vec3::new(y, -x, 0.0),
            up: Vec3::new(0.0, 0.0, 1.0),
            forward: Vec3::new(x, y, 0.0),
        }
    }
}

impl Default for Axes {
    fn default() -> Self {
        Axes::flat([0.0, 1.0])
    }
}

/// The car's motion, from the game's vehicle API.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub forward_speed_m_s: f32,
    /// Right positive.
    pub right_speed_m_s: f32,
    /// Counter-clockwise from world +x.
    pub heading_rad: f32,
    /// Nose up positive.
    pub pitch_rad: f32,
    /// Right side down positive.
    pub roll_rad: f32,
    pub world_velocity_m_s: Vec3,
    /// Unit vector (x, y), world space.
    pub flat_forward: [f32; 2],
    pub axes: Axes,
    pub in_air: bool,
    /// The highest `IsSkidding` threshold exceeded, 0 if none.
    pub skid: f32,
    /// World space; non-zero only in a collision.
    pub collision_force: Vec3,
}
