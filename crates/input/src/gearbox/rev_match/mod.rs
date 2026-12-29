//! Matching the engine's speed to a gear going in.

mod clutch_pull;
mod free_rev;
mod gear_engage;
mod shift_throttle_cut;

pub use clutch_pull::ClutchPull;
pub use free_rev::FreeRev;
pub use gear_engage::{GearEngageWait, RevMatchThrottle};
pub use shift_throttle_cut::ShiftThrottleCut;

/// Under this speed the driver is pulling away, not shifting.
pub(super) const REV_MATCH_MIN_SPEED_M_S: f32 = 3.0;
/// The engine counts as at the gear's speed within this share of its range.
const MATCHED_RPM_MARGIN: f32 = 0.05;
/// A longer tick is a hitch.
const MAX_TICK_S: f32 = 0.1;
