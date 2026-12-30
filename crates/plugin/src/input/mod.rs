//! Binds (Dryverpunk's side of the `input_binds` crate, which also has the tap, hold, double tap
//! and modifier gestures) and the devices they read besides the wheel (separate pedals, a
//! handbrake lever, a shifter), and the wheel's
//! buttons as Xbox pad buttons through the `XInputGetState` hook.

pub mod attached;
pub mod bind;
pub mod devices;
pub mod handbrake;
pub mod latch;
pub mod pad_buttons;
pub mod xinput;

pub use input_binds::gesture;
