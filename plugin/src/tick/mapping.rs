//! The wheel's mapping each tick: its profile (`dryverpunk_core::profile`) with the settings'
//! overrides (docs/using/hardware/wheels.md), the pedals' values, and the steering range and
//! command, which change with CyberpunkVR Port's cabin lock.

use dryverpunk_core::input::{AXIS_MAX, Gear, State};
use dryverpunk_core::profile::{self, Shifter, WheelProfile};
use dryverpunk_core::steering;

use crate::settings::Settings;

/// Smallest `wheel.rotation_deg` taken as an override; below it the profile's rotation is used.
const MIN_ROTATION_DEG: f32 = 90.0;

/// The wheel's mapping this tick: its profile (`dryverpunk_core::profile`) with the settings'
/// overrides (docs/using/hardware/wheels.md).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mapping {
    pub profile: &'static str,
    /// The profile was measured on the device (`WheelProfile::verified`).
    pub verified: bool,
    pub rotation_deg: f32,
    /// Indices in `State::axes` (X, Y, Z, Rx, Ry, Rz, slider 0, slider 1).
    pub steer_axis: usize,
    pub throttle_axis: usize,
    pub brake_axis: usize,
    pub clutch_axis: Option<usize>,
    /// Per pedal (throttle, brake, clutch): released at +max, else at -max.
    pub pedals_released_at_max: [bool; 3],
    /// The clutch pedal brakes too and isn't a clutch (`wheel.clutch_as_brake`).
    pub clutch_as_brake: bool,
    /// The pedal axes are on the separate pedal device (`input/pedals.rs`), not the wheel.
    pub separate_pedals: bool,
    pub force_sign: f32,
    pub shifter: Option<Shifter>,
    pub handbrake_button: Option<usize>,
    pub upshift_button: Option<usize>,
    pub downshift_button: Option<usize>,
    pub ffb_toggle_button: Option<usize>,
    pub gearbox_toggle_button: Option<usize>,
    /// Starts the engine after a stall (manual gearbox).
    pub engine_start_button: Option<usize>,
    /// Wheel buttons passed to the pad as they are (the profile's).
    pub pad_buttons: &'static [(usize, u16)],
    /// Wheel position (fraction of the half rotation, each way) for the car's full lock:
    /// `steer.range_deg` over the rotation (540 / 900 = 0.6, ±270°). Also the soft-lock wall
    /// while `general.enabled` injects the wheel.
    pub steer_range: f32,
}

impl Mapping {
    /// `separate_pedals`: the pedal axes are read from the separate pedal device, which
    /// defaults to X, Y, Z, released at the low end.
    pub fn resolve(p: &'static WheelProfile, s: &Settings, separate_pedals: bool) -> Self {
        // -1 (any negative) means the profile's value.
        let axis = |v: i32, profile: usize| usize::try_from(v).unwrap_or(profile);
        let pick = |v: i32, profile: Option<usize>| usize::try_from(v).ok().or(profile);
        // Below `MIN_ROTATION_DEG` is "use the profile": a slider dragged back to "0" can
        // stop at 0.3, which would otherwise be a 0.3° wheel.
        let rotation_deg = if s.wheel_rotation_deg >= MIN_ROTATION_DEG {
            s.wheel_rotation_deg
        } else {
            p.rotation_deg
        };
        let flip = if s.invert_force { -1.0 } else { 1.0 };
        let (throttle_axis, brake_axis, clutch_axis, released_at_max) = if separate_pedals {
            (0, 1, Some(2), false)
        } else {
            (
                p.throttle_axis,
                p.brake_axis,
                p.clutch_axis,
                p.pedals_released_at_max,
            )
        };
        let released = released_at_max != s.invert_pedals;
        let shifter = shifter(
            p.shifter,
            usize::try_from(s.shifter_reverse_button).ok(),
            usize::try_from(s.shifter_first_gear_button).ok(),
        );
        Mapping {
            profile: p.name,
            verified: p.verified,
            rotation_deg,
            steer_axis: axis(s.steer_axis, p.steer_axis),
            throttle_axis: axis(s.throttle_axis, throttle_axis),
            brake_axis: axis(s.brake_axis, brake_axis),
            clutch_axis: pick(s.clutch_axis, clutch_axis),
            pedals_released_at_max: [
                released != s.invert_throttle,
                released != s.invert_brake,
                released != s.invert_clutch,
            ],
            clutch_as_brake: s.clutch_as_brake,
            separate_pedals,
            force_sign: p.force_sign * flip,
            shifter,
            handbrake_button: pick(s.handbrake_button, p.handbrake_button),
            upshift_button: pick(s.upshift_button, p.upshift_button),
            downshift_button: pick(s.downshift_button, p.downshift_button),
            ffb_toggle_button: pick(s.ffb_toggle_button, p.ffb_toggle_button),
            gearbox_toggle_button: pick(s.gearbox_toggle_button, p.gearbox_toggle_button),
            engine_start_button: pick(s.engine_start_button, p.engine_start_button),
            pad_buttons: p.pad_buttons,
            steer_range: (s.steer_range_deg / rotation_deg).clamp(0.05, 1.0),
        }
    }

    /// The wheel position, -1 (left) .. 1 (right) over the full rotation.
    pub fn steer(&self, state: &State) -> f32 {
        state.axes[self.steer_axis] as f32 / AXIS_MAX as f32
    }

    /// The H-shifter gear; always neutral without a shifter.
    pub fn gear(&self, state: &State) -> Gear {
        self.shifter.map_or(Gear::Neutral, |s| state.gear(s))
    }

    pub fn text(&self) -> String {
        let axis = |a: usize| profile::AXIS_NAMES[a];
        let button = |b: Option<usize>| b.map_or("none".to_string(), |b| b.to_string());
        format!(
            "profile {}{}\n{:.0}° lock to lock; axes: steering {}, {}throttle {}, brake {}, clutch {}; pedals released at {}{}; force sign {:+}; buttons: shifter reverse {}, 1st gear {}, handbrake {}, paddles {}/{}, engine start {}",
            self.profile,
            if self.verified { "" } else { " (unverified)" },
            self.rotation_deg,
            axis(self.steer_axis),
            if self.separate_pedals {
                "on the pedal device: "
            } else {
                ""
            },
            axis(self.throttle_axis),
            axis(self.brake_axis),
            self.clutch_axis.map_or("none", axis),
            self.pedals_released_at_max
                .map(|m| if m { "+max" } else { "-max" })
                .join("/"),
            if self.clutch_as_brake {
                " (clutch brakes)"
            } else {
                ""
            },
            self.force_sign,
            button(self.shifter.map(|s| s.reverse)),
            button(self.shifter.map(|s| s.first_gear)),
            button(self.handbrake_button),
            button(self.upshift_button),
            button(self.downshift_button),
            button(self.engine_start_button),
        )
    }
}

/// The shifter: the profile's, with each button overridden on its own by the settings
/// (`None` = the profile's). A wheel whose profile has no shifter gets one from a reverse
/// setting, with 1st gear on the next button unless that is set too.
fn shifter(
    profile: Option<Shifter>,
    reverse: Option<usize>,
    first_gear: Option<usize>,
) -> Option<Shifter> {
    match (profile, reverse) {
        (Some(p), _) => Some(Shifter {
            reverse: reverse.unwrap_or(p.reverse),
            first_gear: first_gear.unwrap_or(p.first_gear),
        }),
        (None, Some(reverse)) => Some(Shifter {
            reverse,
            first_gear: first_gear.unwrap_or(reverse + 1),
        }),
        (None, None) => None,
    }
}

/// A pedal axis as 0 (released) .. 1 (fully pressed): released at +max and pressed at -max,
/// or the other way round.
pub fn pedal_value(raw: i32, released_at_max: bool) -> f32 {
    let r = raw as f32 / AXIS_MAX as f32;
    let r = if released_at_max { r } else { -r };
    ((1.0 - r) / 2.0).clamp(0.0, 1.0)
}

/// Whether VR 325° cabin-wheel lock & 1:1 cubic matching is active this tick (cars only;
/// motorcycles use handlebars rather than the 325° car wheel animation).
pub fn vr_cabin_lock_active(s: &Settings, vr_stereo_active: bool, bike: bool) -> bool {
    s.vr_enabled && s.vr_match_cabin_lock && vr_stereo_active && !bike
}

/// Steering range (degrees lock to lock) in effect this tick: when VR stereo is active and
/// `vr.match_cabin_lock` is on (for a car), matches CyberpunkVR Port's 325° cabin wheel range.
pub fn effective_steer_range_deg(s: &Settings, vr_stereo_active: bool, bike: bool) -> f32 {
    if vr_cabin_lock_active(s, vr_stereo_active, bike) {
        steering::CABIN_LOCK_DEG
    } else {
        s.steer_range_deg
    }
}

/// Direct-mode `TurnX` for the current tick: the cabin-lock match when it's active on a car
/// ([`vr_cabin_lock_active`]), else the steering curve (`steering::steer_command`).
pub fn steer_command(
    wheel: f32,
    range: f32,
    s: &Settings,
    vr_stereo_active: bool,
    bike: bool,
) -> f32 {
    steering::steer_command(
        wheel,
        range,
        s.steer_curve,
        vr_cabin_lock_active(s, vr_stereo_active, bike),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn g923_default_mapping() {
        let map = Mapping::resolve(&profile::G923, &Settings::default(), false);
        // Full lock at ±0.6 of the wheel (540° of 900°).
        assert!((map.steer_range - 0.6).abs() < 1e-6);
        assert_eq!(
            (map.steer_axis, map.throttle_axis, map.brake_axis),
            (0, 1, 5)
        );
        assert_eq!(map.clutch_axis, Some(6));
        assert_eq!(map.force_sign, -1.0);
        assert_eq!(map.handbrake_button, Some(22));
    }

    #[test]
    fn overrides_replace_the_profile() {
        let s = Settings {
            wheel_rotation_deg: 1080.0,
            steer_axis: 2,
            invert_pedals: true,
            invert_force: true,
            handbrake_button: 3,
            ..Default::default()
        };
        let map = Mapping::resolve(&profile::G923, &s, false);
        assert_eq!(map.rotation_deg, 1080.0);
        assert!((map.steer_range - 0.5).abs() < 1e-6);
        assert_eq!(map.steer_axis, 2);
        assert_eq!(map.pedals_released_at_max, [false; 3]);
        assert_eq!(map.force_sign, 1.0);
        assert_eq!(map.handbrake_button, Some(3));
        assert_eq!(pedal_value(AXIS_MAX, false), 1.0);
        assert_eq!(pedal_value(AXIS_MAX, true), 0.0);
        // A slider left just above 0 still means the profile.
        let near_zero = Settings {
            wheel_rotation_deg: 0.4,
            ..Default::default()
        };
        assert_eq!(
            Mapping::resolve(&profile::G923, &near_zero, false).rotation_deg,
            900.0
        );
    }

    #[test]
    fn shifter_buttons_override_one_at_a_time() {
        let g923 = |s: &Settings| Mapping::resolve(&profile::G923, s, false).shifter;
        let at = |reverse, first_gear| {
            Some(Shifter {
                reverse,
                first_gear,
            })
        };
        assert_eq!(g923(&Settings::default()), at(11, 12));
        // Reverse moved, gears stay: the G29 layout on a G923 profile.
        let s = Settings {
            shifter_reverse_button: 18,
            ..Default::default()
        };
        assert_eq!(g923(&s), at(18, 12));
        let s = Settings {
            shifter_first_gear_button: 20,
            ..Default::default()
        };
        assert_eq!(g923(&s), at(11, 20));
        // No shifter in the profile: reverse alone puts the gears after it.
        let generic = |s: &Settings| Mapping::resolve(&profile::GENERIC, s, false).shifter;
        assert_eq!(generic(&Settings::default()), None);
        let s = Settings {
            shifter_reverse_button: 8,
            ..Default::default()
        };
        assert_eq!(generic(&s), at(8, 9));
        let s = Settings {
            shifter_first_gear_button: 2,
            ..s
        };
        assert_eq!(generic(&s), at(8, 2));
        // 1st gear alone, without reverse, is no shifter.
        let s = Settings {
            shifter_first_gear_button: 2,
            ..Default::default()
        };
        assert_eq!(generic(&s), None);
    }

    #[test]
    fn separate_pedals_and_per_pedal_inversion() {
        // A separate pedal device: X, Y, Z, released at the low end.
        let map = Mapping::resolve(&profile::G923, &Settings::default(), true);
        assert_eq!(
            (map.throttle_axis, map.brake_axis, map.clutch_axis),
            (0, 1, Some(2))
        );
        assert_eq!(map.pedals_released_at_max, [false; 3]);
        // The steering stays on the wheel's axis.
        assert_eq!(map.steer_axis, 0);
        // Per-pedal inversion flips one pedal, on top of the all-pedals switch.
        let s = Settings {
            invert_brake: true,
            throttle_axis: 4,
            ..Default::default()
        };
        let map = Mapping::resolve(&profile::G923, &s, true);
        assert_eq!(map.pedals_released_at_max, [false, true, false]);
        assert_eq!(map.throttle_axis, 4);
        let s = Settings {
            invert_pedals: true,
            invert_clutch: true,
            ..Default::default()
        };
        let map = Mapping::resolve(&profile::G923, &s, false);
        assert_eq!(map.pedals_released_at_max, [false, false, true]);
    }

    #[test]
    fn vr_cabin_lock_overrides_steer_range_only_when_vr_and_setting_active() {
        let mut s = Settings::default();
        assert_eq!(effective_steer_range_deg(&s, false, false), 540.0);
        assert_eq!(effective_steer_range_deg(&s, true, false), 540.0);

        s.vr_match_cabin_lock = true;
        assert_eq!(effective_steer_range_deg(&s, false, false), 540.0);
        assert_eq!(
            effective_steer_range_deg(&s, true, false),
            steering::CABIN_LOCK_DEG
        );
        // Motorcycles keep the configured steering range.
        assert_eq!(effective_steer_range_deg(&s, true, true), 540.0);

        // When active on a car, steer_command uses the cabin cubic rather than steer_curve
        // (even if a user has steer.curve > 1 saved).
        s.steer_curve = 1.9;
        let range = steering::CABIN_LOCK_DEG / 900.0;
        let one_deg_wheel = 1.0 / 450.0;
        assert_eq!(
            steer_command(one_deg_wheel, range, &s, true, false),
            steering::steer_command(one_deg_wheel, range, 1.9, true)
        );

        s.vr_enabled = false;
        assert_eq!(effective_steer_range_deg(&s, true, false), 540.0);
    }
}
