//! The wheel's mapping each tick: its profile (`dryverpunk_core::profile`) with the settings'
//! overrides, the pedals' values, and the steering range and
//! command, which change with CyberpunkVR Port's cabin lock.

use dryverpunk_core::input::{AXIS_MAX, Gear, State};
use dryverpunk_core::pad;
use dryverpunk_core::profile::{Shifter, WheelProfile};
use dryverpunk_logic::steering::{CabinWheel, DirectSteering};

use crate::input::bind::{
    self, Accepts, Axis, Bind, DeviceId, Input, Inputs, ShifterBind, Source, Trigger, WORDS,
};
use crate::settings::Settings;

/// The pad buttons of the Game actions rows (`pad.*`), in the order of [`Mapping::pad`].
pub const PAD_ROWS: [u16; 14] = [
    pad::A,
    pad::B,
    pad::X,
    pad::Y,
    pad::RIGHT_SHOULDER,
    pad::LEFT_SHOULDER,
    pad::LEFT_THUMB,
    pad::RIGHT_THUMB,
    pad::START,
    pad::BACK,
    pad::DPAD_LEFT,
    pad::DPAD_RIGHT,
    pad::DPAD_UP,
    pad::DPAD_DOWN,
];

/// The Vehicle binds' actions (`vehicle.*`), in the order of [`Mapping::vehicle`]: the names
/// `DryverpunkVehicle_Act` takes (`redscript/dryverpunk/vehicle_actions.reds`).
pub const VEHICLE_ACTIONS: [&str; 26] = [
    "engine",
    "horn",
    "headlights",
    "high_beams",
    "blinker_left",
    "blinker_right",
    "hazards",
    "interior_light",
    "utility_light",
    "radio",
    "radio_next",
    "radio_volume_up",
    "radio_volume_down",
    "flash",
    "door",
    "doors",
    "window",
    "windows",
    "hood",
    "trunk",
    "spoiler",
    "crystal_dome",
    "crystal_coat",
    "crystal_coat_toggle",
    "police_lights",
    "siren",
];

/// The profile's input for a pad button: the wheel's POV direction for the D-pad, else the
/// first wheel button its table (`WheelProfile::pad_buttons`) passes to it (the others count
/// too, through [`Mapping::pad_inputs`]).
fn profile_pad(p: &WheelProfile, bit: u16) -> Bind {
    const DPAD: u16 = pad::DPAD_UP | pad::DPAD_DOWN | pad::DPAD_LEFT | pad::DPAD_RIGHT;
    if bit & DPAD != 0 {
        return Bind::Button(Source::Primary, Input::Pov(bit));
    }
    p.pad_buttons
        .iter()
        .find(|&&(_, b)| b == bit)
        .map_or(Bind::Unset, |&(n, _)| {
            Bind::Button(Source::Primary, Input::Button(n))
        })
}

/// Smallest `wheel.rotation_deg` taken as an override; below it the profile's rotation is used.
const MIN_ROTATION_DEG: f32 = 90.0;

/// The wheel's mapping this tick: its profile (`dryverpunk_core::profile`) with the settings'
/// binds, each read from the wheel or another device.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mapping {
    pub profile: &'static str,
    /// The profile was measured on the device (`WheelProfile::verified`).
    pub verified: bool,
    pub rotation_deg: f32,
    /// Always on the wheel, which the force feedback turns.
    pub steer: Axis,
    pub throttle: Axis,
    pub brake: Axis,
    pub clutch: Option<Axis>,
    /// The clutch pedal brakes too and isn't a clutch (`wheel.clutch_as_brake`).
    pub clutch_as_brake: bool,
    pub force_sign: f32,
    /// Minimum force (`ffb::shape`): the profile's, or `wheel.min_force` while
    /// `wheel.custom_min_force` is on.
    pub min_force: f32,
    /// The profile's soft-lock ramp, degrees.
    pub soft_lock_ramp_deg: f32,
    /// The H-shifter, on the device its gates are read from.
    pub shifter: Option<(Source, Shifter)>,
    pub handbrake: Trigger,
    /// The external handbrake lever (`handbrake.lever`), or a known lever's axis while that's
    /// unset ([`Mapping::known_lever`]).
    pub lever: Bind,
    /// The known lever's travel the handbrake comes on at, in place of `handbrake.on_at`.
    pub lever_on_at: Option<f32>,
    /// The H-shifter handbrake gate: unset unless it's one of the shifter's gates.
    pub gate: Bind,
    pub upshift: Trigger,
    pub downshift: Trigger,
    /// A sequential shifter, shifting like the paddles (`controls.seq_up`, `controls.seq_down`).
    pub seq_up: Trigger,
    pub seq_down: Trigger,
    pub ffb_toggle: Trigger,
    pub gearbox_toggle: Trigger,
    pub hud_toggle: Trigger,
    pub strict_clutch_toggle: Trigger,
    /// Starts the engine, and held, switches it off (manual gearbox, `controls.engine_start`).
    pub engine_start: Trigger,
    /// Cruise control's one button, and its speed.
    pub cruise: Trigger,
    pub cruise_faster: Trigger,
    pub cruise_slower: Trigger,
    pub record: Trigger,
    pub mark: Trigger,
    /// The modifier (`controls.modifier`): while it's held, inputs with `Mod +` triggers act in
    /// its layer (`input/gesture.rs`).
    pub modifier: Bind,
    /// The Game actions binds, each with the pad button it presses ([`PAD_ROWS`]).
    pub pad: [(Trigger, u16); 14],
    /// The profile's wheel button to pad button table (`WheelProfile::pad_buttons`): a row at
    /// Profile also takes every other wheel button the table gives its pad button (the
    /// G923's Xbox button as RB).
    pad_table: &'static [(usize, u16)],
    /// The pad buttons whose Game actions row is at Profile.
    pad_profile: u16,
    /// The Vehicle binds, in the order of [`VEHICLE_ACTIONS`].
    pub vehicle: [Trigger; VEHICLE_ACTIONS.len()],
    /// Wheel position (fraction of the half rotation, each way) for the car's full lock:
    /// `steer.range_deg` over the rotation (540 / 900 = 0.6, ±270°). Also the soft-lock wall
    /// while `general.enabled` injects the wheel.
    pub steer_range: f32,
}

/// A button bind's device and button.
fn button(b: Bind) -> Option<(Source, usize)> {
    match b {
        Bind::Button(source, Input::Button(n)) => Some((source, n)),
        _ => None,
    }
}

impl Mapping {
    /// `wheel`: the open wheel's IDs, so a bind naming them reads the wheel.
    pub fn resolve(p: &'static WheelProfile, s: &Settings, wheel: Option<DeviceId>) -> Self {
        // A bind its row wouldn't take (typed by hand) is the default.
        let parse = |text: &str, accepts: Accepts| {
            let b = Bind::parse(text, &WORDS);
            if b.fits(accepts) { b } else { Bind::Default }
        };
        let trigger = |text: &str| {
            let t = Trigger::parse(text, &WORDS);
            if t.fits(bind::accepts::ACTION) {
                t
            } else {
                Trigger::press(Bind::Default)
            }
        };
        let action = |text: &str, profile: Option<usize>| trigger(text).resolve(profile, wheel);
        let device_bind = |text: &str, accepts: Accepts| parse(text, accepts).resolve(None, wheel);
        let on_wheel = |index: usize, released_at_max: bool| Axis {
            source: Source::Primary,
            index,
            positive: !released_at_max,
        };
        let pedal = |text: &str, profile: Axis| {
            parse(text, bind::accepts::PEDAL)
                .resolve_axis(Some(profile), wheel)
                .unwrap_or(profile)
        };
        // Below `MIN_ROTATION_DEG` is "use the profile": a slider dragged back to "0" can
        // stop at 0.3, which would otherwise be a 0.3° wheel.
        let rotation_deg = if s.wheel_rotation_deg >= MIN_ROTATION_DEG {
            s.wheel_rotation_deg
        } else {
            p.rotation_deg
        };
        let flip = if s.invert_force { -1.0 } else { 1.0 };
        let released = p.pedals_released_at_max;
        let steer_profile = on_wheel(p.steer_axis, false);
        let steer = parse(&s.bind_steer, bind::accepts::AXIS)
            .resolve_axis(Some(steer_profile), wheel)
            .filter(|a| a.source == Source::Primary)
            .unwrap_or(steer_profile);
        let clutch_profile = p.clutch_axis.map(|a| on_wheel(a, released));
        let clutch = match parse(&s.bind_clutch, bind::accepts::PEDAL) {
            Bind::Unset => None,
            b => b.resolve_axis(clutch_profile, wheel),
        };
        let shifter = shifter(
            p.shifter,
            button(device_bind(&s.bind_shifter_reverse, bind::accepts::SHIFTER)),
            button(device_bind(
                &s.bind_shifter_first_gear,
                bind::accepts::SHIFTER,
            )),
            s.shifter_n_forward_gears as u8,
        );
        Mapping {
            profile: p.name,
            verified: p.verified,
            rotation_deg,
            steer,
            throttle: pedal(&s.bind_throttle, on_wheel(p.throttle_axis, released)),
            brake: pedal(&s.bind_brake, on_wheel(p.brake_axis, released)),
            clutch,
            clutch_as_brake: s.clutch_as_brake,
            force_sign: p.force_sign * flip,
            min_force: if s.wheel_custom_min_force {
                s.wheel_min_force
            } else {
                p.min_force
            },
            soft_lock_ramp_deg: p.soft_lock_ramp_deg,
            shifter,
            handbrake: action(&s.bind_handbrake, p.handbrake_button),
            lever: device_bind(&s.bind_handbrake_lever, bind::accepts::LEVER),
            lever_on_at: None,
            gate: device_bind(&s.handbrake_gate, bind::accepts::HANDBRAKE_GATE).on_shifter(shifter),
            upshift: action(&s.bind_upshift, p.upshift_button),
            downshift: action(&s.bind_downshift, p.downshift_button),
            seq_up: action(&s.bind_seq_up, None),
            seq_down: action(&s.bind_seq_down, None),
            ffb_toggle: action(&s.bind_ffb_toggle, None),
            gearbox_toggle: action(&s.bind_gearbox_toggle, None),
            cruise: action(&s.bind_cruise, None),
            cruise_faster: action(&s.bind_cruise_faster, None),
            cruise_slower: action(&s.bind_cruise_slower, None),
            record: action(&s.bind_record, None),
            mark: action(&s.bind_mark, None),
            hud_toggle: action(&s.bind_hud_toggle, None),
            strict_clutch_toggle: action(&s.bind_strict_clutch_toggle, None),
            engine_start: action(&s.bind_engine_start, p.engine_start_button),
            modifier: device_bind(&s.bind_modifier, bind::accepts::MODIFIER),
            vehicle: [
                &s.bind_vehicle_engine,
                &s.bind_vehicle_horn,
                &s.bind_vehicle_headlights,
                &s.bind_vehicle_high_beams,
                &s.bind_vehicle_blinker_left,
                &s.bind_vehicle_blinker_right,
                &s.bind_vehicle_hazards,
                &s.bind_vehicle_interior_light,
                &s.bind_vehicle_utility_light,
                &s.bind_vehicle_radio,
                &s.bind_vehicle_radio_next,
                &s.bind_vehicle_radio_volume_up,
                &s.bind_vehicle_radio_volume_down,
                &s.bind_vehicle_flash,
                &s.bind_vehicle_door,
                &s.bind_vehicle_doors,
                &s.bind_vehicle_window,
                &s.bind_vehicle_windows,
                &s.bind_vehicle_hood,
                &s.bind_vehicle_trunk,
                &s.bind_vehicle_spoiler,
                &s.bind_vehicle_crystal_dome,
                &s.bind_vehicle_crystal_coat,
                &s.bind_vehicle_crystal_coat_toggle,
                &s.bind_vehicle_police_lights,
                &s.bind_vehicle_siren,
            ]
            .map(|text| action(text, None)),
            pad: {
                let rows = [
                    &s.bind_pad_a,
                    &s.bind_pad_b,
                    &s.bind_pad_x,
                    &s.bind_pad_y,
                    &s.bind_pad_rb,
                    &s.bind_pad_lb,
                    &s.bind_pad_ls,
                    &s.bind_pad_rs,
                    &s.bind_pad_menu,
                    &s.bind_pad_view,
                    &s.bind_pad_dpad_left,
                    &s.bind_pad_dpad_right,
                    &s.bind_pad_dpad_up,
                    &s.bind_pad_dpad_down,
                ];
                std::array::from_fn(|i| {
                    let bit = PAD_ROWS[i];
                    let t = trigger(rows[i]);
                    let t = match t.input {
                        Bind::Default => Trigger {
                            input: profile_pad(p, bit),
                            ..t
                        },
                        _ => t.resolve(None, wheel),
                    };
                    (t, bit)
                })
            },
            pad_table: p.pad_buttons,
            pad_profile: PAD_ROWS
                .iter()
                .zip([
                    &s.bind_pad_a,
                    &s.bind_pad_b,
                    &s.bind_pad_x,
                    &s.bind_pad_y,
                    &s.bind_pad_rb,
                    &s.bind_pad_lb,
                    &s.bind_pad_ls,
                    &s.bind_pad_rs,
                    &s.bind_pad_menu,
                    &s.bind_pad_view,
                    &s.bind_pad_dpad_left,
                    &s.bind_pad_dpad_right,
                    &s.bind_pad_dpad_up,
                    &s.bind_pad_dpad_down,
                ])
                .filter(|(_, text)| trigger(text).input == Bind::Default)
                .fold(0, |bits, (&bit, _)| bits | bit),
            steer_range: (s.steer_range_deg / rotation_deg).clamp(0.05, 1.0),
        }
    }

    /// The wheel position, -1 (left) .. 1 (right) over the full rotation.
    pub fn steer(&self, state: &State) -> f32 {
        let raw = state.axes[self.steer.index] as f32 / AXIS_MAX as f32;
        if self.steer.positive { raw } else { -raw }
    }

    /// The H-shifter gear; `None` while its device isn't read.
    pub fn gear(&self, i: &Inputs) -> Option<Gear> {
        bind::gear(self.shifter, i)
    }

    /// The pedal axes: throttle, brake and clutch.
    pub fn pedals(&self) -> [Option<Axis>; 3] {
        [Some(self.throttle), Some(self.brake), self.clutch]
    }

    /// Per pedal (throttle, brake, clutch): released at +max, else at -max.
    pub fn pedals_released_at_max(&self) -> [bool; 3] {
        self.pedals().map(|a| a.is_some_and(|a| !a.positive))
    }

    /// A pedal is on a device of its own, not the wheel.
    pub fn separate_pedals(&self) -> bool {
        self.pedals()
            .iter()
            .flatten()
            .any(|a| a.source != Source::Primary)
    }

    /// Every trigger that presses a pad button, with that button: the Game actions binds, and
    /// for a row at Profile every wheel button the profile's table gives its pad button, acting
    /// as the row does.
    pub fn pad_inputs(&self) -> impl Iterator<Item = (Trigger, u16)> + '_ {
        let table = self
            .pad_table
            .iter()
            .filter(|&&(_, bit)| self.pad_profile & bit != 0)
            .filter_map(|&(n, bit)| {
                let row = self.pad.iter().find(|(_, b)| *b == bit)?.0;
                let input = Bind::Button(Source::Primary, Input::Button(n));
                Some((Trigger { input, ..row }, bit))
            });
        self.pad.iter().copied().chain(table)
    }

    /// Whether a bind of ours takes exactly this press, so the car shouldn't get it as a pad
    /// button too.
    pub fn takes_from_pad(&self, trigger: Trigger) -> bool {
        trigger.input != Bind::Unset
            && [
                self.ffb_toggle,
                self.gearbox_toggle,
                self.hud_toggle,
                self.strict_clutch_toggle,
                self.cruise,
                self.cruise_faster,
                self.cruise_slower,
                self.record,
                self.mark,
            ]
            .contains(&trigger)
    }

    /// The engine start bind or the game's Engine bind is set.
    pub fn has_start_input(&self) -> bool {
        let engine = VEHICLE_ACTIONS
            .iter()
            .zip(&self.vehicle)
            .find(|(action, _)| **action == "engine")
            .map(|(_, trigger)| trigger.input);
        self.engine_start.input != Bind::Unset || engine.is_some_and(|bind| bind != Bind::Unset)
    }

    /// Every action's trigger, for `input::gesture::Gestures`.
    pub fn triggers(&self) -> impl Iterator<Item = Trigger> + '_ {
        [
            self.handbrake,
            self.upshift,
            self.downshift,
            self.seq_up,
            self.seq_down,
            self.ffb_toggle,
            self.gearbox_toggle,
            self.hud_toggle,
            self.strict_clutch_toggle,
            self.engine_start,
            self.cruise,
            self.cruise_faster,
            self.cruise_slower,
            self.record,
            self.mark,
        ]
        .into_iter()
        .chain(self.vehicle)
        .chain(self.pad_inputs().map(|(t, _)| t))
    }

    /// A pad bind (a Game actions row or the handbrake) is on a key or a device other than
    /// the wheel, so controller 0 carries something with no wheel read.
    pub fn pad_off_wheel(&self) -> bool {
        self.pad
            .iter()
            .map(|(t, _)| t.input)
            .chain([self.handbrake.input, self.lever, self.gate])
            .any(|b| matches!(b, Bind::Key(_)) || b.source().is_some_and(|s| s != Source::Primary))
    }

    /// The devices the binds read besides the wheel.
    pub fn devices(&self) -> Vec<DeviceId> {
        let binds = [self.lever, self.gate, self.modifier];
        let pedals = self.pedals();
        let sources = binds
            .into_iter()
            .chain(self.triggers().map(|t| t.input))
            .filter_map(|b| b.source())
            .chain(pedals.iter().flatten().map(|a| a.source))
            .chain(self.shifter.map(|(s, _)| s));
        let mut ids = Vec::new();
        for source in sources {
            if let Source::Device(id) = source
                && !ids.contains(&id)
            {
                ids.push(id);
            }
        }
        ids
    }

    /// With the Handbrake lever bind unset, a known lever among `attached` (`profile::LEVERS`)
    /// is the lever, on its axis and at its own travel.
    pub fn known_lever(&mut self, attached: impl Iterator<Item = (u16, u16)>) {
        if self.lever != Bind::Unset {
            return;
        }
        if let Some(l) = dryverpunk_core::profile::lever_for(attached) {
            self.lever = Bind::Axis(input_binds::Axis {
                source: Source::Device(DeviceId {
                    vid: l.vid,
                    pid: l.pid,
                }),
                index: l.axis,
                positive: l.positive,
            });
            self.lever_on_at = Some(l.on_at);
        }
    }

    pub fn text(&self) -> String {
        let axis = |a: Option<Axis>| {
            a.map_or("none".to_string(), |a| {
                let at = match a.source {
                    Source::Primary => String::new(),
                    Source::Device(id) => format!(" on {id}"),
                };
                format!(
                    "{}{}{at}",
                    input_binds::AXIS_NAMES[a.index.min(7)],
                    if a.positive { '+' } else { '-' }
                )
            })
        };
        let shifter = self.shifter.map_or("none".to_string(), |(source, s)| {
            let at = match source {
                Source::Primary => String::new(),
                Source::Device(id) => format!(" on {id}"),
            };
            format!("reverse {}, 1st gear {}{at}", s.reverse, s.first_gear)
        });
        format!(
            "profile {}{}\n{:.0}° lock to lock; axes: steering {}, throttle {}, brake {}, clutch {}{}; force sign {:+}; shifter {shifter}; handbrake {}; paddles {} / {}",
            self.profile,
            if self.verified { "" } else { " (unverified)" },
            self.rotation_deg,
            axis(Some(self.steer)),
            axis(Some(self.throttle)),
            axis(Some(self.brake)),
            axis(self.clutch),
            if self.clutch_as_brake {
                " (clutch brakes)"
            } else {
                ""
            },
            self.force_sign,
            self.handbrake.text(&WORDS),
            self.upshift.text(&WORDS),
            self.downshift.text(&WORDS),
        )
    }
}

/// The shifter: the profile's, with each gate overridden on its own by the settings
/// (`None` = the profile's), on the device of the gate set. A wheel whose profile has no
/// shifter gets one from a reverse setting, with 1st gear on the next button unless that is
/// set too. `n_forward_gears` can add to the profile's, but a gate on reverse's button is
/// reverse: on a Logitech G29 that's the button after 6th.
fn shifter(
    profile: Option<Shifter>,
    reverse: Option<(Source, usize)>,
    first_gear: Option<(Source, usize)>,
    n_forward_gears: u8,
) -> Option<(Source, Shifter)> {
    let source = reverse
        .or(first_gear)
        .map_or(Source::Primary, |(source, _)| source);
    let (reverse, first_gear) = (reverse.map(|(_, b)| b), first_gear.map(|(_, b)| b));
    let mut shifter = match (profile, reverse) {
        (Some(p), _) => Shifter {
            reverse: reverse.unwrap_or(p.reverse),
            first_gear: first_gear.unwrap_or(p.first_gear),
            n_forward_gears: n_forward_gears.max(p.n_forward_gears),
        },
        (None, Some(reverse)) => Shifter {
            reverse,
            first_gear: first_gear.unwrap_or(reverse + 1),
            n_forward_gears,
        },
        (None, None) => return None,
    };
    if shifter.reverse == shifter.first_gear + usize::from(shifter.n_forward_gears) - 1 {
        shifter.n_forward_gears -= 1;
    }
    Some((source, shifter))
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
        CabinWheel::LOCK_DEG
    } else {
        s.steer_range_deg
    }
}

/// Direct steering for this tick: the cabin match when it's active ([`vr_cabin_lock_active`]),
/// else the steering curve.
pub fn direct_steering(
    range: f32,
    s: &Settings,
    vr_stereo_active: bool,
    bike: bool,
) -> DirectSteering {
    DirectSteering {
        range,
        curve: s.steer_curve,
        match_cabin: vr_cabin_lock_active(s, vr_stereo_active, bike),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dryverpunk_core::profile;

    const G923: DeviceId = DeviceId {
        vid: 0x046D,
        pid: 0xC26E,
    };
    const PEDALS: DeviceId = DeviceId {
        vid: 0x0EB7,
        pid: 0x1839,
    };

    fn pad_row(map: &Mapping, bit: u16) -> Bind {
        map.pad.iter().find(|&&(_, b)| b == bit).unwrap().0.input
    }

    #[test]
    fn the_script_knows_every_vehicle_action() {
        let script = include_str!("../../../../redscript/dryverpunk/vehicle_actions.reds");
        for action in VEHICLE_ACTIONS {
            assert!(
                script.contains(&format!("case \"{action}\":"))
                    || script.contains(&format!("Equals(action, \"{action}\")")),
                "{action} isn't handled in vehicle_actions.reds"
            );
        }
    }

    #[test]
    fn either_engine_bind_is_a_start_input() {
        let resolve = |settings: &Settings| {
            Mapping::resolve(&profile::GENERIC, settings, None).has_start_input()
        };
        assert!(!resolve(&Settings::default()));
        let key = "Key: L";
        assert!(resolve(&Settings {
            bind_engine_start: key.into(),
            ..Settings::default()
        }));
        assert!(resolve(&Settings {
            bind_vehicle_engine: key.into(),
            ..Settings::default()
        }));
    }

    #[test]
    fn game_actions_default_to_the_profile() {
        let map = Mapping::resolve(&profile::G923, &Settings::default(), Some(G923));
        let wheel = |n| Bind::Button(Source::Primary, Input::Button(n));
        assert_eq!(pad_row(&map, pad::A), wheel(0));
        assert_eq!(pad_row(&map, pad::X), wheel(2));
        assert_eq!(pad_row(&map, pad::RIGHT_SHOULDER), wheel(10));
        assert_eq!(pad_row(&map, pad::LEFT_SHOULDER), wheel(19));
        // + is RB as well as the Xbox button, and toggles nothing.
        assert!(
            map.pad_inputs()
                .any(|(t, bit)| bit == pad::RIGHT_SHOULDER && t.input == wheel(18))
        );
        assert_eq!(map.ffb_toggle.input, Bind::Unset);
        assert_eq!(map.gearbox_toggle.input, Bind::Unset);
        assert_eq!(
            pad_row(&map, pad::DPAD_LEFT),
            Bind::Button(Source::Primary, Input::Pov(pad::DPAD_LEFT))
        );
        // PlayStation layout: Circle (2) is B, Square (1) is X.
        let map = Mapping::resolve(&profile::G29, &Settings::default(), None);
        assert_eq!(pad_row(&map, pad::B), wheel(2));
        assert_eq!(pad_row(&map, pad::X), wheel(1));
        // The dial press starts the engine, so it isn't A as well.
        let map = Mapping::resolve(&profile::G923, &Settings::default(), Some(G923));
        assert!(
            !map.pad_inputs()
                .any(|(b, bit)| bit == pad::A && b.input == wheel(22))
        );
        assert!(!map.pad_off_wheel());
        // No profile buttons: only the D-pad.
        let map = Mapping::resolve(&profile::GENERIC, &Settings::default(), None);
        assert_eq!(pad_row(&map, pad::X), Bind::Unset);
    }

    #[test]
    fn a_button_bound_to_cruise_is_no_pad_button_while_driving() {
        let taken = |bind_cruise_faster: &str| {
            let s = Settings {
                bind_cruise_faster: bind_cruise_faster.into(),
                ..Settings::default()
            };
            let map = Mapping::resolve(&profile::G923, &s, Some(G923));
            map.pad_inputs()
                .filter(|&(trigger, _)| map.takes_from_pad(trigger))
                .map(|(trigger, _)| trigger.input)
                .collect::<Vec<_>>()
        };
        let plus = Bind::Button(Source::Primary, Input::Button(18));
        let text = Trigger::press(plus).text(&WORDS);
        assert_eq!(taken(&text), [plus]);
        // Held for cruise, a tap still goes to the game.
        assert_eq!(taken(&format!("Hold: {text}")), []);
        assert_eq!(taken(bind::UNSET), []);
    }

    #[test]
    fn game_actions_take_any_input() {
        let s = Settings {
            bind_pad_x: "D-input: Box (1234:5678) button 3".into(),
            bind_pad_b: "Unset (Click to bind)".into(),
            bind_pad_dpad_left: "Key: L".into(),
            ..Default::default()
        };
        let map = Mapping::resolve(&profile::G923, &s, Some(G923));
        let bx = DeviceId {
            vid: 0x1234,
            pid: 0x5678,
        };
        assert_eq!(
            pad_row(&map, pad::X),
            Bind::Button(Source::Device(bx), Input::Button(3))
        );
        assert_eq!(pad_row(&map, pad::B), Bind::Unset);
        assert_eq!(
            map.vehicle.map(|t| t.input),
            [Bind::Unset; VEHICLE_ACTIONS.len()]
        );
        // Rebound rows take only their bind, not the profile's other buttons.
        assert!(
            !map.pad_inputs()
                .any(|(b, bit)| bit == pad::X && b.input != pad_row(&map, pad::X))
        );
        assert!(map.pad_off_wheel());
        assert_eq!(pad_row(&map, pad::DPAD_LEFT), Bind::Key(0x4C));
        assert_eq!(map.devices(), vec![bx]);
    }

    #[test]
    fn triggers_keep_their_kind_and_the_modifier_its_device() {
        use input_binds::Kind;
        let s = Settings {
            bind_pad_rb: "Hold: D-input: G923 (046D:C26E) button 10".into(),
            bind_vehicle_radio_next: "D-input: G923 (046D:C26E) button 10".into(),
            bind_vehicle_horn: "Mod + Double: Key: H".into(),
            bind_modifier: "D-input: Box (1234:5678) button 0".into(),
            // A modifier with a kind isn't one.
            bind_hud_toggle: "Hold: Axis: G923 (046D:C26E) X+".into(),
            ..Default::default()
        };
        let map = Mapping::resolve(&profile::G923, &s, Some(G923));
        let wheel = |n| Bind::Button(Source::Primary, Input::Button(n));
        let rb = map
            .pad
            .iter()
            .find(|(_, b)| *b == pad::RIGHT_SHOULDER)
            .unwrap()
            .0;
        assert_eq!(
            (rb.input, rb.kind, rb.modded),
            (wheel(10), Kind::Hold, false)
        );
        assert_eq!(map.vehicle[10], Trigger::press(wheel(10)));
        assert_eq!(
            map.vehicle[1],
            Trigger {
                input: Bind::Key(0x48),
                kind: Kind::Double,
                modded: true
            }
        );
        let bx = DeviceId {
            vid: 0x1234,
            pid: 0x5678,
        };
        assert_eq!(
            map.modifier,
            Bind::Button(Source::Device(bx), Input::Button(0))
        );
        assert_eq!(map.devices(), vec![bx]);
        assert_eq!(map.hud_toggle, Trigger::press(Bind::Unset));
        // Every action is in `triggers`, the profile's table at its rows' kind.
        assert!(map.triggers().any(|t| t == map.vehicle[1]));
        assert_eq!(VEHICLE_ACTIONS[1], "horn");
        assert_eq!(VEHICLE_ACTIONS[10], "radio_next");
    }

    fn on_wheel(index: usize, positive: bool) -> Axis {
        Axis {
            source: Source::Primary,
            index,
            positive,
        }
    }

    #[test]
    fn g923_default_mapping() {
        let map = Mapping::resolve(&profile::G923, &Settings::default(), Some(G923));
        // Full lock at ±0.6 of the wheel (540° of 900°).
        assert!((map.steer_range - 0.6).abs() < 1e-6);
        assert_eq!(
            (map.steer, map.throttle, map.brake),
            (on_wheel(0, true), on_wheel(1, false), on_wheel(5, false))
        );
        assert_eq!(map.clutch, Some(on_wheel(6, false)));
        assert_eq!(map.pedals_released_at_max(), [true; 3]);
        assert!(!map.separate_pedals());
        assert_eq!(map.force_sign, -1.0);
        assert_eq!(map.min_force, 0.04);
        // A is the handbrake, and the accept button (the red dial press) starts the engine.
        assert_eq!(
            map.handbrake.input,
            Bind::Button(Source::Primary, Input::Button(0))
        );
        assert_eq!(
            map.engine_start.input,
            Bind::Button(Source::Primary, Input::Button(22))
        );
        assert_eq!(map.lever, Bind::Unset);
        assert_eq!(
            (map.seq_up.input, map.seq_down.input),
            (Bind::Unset, Bind::Unset)
        );
        assert_eq!(map.record, Trigger::press(Bind::Key(0x75)));
        assert!(map.devices().is_empty());
    }

    #[test]
    fn binds_replace_the_profile() {
        let s = Settings {
            wheel_rotation_deg: 1080.0,
            invert_force: true,
            bind_handbrake: "D-input: G923 (046D:C26E) button 3".into(),
            bind_upshift: "D-input: Moza SGP (346E:0021) button 1".into(),
            bind_throttle: "Axis: Pedals (0EB7:1839) Y+".into(),
            bind_clutch: bind::UNSET.into(),
            ..Default::default()
        };
        let map = Mapping::resolve(&profile::G923, &s, Some(G923));
        assert_eq!(map.rotation_deg, 1080.0);
        assert!((map.steer_range - 0.5).abs() < 1e-6);
        assert_eq!(map.force_sign, 1.0);
        // The wheel's own IDs read the wheel.
        assert_eq!(
            map.handbrake.input,
            Bind::Button(Source::Primary, Input::Button(3))
        );
        let sgp = DeviceId {
            vid: 0x346E,
            pid: 0x0021,
        };
        assert_eq!(
            map.upshift.input,
            Bind::Button(Source::Device(sgp), Input::Button(1))
        );
        assert_eq!(
            map.throttle,
            Axis {
                source: Source::Device(PEDALS),
                index: 1,
                positive: true
            }
        );
        assert_eq!(map.clutch, None);
        assert_eq!(map.pedals_released_at_max(), [false, true, false]);
        assert!(map.separate_pedals());
        assert_eq!(map.devices(), vec![sgp, PEDALS]);
        // A sequential shifter on its own device, next to the paddles.
        let s = Settings {
            bind_seq_up: "D-input: SGP (346E:0021) button 0".into(),
            bind_seq_down: "D-input: SGP (346E:0021) button 1".into(),
            ..Default::default()
        };
        let map = Mapping::resolve(&profile::G923, &s, Some(G923));
        assert_eq!(
            (map.seq_up.input, map.seq_down.input),
            (
                Bind::Button(Source::Device(sgp), Input::Button(0)),
                Bind::Button(Source::Device(sgp), Input::Button(1))
            )
        );
        assert_eq!(
            map.upshift.input,
            Bind::Button(Source::Primary, Input::Button(4))
        );
        assert_eq!(map.devices(), vec![sgp]);
        // The minimum force: the profile's, else the setting's while its switch is on (0
        // turns it off).
        let min_force = |custom: Option<f32>, p: &'static WheelProfile| {
            let s = Settings {
                wheel_custom_min_force: custom.is_some(),
                wheel_min_force: custom.unwrap_or(0.06),
                ..Default::default()
            };
            Mapping::resolve(p, &s, None).min_force
        };
        assert_eq!(min_force(None, &profile::G923), 0.04);
        assert_eq!(min_force(None, &profile::MOZA), 0.0);
        assert_eq!(min_force(None, &profile::GENERIC), 0.0);
        assert_eq!(min_force(Some(0.0), &profile::G923), 0.0);
        assert_eq!(min_force(Some(0.06), &profile::MOZA), 0.06);
        // The soft-lock ramp comes from the profile: steep on the Logitech gear drives.
        let ramp = |p: &'static WheelProfile| {
            Mapping::resolve(p, &Settings::default(), None).soft_lock_ramp_deg
        };
        assert_eq!(ramp(&profile::G923), 10.0);
        assert_eq!(ramp(&profile::MOZA), 20.0);
        assert_eq!(ramp(&profile::GENERIC), 20.0);
        // A slider left just above 0 still means the profile.
        let near_zero = Settings {
            wheel_rotation_deg: 0.4,
            ..Default::default()
        };
        assert_eq!(
            Mapping::resolve(&profile::G923, &near_zero, None).rotation_deg,
            900.0
        );
    }

    #[test]
    fn the_steering_stays_on_the_wheel() {
        let s = Settings {
            bind_steer: "Axis: Pedals (0EB7:1839) X+".into(),
            ..Default::default()
        };
        let map = Mapping::resolve(&profile::G923, &s, Some(G923));
        assert_eq!(map.steer, on_wheel(0, true));
        let s = Settings {
            bind_steer: "Axis: G923 (046D:C26E) Rz-".into(),
            ..Default::default()
        };
        let map = Mapping::resolve(&profile::G923, &s, Some(G923));
        assert_eq!(map.steer, on_wheel(5, false));
        let mut state = State {
            axes: [0; 8],
            pov: u32::MAX,
            buttons: [false; 128],
        };
        state.axes[5] = AXIS_MAX;
        assert_eq!(map.steer(&state), -1.0);
    }

    #[test]
    fn shifter_gates_override_one_at_a_time() {
        let g923 = |s: &Settings| Mapping::resolve(&profile::G923, s, Some(G923)).shifter;
        let at = |source, reverse, first_gear| {
            Some((
                source,
                Shifter {
                    reverse,
                    first_gear,
                    n_forward_gears: 6,
                },
            ))
        };
        let wheel_button = |b: usize| format!("D-input: G923 (046D:C26E) button {b}");
        assert_eq!(g923(&Settings::default()), at(Source::Primary, 11, 12));
        // Reverse moved, gears stay: the G29 layout on a G923 profile.
        let s = Settings {
            bind_shifter_reverse: wheel_button(18),
            ..Default::default()
        };
        assert_eq!(g923(&s), at(Source::Primary, 18, 12));
        let s = Settings {
            bind_shifter_first_gear: wheel_button(20),
            ..Default::default()
        };
        assert_eq!(g923(&s), at(Source::Primary, 11, 20));
        // A shifter on its own device.
        let th8 = DeviceId {
            vid: 0x044F,
            pid: 0xB668,
        };
        let s = Settings {
            bind_shifter_reverse: "D-input: TH8A (044F:B668) button 6".into(),
            bind_shifter_first_gear: "D-input: TH8A (044F:B668) button 0".into(),
            ..Default::default()
        };
        assert_eq!(g923(&s), at(Source::Device(th8), 6, 0));
        // No shifter in the profile: reverse alone puts the gears after it.
        let generic = |s: &Settings| Mapping::resolve(&profile::GENERIC, s, None).shifter;
        assert_eq!(generic(&Settings::default()), None);
        let s = Settings {
            bind_shifter_reverse: "D-input: TH8A (044F:B668) button 8".into(),
            ..Default::default()
        };
        assert_eq!(generic(&s), at(Source::Device(th8), 8, 9));
        // 1st gear alone, without reverse, is no shifter.
        let s = Settings {
            bind_shifter_first_gear: "D-input: TH8A (044F:B668) button 2".into(),
            ..Default::default()
        };
        assert_eq!(generic(&s), None);
    }

    #[test]
    fn a_shifter_can_have_7_gears() {
        let n_forward_gears = |profile, n, reverse: &str, first_gear: &str| {
            let s = Settings {
                shifter_n_forward_gears: n,
                bind_shifter_reverse: reverse.into(),
                bind_shifter_first_gear: first_gear.into(),
                ..Default::default()
            };
            let (_, shifter) = Mapping::resolve(profile, &s, Some(G923)).shifter.unwrap();
            shifter.n_forward_gears
        };
        let profile = Settings::default().bind_shifter_reverse;
        let th8 = |button: usize| format!("D-input: TH8A (044F:B668) button {button}");
        assert_eq!(n_forward_gears(&profile::G923, 6, &profile, &profile), 6);
        assert_eq!(n_forward_gears(&profile::G923, 7, &th8(7), &th8(0)), 7);
        assert_eq!(n_forward_gears(&profile::GENERIC, 7, &th8(7), &th8(0)), 7);
        assert_eq!(n_forward_gears(&profile::GENERIC, 6, &th8(7), &th8(0)), 6);
        // The button after 6th is reverse.
        assert_eq!(n_forward_gears(&profile::G29, 7, &profile, &profile), 6);
    }

    #[test]
    fn the_handbrake_gate_is_only_a_gate() {
        let map = |gate: &str| {
            let s = Settings {
                handbrake_gate: gate.into(),
                ..Default::default()
            };
            Mapping::resolve(&profile::G923, &s, Some(G923)).gate
        };
        assert_eq!(
            map("D-input: G923 (046D:C26E) button 15"),
            Bind::Button(Source::Primary, Input::Button(15))
        );
        assert_eq!(map("D-input: G923 (046D:C26E) button 3"), Bind::Unset);
        assert_eq!(map("Key: Space"), Bind::Unset);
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
            CabinWheel::LOCK_DEG
        );
        // Motorcycles keep the configured steering range.
        assert_eq!(effective_steer_range_deg(&s, true, true), 540.0);

        // When active on a car, the cabin match replaces the curve.
        s.steer_curve = 1.9;
        let range = CabinWheel::LOCK_DEG / 900.0;
        assert!(direct_steering(range, &s, true, false).match_cabin);
        assert!(!direct_steering(range, &s, true, true).match_cabin);

        s.vr_enabled = false;
        assert_eq!(effective_steer_range_deg(&s, true, false), 540.0);
    }
}
