//! An f32 shared between threads without a lock: the CET mod and the HUD script read values
//! the game loop writes, and the input hook reads values it publishes.

use std::sync::atomic::{AtomicU32, Ordering};

/// An `f32` stored as its bits in an `AtomicU32`. Loads and stores are relaxed: each value
/// stands alone, and none orders other memory.
pub struct AtomicF32(AtomicU32);

impl AtomicF32 {
    pub const fn new(value: f32) -> Self {
        AtomicF32(AtomicU32::new(value.to_bits()))
    }

    /// NaN: unknown until first set.
    pub const fn nan() -> Self {
        Self::new(f32::NAN)
    }

    pub fn load(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }

    pub fn store(&self, value: f32) {
        self.0.store(value.to_bits(), Ordering::Relaxed);
    }
}
