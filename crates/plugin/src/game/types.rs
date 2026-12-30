//! Engine value types for script call results.

use red4ext_rs::NativeRepr;

/// The engine's `Vector4` (world space, z up), for script call results. Ours, not
/// red4ext-rs-bindings': `call!` needs `Default` on return types, which the generated one
/// doesn't derive (and can't be added to a foreign type).
#[derive(Clone, Copy, Default, Debug)]
#[repr(C, align(16))]
pub struct Vector4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

unsafe impl NativeRepr for Vector4 {
    const NAME: &'static str = "Vector4";
}
