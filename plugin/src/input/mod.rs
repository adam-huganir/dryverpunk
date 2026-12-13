//! Binds and the devices they read besides the wheel (separate pedals, a handbrake lever, a
//! shifter), how an action's input acts (tap, hold, double tap, the modifier), and the wheel's
//! buttons as Xbox pad buttons through the `XInputGetState` hook.

pub mod bind;
pub mod devices;
pub mod gesture;
pub mod handbrake;
pub mod latch;
pub mod pad_buttons;
pub mod xinput;
