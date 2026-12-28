//! Wheel profiles (docs/using/hardware/wheels.md): what differs between wheels, such as the
//! rotation, which axis is which, the pedal direction, the force sign and the shifter and
//! handbrake buttons. [`Wheel::open`](crate::directinput::Wheel::open) matches the attached device
//! against [`PROFILES`] and otherwise uses [`GENERIC`]. The plugin's settings can override
//! each value.
//!
//! One file per vendor. A profile built from outside sources rather than measured on the
//! device has `verified: false`. To add a wheel, measure it with `task probe` and add a profile
//! (docs/contributing/hardware.md).

mod lever;
mod logitech;
mod moza;

pub use crate::input::Shifter;
pub use lever::{LEVERS, LeverProfile, PXN_HB, lever_for};
pub use logitech::{G25_G27, G29, G920, G923, LOGITECH};
pub use moza::MOZA;

/// Names of `State::axes`, in DirectInput order (the bind texts' axis names).
pub use input_binds::AXIS_NAMES;

/// The USB products of a vendor that a profile matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Products {
    /// Any product of the vendor. Only for vendors whose VID covers nothing but wheels the
    /// profile fits: Moza's and Simagic's VIDs also cover pedals and shifters.
    Any,
    /// These product IDs: one model's IDs in its different modes.
    Only(&'static [u16]),
}

/// How the wheel's rev lights are driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevLights {
    None,
    /// The Logitech driver's DirectInput escape (`crates/core/src/directinput/logitech.rs`).
    LogitechEscape,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelProfile {
    pub name: &'static str,
    /// USB vendor ID, and the products of that vendor that match.
    pub vid: u16,
    pub products: Products,
    /// Measured on the device; false for a profile built from outside sources.
    pub verified: bool,
    /// Lock-to-lock rotation the wheel reports over its full steering axis, degrees.
    pub rotation_deg: f32,
    /// Multiplier from our force convention (positive pushes right) to the DirectInput
    /// constant-force magnitude.
    pub force_sign: f32,
    /// Minimum force lifting small forces past a weak zone near zero force (`m` in the FFB
    /// model): Logitech's gear drives have one; a direct-drive base has none, and the lift
    /// would feel like a notch at center there. The setting `wheel.min_force` overrides it.
    pub min_force: f32,
    /// Degrees past the steering range for the soft-lock wall to reach full force. A steep wall
    /// throws a strong rim back, since the rim answers a force change 12-15 ms late; a gear
    /// drive is weak and slow enough for a steep one.
    pub soft_lock_ramp_deg: f32,
    pub steer_axis: usize,
    pub throttle_axis: usize,
    pub brake_axis: usize,
    pub clutch_axis: Option<usize>,
    /// Pedal axes read +max when released and -max when fully pressed.
    pub pedals_released_at_max: bool,
    /// The H-shifter on the wheel device.
    pub shifter: Option<Shifter>,
    /// Button that holds the game's handbrake (the pad's A, [`crate::pad::HANDBRAKE`]).
    pub handbrake_button: Option<usize>,
    /// Paddles: gear up and down with the manual gearbox, else the pad's right and left
    /// bumpers.
    pub upshift_button: Option<usize>,
    pub downshift_button: Option<usize>,
    /// Toggles force feedback (the plugin's kill switch, like F8).
    pub ffb_toggle_button: Option<usize>,
    /// Toggles the manual gearbox (the `gearbox.manual` setting).
    pub gearbox_toggle_button: Option<usize>,
    /// Starts the engine after a stall with the manual gearbox (with the clutch in or in
    /// neutral): the Profile value of the `controls.engine_start` bind.
    pub engine_start_button: Option<usize>,
    /// Wheel buttons passed to the virtual Xbox pad as they are (wheel button, pad button).
    /// The D-pad (POV hat) always goes to the pad's D-pad.
    pub pad_buttons: &'static [(usize, u16)],
    pub rev_lights: RevLights,
}

/// Every known wheel. The first match wins, so exact matches go before vendor-wide ones.
pub const PROFILES: &[WheelProfile] = &[G923, G920, G29, G25_G27, LOGITECH, MOZA];

/// Any other force-feedback wheel (DirectInput type "driving" or "first person"): a guess (the
/// G923's common axis layout, the DirectInput force sign, no shifter or handbrake button), to
/// correct with the settings.
pub const GENERIC: WheelProfile = WheelProfile {
    name: "generic wheel",
    vid: 0,
    products: Products::Any,
    verified: false,
    rotation_deg: 900.0,
    force_sign: 1.0,
    min_force: 0.0,
    soft_lock_ramp_deg: 20.0,
    steer_axis: 0,
    throttle_axis: 1,
    brake_axis: 5,
    clutch_axis: Some(6),
    pedals_released_at_max: true,
    shifter: None,
    handbrake_button: None,
    upshift_button: None,
    downshift_button: None,
    ffb_toggle_button: None,
    gearbox_toggle_button: None,
    engine_start_button: None,
    pad_buttons: &[],
    rev_lights: RevLights::None,
};

impl WheelProfile {
    pub fn matches(&self, vid: u16, pid: u16) -> bool {
        self.vid == vid
            && match self.products {
                Products::Any => true,
                Products::Only(pids) => pids.contains(&pid),
            }
    }

    /// The name with "(unverified)" for a profile not measured on the device.
    pub fn label(&self) -> String {
        if self.verified {
            self.name.to_string()
        } else {
            format!("{} (unverified)", self.name)
        }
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
        let p = for_device(0x046D, 0xC26E);
        assert_eq!(p.name, G923.name);
        assert!(p.verified);
        assert_eq!(p.label(), "Logitech G923");
    }

    #[test]
    fn logitech_models_get_their_profiles() {
        assert_eq!(for_device(0x046D, 0xC262).name, G920.name);
        for pid in [0xC24F, 0xC260, 0xC266] {
            let p = for_device(0x046D, pid);
            assert_eq!(p.name, G29.name);
            assert_eq!(
                p.shifter,
                Some(Shifter {
                    reverse: 18,
                    first_gear: 12,
                    n_forward_gears: 6,
                })
            );
        }
        for pid in [0xC299, 0xC29B] {
            assert_eq!(for_device(0x046D, pid).clutch_axis, Some(7));
        }
        assert!(G29.verified && G29.label() == G29.name);
    }

    #[test]
    fn other_logitech_wheels_get_the_g923_values() {
        // Driving Force GT.
        let dfgt = for_device(0x046D, 0xC29A);
        assert_eq!(dfgt.name, LOGITECH.name);
        assert_eq!(dfgt.force_sign, G923.force_sign);
        assert_eq!(dfgt.shifter, G923.shifter);
    }

    #[test]
    fn moza_bases_match_and_its_peripherals_do_not() {
        for pid in [
            0x0000, 0x0002, 0x0004, 0x0005, 0x0006, 0x0010, 0x0012, 0x0014, 0x0015, 0x0016,
        ] {
            assert_eq!(known(0x346E, pid).map(|p| p.name), Some(MOZA.name));
        }
        // SR-P pedals, CRP pedals, a shifter.
        for pid in [0x0003, 0x0001, 0x0020] {
            assert!(known(0x346E, pid).is_none());
        }
        assert_eq!(MOZA.rev_lights, RevLights::None);
    }

    #[test]
    fn unknown_devices_get_the_generic_profile() {
        assert!(known(0x1234, 0x5678).is_none());
        assert_eq!(for_device(0x1234, 0x5678).name, GENERIC.name);
    }

    #[test]
    fn exact_profiles_come_before_vendor_wide_ones() {
        // A vendor-wide profile listed before one of its vendor's exact ones would shadow it.
        for (i, wide) in PROFILES.iter().enumerate() {
            if wide.products == Products::Any {
                assert!(PROFILES[i + 1..].iter().all(|p| p.vid != wide.vid));
            }
        }
    }
}
