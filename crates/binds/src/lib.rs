//! Input binds for games and mods: what an action or an axis is read from, kept as text a
//! settings page can show and save, and read each tick from any devices.
//!
//! - [`Bind`]: a button, POV direction, axis or key on a device named by its USB IDs, or the
//!   application's default ([`Bind::Default`]), parsed from and written to text in the
//!   application's [`Words`].
//! - [`Trigger`]: an action's bind with a kind ([`Kind`]: a press, a hold, a double tap) and the
//!   modifier's layer, written as prefixes (`Mod + Hold: Key: H`).
//! - [`Listener`]: a row waiting for its bind takes the next input that goes down, or the next
//!   axis that moves far, from every device and the keyboard.
//! - [`gesture`]: [`gesture::Gestures`] turns presses into what each trigger reads as held
//!   (holds, tap-dance double taps, the modifier's layer); [`gesture::Capture`] reads a trigger's
//!   kind from the gesture made while its row listens.
//!
//! Devices are read through [`Device`]; [`Snapshot`] is one to fill in by hand. The crate has no
//! dependencies and does no I/O: the application reads its devices and keys and hands them in
//! as [`Inputs`] each tick.

pub mod bind;
pub mod device;
pub mod gesture;

pub use bind::{
    Accepts, Axis, Bind, DeviceId, Input, Inputs, Kind, Listener, MAX_TEXT, Source, Trigger, Words,
};
pub use device::{AXIS_MAX, AXIS_MIN, AXIS_NAMES, Device, Snapshot, pov};
