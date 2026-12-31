//! Whether the wheel gets force: the setting, and the kill switch that stops it for now.

/// The kill switch only counts while the setting is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FfbSwitch {
    #[default]
    On,
    /// By the kill switch, until it's pressed again or the setting is switched off and on.
    Stopped,
    /// In the settings.
    Off,
}

impl FfbSwitch {
    /// `pressed`: the kill switch, this tick.
    pub fn next(self, setting_on: bool, pressed: bool) -> Self {
        match (setting_on, self, pressed) {
            (false, _, _) => Self::Off,
            (true, Self::On | Self::Off, true) => Self::Stopped,
            (true, Self::Stopped, true) => Self::On,
            (true, Self::Off, false) => Self::On,
            (true, Self::On | Self::Stopped, false) => self,
        }
    }

    /// For the driver, after a press.
    pub fn message(self) -> &'static str {
        match self {
            Self::On => "Force feedback on",
            Self::Stopped => "Force feedback off (Pause turns it back on)",
            Self::Off => "Force feedback is off in the settings",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FfbSwitch::{self, Off, On, Stopped};

    const PRESSED: bool = true;

    #[test]
    fn a_press_stops_the_force_and_the_next_one_brings_it_back() {
        assert_eq!(On.next(true, PRESSED), Stopped);
        assert_eq!(Stopped.next(true, !PRESSED), Stopped);
        assert_eq!(Stopped.next(true, PRESSED), On);
    }

    #[test]
    fn switching_the_setting_off_and_on_clears_the_kill_switch() {
        assert_eq!(Stopped.next(false, !PRESSED), Off);
        assert_eq!(Off.next(true, !PRESSED), On);
    }

    #[test]
    fn a_press_does_nothing_while_the_setting_is_off() {
        for switch in [On, Stopped, Off] {
            assert_eq!(switch.next(false, PRESSED), Off);
        }
        assert_eq!(FfbSwitch::default().next(true, !PRESSED), On);
    }
}
