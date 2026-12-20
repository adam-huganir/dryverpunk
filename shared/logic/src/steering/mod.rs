//! The rim's position to the game's steering input and back.

mod cabin;
mod direct;

pub use cabin::CabinWheel;
pub use direct::DirectSteering;

/// Steering inputs this close to 0 leave the game's own steering in place.
pub const CENTER_EPSILON: f32 = 0.002;
