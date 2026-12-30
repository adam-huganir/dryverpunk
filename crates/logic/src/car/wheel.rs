use std::ops::{Index, IndexMut};

use serde::Serialize;

/// A wheel, in the game's order. A motorcycle uses `FrontLeft` (front) and `FrontRight` (rear).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wheel {
    FrontLeft,
    FrontRight,
    RearRight,
    RearLeft,
}

impl Wheel {
    pub const ALL: [Wheel; 4] = [
        Wheel::FrontLeft,
        Wheel::FrontRight,
        Wheel::RearRight,
        Wheel::RearLeft,
    ];

    /// The game's index, 0..4.
    pub const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    #[default]
    Car,
    Motorcycle,
}

impl Layout {
    pub fn wheels(self) -> &'static [Wheel] {
        match self {
            Layout::Car => &Wheel::ALL,
            Layout::Motorcycle => &[Wheel::FrontLeft, Wheel::FrontRight],
        }
    }

    pub fn front(self) -> &'static [Wheel] {
        match self {
            Layout::Car => &[Wheel::FrontLeft, Wheel::FrontRight],
            Layout::Motorcycle => &[Wheel::FrontLeft],
        }
    }
}

/// One value per wheel, indexed by [`Wheel`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct PerWheel<T>(pub [T; 4]);

impl<T> PerWheel<T> {
    pub fn map<U>(self, f: impl FnMut(T) -> U) -> PerWheel<U> {
        PerWheel(self.0.map(f))
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.0.iter()
    }
}

impl<T> Index<Wheel> for PerWheel<T> {
    type Output = T;
    fn index(&self, wheel: Wheel) -> &T {
        &self.0[wheel.index()]
    }
}

impl<T> IndexMut<Wheel> for PerWheel<T> {
    fn index_mut(&mut self, wheel: Wheel) -> &mut T {
        &mut self.0[wheel.index()]
    }
}
