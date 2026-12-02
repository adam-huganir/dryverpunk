//! Wheel profiles (docs/using/hardware/wheels.md): what differs between wheels, such as the
//! rotation, which axis is which, the pedal direction, the force sign and the shifter and
//! handbrake buttons. [`Wheel::open`](crate::wheel::Wheel::open) matches the attached device
//! against [`PROFILES`] and otherwise uses [`GENERIC`]. The plugin's settings can override
//! each value.
//!
//! Only the G923 has been tested. To add a wheel, measure it with `task probe` and add a
//! profile here.

/// Indices into `State::axes`, in DirectInput order.
pub const AXIS_NAMES: [&str; 8] = ["X", "Y", "Z", "Rx", "Ry", "Rz", "slider 0", "slider 1"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelProfile {
    pub name: &'static str,
    /// USB vendor ID, and the product ID (`None` matches any product of the vendor).
    pub vid: u16,
    pub pid: Option<u16>,
    /// Lock-to-lock rotation the wheel reports over its full steering axis, degrees.
    pub rotation_deg: f32,
    /// Multiplier from our force convention (positive pushes right) to the DirectInput
    /// constant-force magnitude.
    pub force_sign: f32,
    pub steer_axis: usize,
    pub throttle_axis: usize,
    pub brake_axis: usize,
    pub clutch_axis: Option<usize>,
    /// Pedal axes read +max when released and -max when fully pressed.
    pub pedals_released_at_max: bool,
    /// Shifter button for reverse; gears 1-6 are the next six buttons.
    pub shifter_reverse_button: Option<usize>,
    /// Button that holds the game's handbrake (the pad's A, [`pad::HANDBRAKE`]).
    pub handbrake_button: Option<usize>,
    /// Paddles: gear up and down with the manual gearbox, else the pad's right and left
    /// bumpers.
    pub upshift_button: Option<usize>,
    pub downshift_button: Option<usize>,
    /// Toggles force feedback (the plugin's kill switch, like F8).
    pub ffb_toggle_button: Option<usize>,
    /// Toggles the manual gearbox (the `gearbox.manual` setting).
    pub gearbox_toggle_button: Option<usize>,
    /// Wheel buttons passed to the virtual Xbox pad as they are (wheel button, pad button).
    /// The D-pad (POV hat) always goes to the pad's D-pad.
    pub pad_buttons: &'static [(usize, u16)],
}

/// Xbox pad buttons (`XINPUT_GAMEPAD_*` bits), for [`WheelProfile::pad_buttons`].
pub mod pad {
    pub const DPAD_UP: u16 = 0x0001;
    pub const DPAD_DOWN: u16 = 0x0002;
    pub const DPAD_LEFT: u16 = 0x0004;
    pub const DPAD_RIGHT: u16 = 0x0008;
    pub const START: u16 = 0x0010;
    pub const BACK: u16 = 0x0020;
    pub const LEFT_THUMB: u16 = 0x0040;
    pub const RIGHT_THUMB: u16 = 0x0080;
    pub const LEFT_SHOULDER: u16 = 0x0100;
    pub const RIGHT_SHOULDER: u16 = 0x0200;
    pub const A: u16 = 0x1000;
    pub const B: u16 = 0x2000;
    pub const X: u16 = 0x4000;
    pub const Y: u16 = 0x8000;
    /// The game's handbrake on the pad (`Vehicle_Handbrake`, game 2.5).
    pub const HANDBRAKE: u16 = A;

    /// Every button with its name, for the log.
    pub const NAMES: [(u16, &str); 14] = [
        (DPAD_UP, "up"),
        (DPAD_DOWN, "down"),
        (DPAD_LEFT, "left"),
        (DPAD_RIGHT, "right"),
        (START, "start"),
        (BACK, "back"),
        (LEFT_THUMB, "LS"),
        (RIGHT_THUMB, "RS"),
        (LEFT_SHOULDER, "LB"),
        (RIGHT_SHOULDER, "RB"),
        (A, "A"),
        (B, "B"),
        (X, "X"),
        (Y, "Y"),
    ];

    /// The held buttons as text ("up+A"), or "-".
    pub fn text(buttons: u16) -> String {
        let held: Vec<&str> = NAMES
            .iter()
            .filter(|(bit, _)| buttons & bit != 0)
            .map(|(_, name)| *name)
            .collect();
        if held.is_empty() {
            "-".into()
        } else {
            held.join("+")
        }
    }
}

/// The G923's own buttons as the pad buttons they're labeled with (measured with `task probe`,
/// 2026-11-30; docs/using/hardware/g923.md). + 18 toggles FFB and − 19 the manual gearbox instead; the dial (20 / 21)
/// is free.
const G923_PAD: [(usize, u16); 10] = [
    (0, pad::A),
    (1, pad::B),
    (2, pad::X),
    (3, pad::Y),
    (6, pad::START),
    (7, pad::BACK),
    (8, pad::RIGHT_THUMB),
    (9, pad::LEFT_THUMB),
    // The accept button (red dial press) also works as A, the game's handbrake.
    (22, pad::A),
    // Xbox button as RB: the game's pad radio in the car (`VehicleInsideWheel_Button`), so
    // the radio still works while the paddles shift gears.
    (10, pad::RIGHT_SHOULDER),
];

/// Logitech G923 (Xbox and PC), measured in tasks 3 and 4 (docs/using/hardware/g923.md).
pub const G923: WheelProfile = WheelProfile {
    name: "Logitech G923",
    vid: 0x046D,
    pid: Some(0xC26E),
    rotation_deg: 900.0,
    // A negative magnitude turns the wheel right (seen in game 2026-11-24).
    force_sign: -1.0,
    steer_axis: 0,
    throttle_axis: 1,
    brake_axis: 5,
    clutch_axis: Some(6),
    pedals_released_at_max: true,
    // Driving Force Shifter: R = 11, 1-6 = 12-17 (user-mapped 2026-11-24).
    shifter_reverse_button: Some(11),
    // Accept button (user-mapped 2026-11-25).
    handbrake_button: Some(22),
    // Right paddle up, left paddle down (user-mapped 2026-11-25).
    upshift_button: Some(4),
    downshift_button: Some(5),
    ffb_toggle_button: Some(18),
    gearbox_toggle_button: Some(19),
    pad_buttons: &G923_PAD,
};

/// Any other Logitech wheel (G29, G920, G27...): the G923's values, as before profiles
/// existed (every Logitech wheel was driven like the G923). Unverified; the force sign is
/// the one that matters, since a wrong one pushes the wheel away from center.
pub const LOGITECH: WheelProfile = WheelProfile {
    name: "Logitech wheel (unverified, G923 values)",
    pid: None,
    ..G923
};

/// Every known wheel. The first match wins, so exact matches go before vendor-wide ones.
pub const PROFILES: [WheelProfile; 2] = [G923, LOGITECH];

/// Any other force-feedback wheel (DirectInput type "driving"): a guess (the G923's common axis layout, the
/// DirectInput force sign, no shifter or handbrake button), to correct with the settings.
pub const GENERIC: WheelProfile = WheelProfile {
    name: "generic wheel (unverified)",
    vid: 0,
    pid: None,
    rotation_deg: 900.0,
    force_sign: 1.0,
    steer_axis: 0,
    throttle_axis: 1,
    brake_axis: 5,
    clutch_axis: Some(6),
    pedals_released_at_max: true,
    shifter_reverse_button: None,
    handbrake_button: None,
    upshift_button: None,
    downshift_button: None,
    ffb_toggle_button: None,
    gearbox_toggle_button: None,
    pad_buttons: &[],
};

impl WheelProfile {
    pub fn matches(&self, vid: u16, pid: u16) -> bool {
        self.vid == vid && self.pid.is_none_or(|p| p == pid)
    }
}

/// The known profile for a device, if there is one.
pub fn known(vid: u16, pid: u16) -> Option<&'static WheelProfile> {
    PROFILES.iter().find(|p| p.matches(vid, pid))
}

/// The profile for a device: a known one, else [`GENERIC`].
pub fn for_device(vid: u16, pid: u16) -> &'static WheelProfile {
    known(vid, pid).unwrap_or(&GENERIC)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn g923_matches_its_profile() {
        assert_eq!(for_device(0x046D, 0xC26E).name, G923.name);
    }

    #[test]
    fn other_logitech_wheels_get_the_g923_values() {
        let g29 = for_device(0x046D, 0xC24F);
        assert_eq!(g29.name, LOGITECH.name);
        assert_eq!(g29.force_sign, G923.force_sign);
        assert_eq!(g29.shifter_reverse_button, G923.shifter_reverse_button);
    }

    #[test]
    fn pad_text_names_held_buttons() {
        assert_eq!(pad::text(0), "-");
        assert_eq!(pad::text(pad::A | pad::DPAD_UP), "up+A");
    }

    #[test]
    fn unknown_devices_get_the_generic_profile() {
        assert!(known(0x1234, 0x5678).is_none());
        assert_eq!(for_device(0x1234, 0x5678).name, GENERIC.name);
    }
}
