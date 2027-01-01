use std::iter::Sum;
use std::ops::{Add, AddAssign, Mul, Neg, Sub};

/// A push on the rim, right positive. 1.0 is all the motor has; a sum can go past it.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Force(pub f32);

impl Force {
    pub const ZERO: Self = Self(0.0);

    /// Without its direction.
    pub fn strength(self) -> f32 {
        self.0.abs()
    }
}

impl Add for Force {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
}

impl Sub for Force {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }
}

impl AddAssign for Force {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl Mul<f32> for Force {
    type Output = Self;

    fn mul(self, factor: f32) -> Self {
        Self(self.0 * factor)
    }
}

impl Neg for Force {
    type Output = Self;

    fn neg(self) -> Self {
        Self(-self.0)
    }
}

impl Sum for Force {
    fn sum<I: Iterator<Item = Self>>(forces: I) -> Self {
        forces.fold(Self::ZERO, Add::add)
    }
}
