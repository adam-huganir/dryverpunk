//! Matching the engine's speed to a gear going in.

mod clutch_pull;
mod free_rev;
mod gear_engage;
mod shift_throttle_cut;

pub use clutch_pull::ClutchPull;
pub use free_rev::FreeRev;
pub use gear_engage::{GearEngageWait, RevMatchThrottle};
pub use shift_throttle_cut::ShiftThrottleCut;
