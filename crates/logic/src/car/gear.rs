//! A gear as recordings code it.

/// Gear labels for recordings, by [`gear_code`]: none, N, R, then the forward gears.
pub const GEARS: [&str; 19] = [
    "none", "N", "R", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
    "15", "16",
];

/// A gear (−1 neutral, 0 reverse, 1.. forward; `None` unknown) as its [`GEARS`] label's number.
pub fn gear_code(gear: Option<i32>) -> u8 {
    gear.map_or(0, |g| (g.clamp(-1, 16) + 2) as u8)
}
