//! The player car's state, read from the game each tick.

mod chassis;
mod gear;
mod spec;
mod wheel;

pub use super::physics::{Axes, Motion, Vec3};
pub use chassis::{Chassis, WheelState};
pub use gear::{GEARS, gear_code};
pub use spec::{EngineSpec, GearSpec, Spec, WheelSpec};
pub use wheel::{Layout, PerWheel, Wheel};
