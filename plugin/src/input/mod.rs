//! Input devices besides the wheel (separate pedals, a handbrake lever) and the wheel's buttons
//! as Xbox pad buttons through the `XInputGetState` hook.

pub mod external_device;
pub mod handbrake;
pub mod handbrake_bind;
pub mod pad_buttons;
pub mod pedals;
pub mod xinput;
