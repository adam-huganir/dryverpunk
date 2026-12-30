//! What a device holds: the crate reads devices through [`Device`], so any input layer can
//! feed it. [`Snapshot`] is a plain one to fill from any API.

/// The axis range, as DirectInput reports it.
pub const AXIS_MIN: i32 = -32768;
pub const AXIS_MAX: i32 = 32767;

/// The axes' names in a bind's text, in DirectInput order.
pub const AXIS_NAMES: [&str; 8] = ["X", "Y", "Z", "Rx", "Ry", "Rz", "slider 0", "slider 1"];

/// The directions of a POV hat, as bits (the same as XInput's D-pad bits).
pub mod pov {
    pub const UP: u16 = 0x0001;
    pub const DOWN: u16 = 0x0002;
    pub const LEFT: u16 = 0x0004;
    pub const RIGHT: u16 = 0x0008;
}

/// A device's state this tick.
pub trait Device: Clone {
    /// Its buttons, down or not, numbered from 0.
    fn buttons(&self) -> &[bool];
    /// X, Y, Z, Rx, Ry, Rz, slider 0, slider 1, `AXIS_MIN..=AXIS_MAX`.
    fn axes(&self) -> [i32; 8];
    /// The directions its first POV hat points, as [`pov`] bits (a diagonal sets two).
    fn pov(&self) -> u16;
}

/// A device's state, filled in by hand.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub buttons: Vec<bool>,
    pub axes: [i32; 8],
    /// [`pov`] bits.
    pub pov: u16,
}

impl Device for Snapshot {
    fn buttons(&self) -> &[bool] {
        &self.buttons
    }

    fn axes(&self) -> [i32; 8] {
        self.axes
    }

    fn pov(&self) -> u16 {
        self.pov
    }
}
