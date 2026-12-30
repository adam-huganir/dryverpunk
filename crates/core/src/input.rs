//! A game controller's state as DirectInput reports it, in the device-independent form the
//! rest of the mod uses.

/// Axis range DirectInput is asked to report every axis in.
pub use input_binds::{AXIS_MAX, AXIS_MIN};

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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Gear {
    Reverse,
    #[default]
    Neutral,
    Forward(u8),
}

impl Gear {
    /// The number of a forward gear.
    pub fn forward(self) -> Option<u8> {
        match self {
            Self::Forward(n) => Some(n),
            Self::Reverse | Self::Neutral => None,
        }
    }

    /// The game's number for it: -1 neutral, 0 reverse, 1 and up the forward gears.
    pub fn into_game_int(self) -> i32 {
        match self {
            Self::Reverse => 0,
            Self::Neutral => -1,
            Self::Forward(n) => i32::from(n),
        }
    }

    /// The other way: 0 is reverse, 1 and up the forward gears, anything else neutral.
    pub fn from_game_int(value: i32) -> Self {
        match value {
            0 => Gear::Reverse,
            1.. => u8::try_from(value).map_or(Gear::Neutral, Gear::Forward),
            _ => Gear::Neutral,
        }
    }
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

/// Binds (`input_binds`) read the wheel and other devices through this.
impl input_binds::Device for State {
    fn buttons(&self) -> &[bool] {
        &self.buttons
    }

    fn axes(&self) -> [i32; 8] {
        self.axes
    }

    fn pov(&self) -> u16 {
        crate::pad::dpad_bits(self)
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

    /// The H-shifter gear. If several gear buttons read as held, reverse wins, then the
    /// lowest gear.
    pub fn gear(&self, shifter: Shifter) -> Gear {
        let held = |b: usize| self.buttons.get(b).is_some_and(|&held| held);
        if held(shifter.reverse) {
            return Gear::Reverse;
        }
        match (0..shifter.n_forward_gears).find(|&i| held(shifter.first_gear + usize::from(i))) {
            Some(i) => Gear::Forward(i + 1),
            None => Gear::Neutral,
        }
    }
}

/// An H-shifter's buttons on the wheel device: reverse, and the forward gears on the
/// buttons from `first_gear` up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shifter {
    pub reverse: usize,
    pub first_gear: usize,
    pub n_forward_gears: u8,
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
    fn game_gears_survive_the_round_trip() {
        for gear in [
            Gear::Reverse,
            Gear::Neutral,
            Gear::Forward(1),
            Gear::Forward(8),
        ] {
            assert_eq!(Gear::from_game_int(gear.into_game_int()), gear);
        }
        assert_eq!(Gear::from_game_int(-1), Gear::Neutral);
        assert_eq!(Gear::from_game_int(1000), Gear::Neutral);
    }

    #[test]
    fn gear_with_reverse_before_the_gears() {
        // G923 Xbox: R 11, 1-6 on 12-17.
        let s = Shifter {
            reverse: 11,
            first_gear: 12,
            n_forward_gears: 6,
        };
        assert_eq!(with_buttons(&[]).gear(s), Gear::Neutral);
        assert_eq!(with_buttons(&[11]).gear(s), Gear::Reverse);
        assert_eq!(with_buttons(&[12]).gear(s), Gear::Forward(1));
        assert_eq!(with_buttons(&[17]).gear(s), Gear::Forward(6));
        assert_eq!(with_buttons(&[18]).gear(s), Gear::Neutral);
        assert_eq!(with_buttons(&[14, 16]).gear(s), Gear::Forward(3));
        // Near the end of the button array: no panic.
        let end = Shifter {
            reverse: 124,
            first_gear: 125,
            n_forward_gears: 6,
        };
        assert_eq!(with_buttons(&[127]).gear(end), Gear::Forward(3));
    }

    #[test]
    fn gear_with_reverse_after_the_gears() {
        // G29 / G923 PlayStation: 1-6 on 12-17, R 18.
        let s = Shifter {
            reverse: 18,
            first_gear: 12,
            n_forward_gears: 6,
        };
        assert_eq!(with_buttons(&[18]).gear(s), Gear::Reverse);
        assert_eq!(with_buttons(&[12]).gear(s), Gear::Forward(1));
        assert_eq!(with_buttons(&[17]).gear(s), Gear::Forward(6));
        assert_eq!(with_buttons(&[11]).gear(s), Gear::Neutral);
        assert_eq!(with_buttons(&[13, 18]).gear(s), Gear::Reverse);
    }
}
