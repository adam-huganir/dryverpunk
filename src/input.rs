//! A game controller's state as DirectInput reports it, in the device-independent form the
//! rest of the mod uses.

/// Axis range DirectInput is asked to report every axis in.
pub const AXIS_MIN: i32 = -32768;
pub const AXIS_MAX: i32 = 32767;

/// One snapshot of the device. Axes are scaled to `AXIS_MIN..=AXIS_MAX`.
#[derive(Clone, Debug)]
pub struct State {
    /// X, Y, Z, Rx, Ry, Rz, slider 0, slider 1, in DirectInput order.
    pub axes: [i32; 8],
    /// First POV hat in hundredths of a degree, or `u32::MAX` when centered.
    pub pov: u32,
    pub buttons: [bool; 128],
}

/// The H-shifter position: neutral when no gear button is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gear {
    Reverse,
    Neutral,
    /// 1–6.
    Forward(u8),
}

impl std::fmt::Display for Gear {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Gear::Reverse => write!(f, "R"),
            Gear::Neutral => write!(f, "N"),
            Gear::Forward(n) => write!(f, "{n}"),
        }
    }
}

impl State {
    pub fn pressed(&self) -> impl Iterator<Item = usize> + '_ {
        self.buttons
            .iter()
            .enumerate()
            .filter(|(_, b)| **b)
            .map(|(i, _)| i)
    }

    /// The D-pad (first POV hat) angle in whole degrees clockwise from up, or `None` when
    /// centered. DirectInput reports centered as 0xFFFF in the low word.
    pub fn dpad_degrees(&self) -> Option<u32> {
        (self.pov & 0xFFFF != 0xFFFF).then_some(self.pov / 100)
    }

    /// The D-pad direction as text: "up", "up-right", …, or "-" when centered.
    pub fn dpad(&self) -> &'static str {
        const NAMES: [&str; 8] = [
            "up",
            "up-right",
            "right",
            "down-right",
            "down",
            "down-left",
            "left",
            "up-left",
        ];
        match self.dpad_degrees() {
            Some(degrees) => NAMES[(((degrees + 22) / 45) % 8) as usize],
            None => "-",
        }
    }

    /// The shifter gear, with reverse at button `reverse_button` and gears 1–6 on the next
    /// six buttons (the profile's `shifter_reverse_button`). If several gear buttons read as
    /// held, the lowest wins.
    pub fn gear(&self, reverse_button: usize) -> Gear {
        let first = reverse_button;
        match (first..=first + 6).find(|&b| self.buttons.get(b).is_some_and(|&held| held)) {
            Some(b) if b == first => Gear::Reverse,
            Some(b) => Gear::Forward((b - first) as u8),
            None => Gear::Neutral,
        }
    }
}

#[cfg(test)]
pub(crate) fn with_buttons(held: &[usize]) -> State {
    let mut buttons = [false; 128];
    for &b in held {
        buttons[b] = true;
    }
    State {
        axes: [0; 8],
        pov: u32::MAX,
        buttons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gear_from_the_reverse_button_up() {
        assert_eq!(with_buttons(&[]).gear(11), Gear::Neutral);
        assert_eq!(with_buttons(&[11]).gear(11), Gear::Reverse);
        assert_eq!(with_buttons(&[12]).gear(11), Gear::Forward(1));
        assert_eq!(with_buttons(&[17]).gear(11), Gear::Forward(6));
        assert_eq!(with_buttons(&[18]).gear(11), Gear::Neutral);
        assert_eq!(with_buttons(&[14, 16]).gear(11), Gear::Forward(3));
        // Near the end of the button array: no panic.
        assert_eq!(with_buttons(&[127]).gear(124), Gear::Forward(3));
    }
}
