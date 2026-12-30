//! The `frame` stream of a `.drvp` recording: one row per recorded game tick, with the car,
//! the inputs (raw and as the game got them) and every force feedback value.
//!
//! The struct is the schema: add a channel by adding a field here and setting it where the
//! plugin builds the frame (`crates/plugin/src/tick/mod.rs`). Readers take the channels from the
//! file, so nothing else changes.

use crate::gearbox::engine::EngineState;
use crate::gearbox::refusal::Refused;
use crate::gearbox::stall::StallCause;
use dryverpunk_core::clutch::Mode as ClutchMode;
use dryverpunk_core::ffb::{Cue, CueLevels, Gate, Waveform};
use dryverpunk_logic::car::{GEARS, gear_code};
use dryverpunk_record::drvp::{self, Ty, bits16, enumeration, q8, q16, q16_step, qs16};

use super::Sample;

/// Bits in `game_actions: u16`: the game's own input actions (names from the game's
/// `r6/config/inputContexts.xml`), reported by the redscript input listener
/// (`redscript/dryverpunk/input_actions.reds`). A bit is set while the action is held and on the
/// frame after a tap. Dryverpunk's own hotkeys are `marker` events.
pub mod game_action {
    pub const HANDBRAKE: u16 = 1 << 0;
    pub const VEHICLE_HORN: u16 = 1 << 1;
    pub const CYCLE_LIGHTS: u16 = 1 << 2;
    pub const EXIT: u16 = 1 << 3;
    pub const TOGGLE_VEH_CAMERA: u16 = 1 << 4;
    pub const VEHICLE_CAMERA_RESET: u16 = 1 << 5;
    pub const VEHICLE_INVERSE_CAMERA_TOGGLE: u16 = 1 << 6;
    pub const HOLD_AUTODRIVE: u16 = 1 << 7;
    pub const ENTER_COMBAT_MODE: u16 = 1 << 8;
    pub const VEHICLE_SIREN: u16 = 1 << 9;
    pub const VEHICLE_INSIDE_WHEEL: u16 = 1 << 10;
    /// Mask of the game actions (bits `0..=10`).
    pub const GAME_MASK: u16 = (1 << 11) - 1;

    /// The game's action names, in bit order (bit `i` is `GAME_ACTIONS[i]`).
    pub const GAME_ACTIONS: [&str; 11] = [
        "Handbrake",
        "VehicleHorn",
        "CycleLights",
        "Exit",
        "ToggleVehCamera",
        "VehicleCameraReset",
        "VehicleInverseCameraToggle",
        "HoldAutodrive",
        "EnterCombatMode",
        "VehicleSiren",
        "VehicleInsideWheel",
    ];
}

/// `XINPUT_GAMEPAD_*` bit names, in bit order.
pub const PAD_BUTTONS: [&str; 16] = [
    "DPadUp",
    "DPadDown",
    "DPadLeft",
    "DPadRight",
    "Start",
    "Back",
    "LThumb",
    "RThumb",
    "LB",
    "RB",
    "",
    "",
    "A",
    "B",
    "X",
    "Y",
];

/// DirectInput axis names, in `DIJOYSTATE2` order.
pub const AXES: [&str; 8] = ["x", "y", "z", "rx", "ry", "rz", "s0", "s1"];

const UNIT: f32 = 1.0;
/// Suspension compression steps of 0.1 mm.
const SUSPENSION_STEP: f32 = 0.0001;

fn gears() -> Ty {
    enumeration(&GEARS)
}

fn cue() -> Ty {
    enumeration(&Cue::NAMES)
}

fn gate() -> Ty {
    enumeration(&Gate::NAMES)
}

dryverpunk_record::drvp_stream! {
    /// One recorded game tick: the car, the inputs and the force feedback.
    pub struct Frame: "frame" {
        /// Driving, not paused or in a menu (only such ticks are recorded).
        active: bool = Ty::Bool, "";
        /// The game window has focus.
        window_focused: bool = Ty::Bool, "";
        /// The input capture gates were open (driving, focused, no menu or overlay, settled).
        input_captured: bool = Ty::Bool, "";
        /// The `game_*` inputs were read from the game this tick.
        game_input_valid: bool = Ty::Bool, "";
        /// The effects passed full scale before the gain (so with a gain below 1 a clipped
        /// force can read under full scale).
        ffb_clipped: bool = Ty::Bool, "";
        /// A real XInput controller 0 is connected.
        xinput_real_pad: bool = Ty::Bool, "";
        /// The external handbrake lever is past its threshold.
        ext_handbrake_active: bool = Ty::Bool, "";
        in_air: bool = Ty::Bool, "";
        /// Manual gearbox stall.
        stalled: bool = Ty::Bool, "";
        bike: bool = Ty::Bool, "";
        /// Wheel touching the ground.
        contact: [bool; 4] = Ty::Bool, "", drvp::WHEELS;
        /// Flat tire bitmask from the game.
        flat_tires: u8 = Ty::U8, "";
        /// The vibration cue playing.
        ffb_cue: u8 = cue(), "";
        /// The wave the vibration plays.
        ffb_waveform: u8 = enumeration(&Waveform::NAMES), "";
        /// What gates the force feedback.
        ffb_gate: u8 = gate(), "";
        /// Game/gearbox gear.
        gear: u8 = gears(), "";
        /// Raw H-shifter ("none" without one).
        shifter_gear: u8 = gears(), "";
        /// The manual gearbox is on.
        manual_gearbox: bool = Ty::Bool, "";
        /// Time since the last game tick started (NaN on the first).
        tick_gap_ms: f32 = Ty::F32, "ms";
        /// How long the plugin's last game tick took.
        tick_cost_ms: f32 = Ty::F32, "ms";
        /// The device thread's measured rate, the share of its time spent working, and its
        /// slowest effect write, over its last report window (about a second).
        device_rate: f32 = Ty::F32, "1/s";
        device_busy: f32 = Ty::F32, "";
        device_write_max_ms: f32 = Ty::F32, "ms";
        /// The manual gearbox wrote the gears this tick.
        gearbox_active: bool = Ty::Bool, "";
        /// The shifter's gear as the gearbox got it ("none" without a wheel).
        gearbox_shifter: u8 = gears(), "";
        /// The gearbox's decision: the gear selected, the target gear (the last real gear, N
        /// while holding) and the engaged gear (N with the clutch in, stalled or waiting for the engine);
        /// "none" when nothing was decided.
        gearbox_selected: u8 = gears(), "";
        gearbox_target: u8 = gears(), "";
        gearbox_engaged: u8 = gears(), "";
        /// The transmission's target and engaged gears as read before the write ("none" unread).
        gearbox_game_target: u8 = gears(), "";
        gearbox_game_engaged: u8 = gears(), "";
        /// The clutch counts as in (the pedal, or the automatic clutch).
        gearbox_clutch_in: bool = Ty::Bool, "";
        gearbox_auto_clutch: bool = Ty::Bool, "";
        /// Held at a standstill (target -1).
        gearbox_holding: bool = Ty::Bool, "";
        /// The stall shudder plays.
        gearbox_shudder: bool = Ty::Bool, "";
        /// The engine as the manual gearbox models it: running, stalling (the shudder, the
        /// clutch can still save it), off or cranking.
        gearbox_engine: u8 = enumeration(&EngineState::NAMES), "";
        /// Why the selected gear stays out.
        gearbox_refused: u8 = enumeration(&Refused::NAMES), "";
        /// The last forward gear engaged (0 none yet).
        gearbox_last_forward: i8 = Ty::I8, "";
        /// The gearbox's status line.
        gearbox_status: String = Ty::Str, "";
        /// The selected gear's stall speed (NaN in neutral or without a gear table).
        gearbox_stall_speed: f32 = Ty::F32, "m/s";
        /// What stalled the engine, while it isn't running ("speed": too slow for the gear).
        gearbox_stall_cause: u8 = enumeration(&StallCause::NAMES), "";
        /// Hill start assist holds the car with the brake let go.
        gearbox_hill_start: bool = Ty::Bool, "";
        /// The engine speed written into the game's gear change (NaN when none was).
        gearbox_shift_rpm: f32 = Ty::F32, "rpm";
        /// The speed written to the engine itself, as the clutch pulls it up (NaN when none was).
        gearbox_engine_rpm: f32 = Ty::F32, "rpm";
        /// The driver's throttle or cruise control's, cut or raised to match the revs (NaN without
        /// a decision).
        gearbox_throttle: f32 = Ty::F32, "";
        /// The game's own neutral brake, taken off while the car rolls free (NaN otherwise).
        gearbox_neutral_brake: f32 = Ty::F32, "m/s^2";
        /// The throttle that only revs the engine, where the game would brake with it (NaN
        /// otherwise).
        gearbox_rev_throttle: f32 = Ty::F32, "";
        /// The slipping clutch (setting `gearbox.clutch_slip`): what it does, the pedal's
        /// engagement given to it (NaN while it isn't engaging), the torque through it as a
        /// share of the engine's greatest, the engine speed on the game's gear line at the
        /// wheels' speed, the speed it pulls the engine toward, and the idle control's push as
        /// a share of the greatest torque. NaN while the gear is out.
        clutch_mode: u8 = enumeration(&ClutchMode::NAMES), "";
        clutch_share: f32 = Ty::F32, "";
        clutch_torque: f32 = Ty::F32, "";
        clutch_line_rpm: f32 = Ty::F32, "rpm";
        clutch_met_rpm: f32 = Ty::F32, "rpm";
        clutch_idle_help: f32 = Ty::F32, "";
        /// The game's own engine, read from its memory (NaN without one): the throttle and clutch
        /// it runs on, the speed it sets the driven wheels to, its torque times the gear's ratio,
        /// and the ground's reaction and the brake torque added up over the driven wheels.
        drive_throttle: f32 = Ty::F32, "";
        drive_clutch: f32 = Ty::F32, "";
        drive_wheel_rpm: f32 = Ty::F32, "rpm";
        drive_torque: f32 = Ty::F32, "Nm";
        drive_reaction: f32 = Ty::F32, "Nm";
        drive_brake: f32 = Ty::F32, "Nm";
        /// Its greatest torque, the three factors on that, its greatest speed, and the car's air
        /// drag factor.
        drive_max_torque: f32 = Ty::F32, "Nm";
        drive_torque_factors: [f32; 3] = Ty::F32, "", ["a", "b", "car"];
        drive_max_rpm: f32 = Ty::F32, "rpm";
        drive_air_drag: f32 = Ty::F32, "";
        /// The engaged gear in the game's table (NaN with none in): its listed top speed and the
        /// engine speed there, its torque multiplier, and its line.
        drive_gear_max_speed: f32 = Ty::F32, "m/s";
        drive_gear_max_rpm: f32 = Ty::F32, "rpm";
        drive_gear_torque_multiplier: f32 = Ty::F32, "";
        drive_gear_standstill_rpm: f32 = Ty::F32, "rpm";
        drive_gear_rpm_per_wheel_rpm: f32 = Ty::F32, "";
        /// The speed on the game's own dash, 1.06 to 2.06 times the true `speed` (NaN when unknown).
        dash_speed: f32 = Ty::F32, "mph";
        /// Cruise control's set speed (NaN while off).
        cruise_set_speed: f32 = Ty::F32, "m/s";
        /// The throttle it gives in place of the pedal, or the pedal's if that is more (NaN while
        /// off or in a menu).
        cruise_throttle: f32 = Ty::F32, "";
        /// The game's handbrake is held through the pad (the wheel's button or the lever).
        handbrake_held: bool = Ty::Bool, "";
        /// The upshift and downshift paddles are held, whatever they do.
        paddles: [bool; 2] = Ty::Bool, "", ["up", "down"];
        /// The game's autodrive is on (NaN while the HUD script isn't reporting).
        autodrive: f32 = q8(0.0, UNIT), "";
        /// The wheel's rotation, lock to lock.
        rotation_deg: f32 = Ty::F32, "deg";
        /// Rim degrees lock to lock that give the car's full lock (`steer.range_deg`).
        steer_range_deg: f32 = Ty::F32, "deg";
        /// The car's full lock.
        full_lock_deg: f32 = Ty::F32, "deg";
        /// While the rim follows the tires: the angle it is turned to (NaN otherwise).
        follow_deg: f32 = Ty::F32, "deg";
        /// The external handbrake lever, raw (NaN in button mode or without one).
        handbrake_lever: f32 = q16(0.0, UNIT), "";
        /// Signed forward speed.
        speed: f32 = Ty::F32, "m/s";
        rpm: f32 = Ty::F32, "rpm";
        /// Distance driven.
        distance_m: f32 = Ty::F32, "m";
        /// Local acceleration.
        accel: [f32; 3] = Ty::F32, "m/s^2", drvp::RUF;
        /// Local velocity.
        vel: [f32; 3] = Ty::F32, "m/s", drvp::RUF;
        /// Yaw rate, right positive.
        yaw_rate: f32 = Ty::F32, "rad/s";
        heading: f32 = Ty::F32, "rad";
        /// Nose up positive.
        pitch: f32 = Ty::F32, "rad";
        /// Right side down positive.
        roll: f32 = Ty::F32, "rad";
        world_pos: [f32; 3] = Ty::F32, "m", drvp::XYZ;
        /// Longitudinal `IsSkidding` threshold.
        wheel_slip: f32 = Ty::F32, "";
        body_slip: f32 = Ty::F32, "rad";
        /// Physical rim angle.
        steer_deg: f32 = Ty::F32, "deg";
        /// Front road-wheel angle.
        road_wheel_deg: f32 = Ty::F32, "deg";
        damper_force: [f32; 4] = Ty::F32, "N", drvp::WHEELS;
        /// Spring compression (0 off the ground).
        suspension: [f32; 4] = q16_step(SUSPENSION_STEP), "m", drvp::WHEELS;
        /// Surface rumble from each wheel's physics material.
        surface_rumble: [f32; 4] = q8(0.0, UNIT), "", drvp::WHEELS;
        throttle: f32 = q16(0.0, UNIT), "";
        brake: f32 = q16(0.0, UNIT), "";
        clutch: f32 = q16(0.0, UNIT), "";
        handbrake: f32 = q16(0.0, UNIT), "";
        /// Steering input, right positive.
        steer: f32 = qs16(UNIT), "";
        /// DirectInput POV hat, hundredths of a degree (65535 centered).
        wheel_pov: u16 = Ty::U16, "";
        /// Dryverpunk's injected XInput pad buttons.
        pad_buttons: u16 = bits16(&PAD_BUTTONS), "";
        /// Real XInput controller 0 buttons.
        xinput_buttons: u16 = bits16(&PAD_BUTTONS), "";
        /// Gate fade-in multiplier.
        ffb_fade: f32 = q16(0.0, UNIT), "";
        /// Winning vibration frequency.
        ffb_vibration_hz: f32 = q16_step(0.1), "Hz";
        /// Winning vibration amplitude.
        ffb_vibration: f32 = q16(0.0, UNIT), "";
        /// Final shaped wheel force.
        ffb_force: f32 = qs16(UNIT), "";
        /// The frame stage's requested force, before shaping and clipping (aligning plus extra).
        ffb_requested: f32 = Ty::F32, "";
        /// The final force without its clamps to full scale: every part after the gain and
        /// fade, as asked for (equal to `ffb_force` when nothing clips).
        ffb_unclipped: f32 = Ty::F32, "";
        /// Front slip angle estimate (NaN when not computed).
        ffb_slip_angle: f32 = Ty::F32, "deg";
        /// Front grip in use against the grip window's peak.
        ffb_grip_use: f32 = q16(0.0, UNIT), "";
        /// Rear slip angle (NaN when not computed).
        ffb_rear_slip: f32 = Ty::F32, "deg";
        /// Rear slide, signed toward counter-steer (drives the rear rumble).
        ffb_oversteer: f32 = qs16(UNIT), "";
        /// Rim speed the high-speed damper worked from, right positive.
        ffb_rim_speed: f32 = Ty::F32, "deg/s";
        ffb_aligning: f32 = qs16(UNIT), "";
        /// Counter-steer pull in a rear slide.
        ffb_counter_steer: f32 = qs16(UNIT), "";
        /// Pull toward a flat front tire or a wall.
        ffb_pull: f32 = qs16(UNIT), "";
        /// Flat tire wobble.
        ffb_wobble: f32 = qs16(UNIT), "";
        /// Suspension swell.
        ffb_heave: f32 = qs16(UNIT), "";
        /// Torque steer from the front wheels' drive.
        ffb_torque_steer: f32 = qs16(UNIT), "";
        /// Impact jolt.
        ffb_impact: f32 = qs16(UNIT), "";
        ffb_soft_lock: f32 = qs16(UNIT), "";
        /// High-speed centering pull.
        ffb_centering: f32 = qs16(UNIT), "";
        /// High-speed damper drag.
        ffb_speed_damper: f32 = qs16(UNIT), "";
        /// Firmware spring condition.
        ffb_spring: f32 = q16(0.0, UNIT), "";
        /// Firmware damper condition.
        ffb_damper: f32 = q16(0.0, UNIT), "";
        /// Firmware friction condition.
        ffb_friction: f32 = q16(0.0, UNIT), "";
        ffb_front_buzz: f32 = q16(0.0, UNIT), "";
        ffb_rear_rumble: f32 = q16(0.0, UNIT), "";
        ffb_wheelspin: f32 = q16(0.0, UNIT), "";
        ffb_thump: f32 = q16(0.0, UNIT), "";
        ffb_road: f32 = q16(0.0, UNIT), "";
        ffb_stall: f32 = q16(0.0, UNIT), "";
        ffb_engine: f32 = q16(0.0, UNIT), "";
        ffb_shift: f32 = q16(0.0, UNIT), "";
        ffb_limiter: f32 = q16(0.0, UNIT), "";
        ffb_crank: f32 = q16(0.0, UNIT), "";
        ffb_brake: f32 = q16(0.0, UNIT), "";
        ffb_lockup: f32 = q16(0.0, UNIT), "";
        ffb_grind: f32 = q16(0.0, UNIT), "";
        /// Each vibration cue's level whatever its `ffb.fx.*` switch says (the `ffb_<cue>`
        /// channels read 0 for a switched-off cue).
        ffb_raw: [f32; 13] = q16(0.0, UNIT), "", CueLevels::NAMES;
        /// What each vibration cue played after the arbitration and the fade: the playing
        /// cue's strength, zero for the others.
        ffb_played: [f32; 13] = q16(0.0, UNIT), "", CueLevels::NAMES;
        /// Each vibration cue's frequency this frame.
        ffb_hz: [f32; 13] = q16_step(0.1), "Hz", CueLevels::NAMES;
        /// Each vibration cue's wave.
        ffb_wave: [u8; 13] = enumeration(&Waveform::NAMES), "", CueLevels::NAMES;
        /// DirectInput wheel buttons: bit `i` of word `w` is button `32 w + i`.
        wheel_buttons: [u32; 4] = Ty::U32, "";
        /// DirectInput wheel raw axes.
        wheel_axes: [i16; 8] = Ty::I16, "", AXES;
        /// Real XInput controller 0 triggers.
        xinput_trigger: [u8; 2] = Ty::U8, "", ["l", "r"];
        /// Real XInput controller 0 sticks.
        xinput_stick: [i16; 4] = Ty::I16, "", ["lx", "ly", "rx", "ry"];
        /// The game's XInput controller 0 rumble (low, high frequency).
        xinput_rumble: [u16; 2] = Ty::U16, "", ["l", "r"];
        /// Separate pedals' raw axes.
        ext_pedal_axes: [i16; 3] = Ty::I16, "", ["throttle", "brake", "clutch"];
        /// The game's own `Accelerate` input (what the game got, keyboard or pad).
        game_accelerate: f32 = q16(0.0, UNIT), "";
        /// The game's own `Decelerate` input.
        game_decelerate: f32 = q16(0.0, UNIT), "";
        /// The game's own `TurnX` input, right positive.
        game_turn: f32 = qs16(UNIT), "";
        /// The game's input actions.
        game_actions: u16 = bits16(&game_action::GAME_ACTIONS), "";
    }
}

impl Frame {
    /// A frame with `sample`'s values; the caller sets the rest. Suspension reads 0 for a
    /// wheel off the ground.
    pub fn from_sample(s: &Sample) -> Self {
        let suspension = std::array::from_fn(|i| {
            if s.contact[i] && !s.in_air {
                s.suspension_compression[i]
            } else {
                0.0
            }
        });
        Self {
            active: s.active,
            in_air: s.in_air,
            stalled: s.stalled,
            bike: s.bike,
            contact: s.contact,
            flat_tires: s.flat_tires,
            ffb_cue: s.ffb_cue,
            gear: gear_code(Some(s.gear)),
            shifter_gear: 0,
            // Not in a `Sample`: unknown until the plugin fills them.
            tick_gap_ms: f32::NAN,
            tick_cost_ms: f32::NAN,
            device_rate: f32::NAN,
            device_busy: f32::NAN,
            device_write_max_ms: f32::NAN,
            gearbox_shift_rpm: f32::NAN,
            gearbox_engine_rpm: f32::NAN,
            gearbox_throttle: f32::NAN,
            gearbox_stall_speed: f32::NAN,
            gearbox_neutral_brake: f32::NAN,
            gearbox_rev_throttle: f32::NAN,
            clutch_share: f32::NAN,
            clutch_torque: f32::NAN,
            clutch_line_rpm: f32::NAN,
            clutch_met_rpm: f32::NAN,
            clutch_idle_help: f32::NAN,
            drive_throttle: f32::NAN,
            drive_clutch: f32::NAN,
            drive_wheel_rpm: f32::NAN,
            drive_torque: f32::NAN,
            drive_reaction: f32::NAN,
            drive_brake: f32::NAN,
            drive_max_torque: f32::NAN,
            drive_torque_factors: [f32::NAN; 3],
            drive_max_rpm: f32::NAN,
            drive_air_drag: f32::NAN,
            drive_gear_max_speed: f32::NAN,
            drive_gear_max_rpm: f32::NAN,
            drive_gear_torque_multiplier: f32::NAN,
            drive_gear_standstill_rpm: f32::NAN,
            drive_gear_rpm_per_wheel_rpm: f32::NAN,
            dash_speed: f32::NAN,
            cruise_set_speed: f32::NAN,
            cruise_throttle: f32::NAN,
            speed: s.speed,
            rpm: s.rpm,
            distance_m: s.distance_m,
            accel: s.accel_local,
            vel: s.vel_local,
            yaw_rate: s.yaw_rate,
            heading: s.heading,
            pitch: s.pitch,
            roll: s.roll,
            world_pos: s.world_pos,
            wheel_slip: s.wheel_slip,
            body_slip: s.body_slip,
            steer_deg: s.steer_deg,
            road_wheel_deg: s.road_wheel_deg,
            damper_force: s.damper_force,
            suspension,
            surface_rumble: s.surface_rumble,
            throttle: s.throttle,
            brake: s.brake,
            clutch: s.clutch,
            handbrake: s.handbrake,
            steer: s.steer,
            wheel_pov: 0xFFFF,
            ..Self::default()
        }
    }
}

/// Pack 128 DirectInput button booleans into four `u32` words.
pub fn pack_buttons(buttons: &[bool; 128]) -> [u32; 4] {
    let mut out = [0u32; 4];
    for (i, &held) in buttons.iter().enumerate() {
        if held {
            out[i / 32] |= 1u32 << (i % 32);
        }
    }
    out
}

/// Clamp DirectInput `i32` axes (`-32768..=32767`) into `[i16; 8]`.
pub fn pack_axes(axes: &[i32; 8]) -> [i16; 8] {
    axes.map(|v| v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dryverpunk_record::drvp::Stream;

    #[test]
    fn name_tables_cover_every_value() {
        assert_eq!(Cue::Grind as usize + 1, Cue::NAMES.len());
        assert_eq!(Gate::Paused as usize + 1, Gate::NAMES.len());
    }

    #[test]
    fn each_cue_has_its_played_level_and_frequency() {
        // The same cues as `Cue`, by name.
        let mut cues = CueLevels::NAMES.to_vec();
        cues.sort_unstable();
        let mut named = Cue::NAMES[1..].to_vec();
        named.sort_unstable();
        assert_eq!(cues, named);
        assert_eq!(
            CueLevels::CUES.map(|c| Cue::NAMES[c as usize]),
            CueLevels::NAMES
        );
        // Only the playing cue reads its level.
        let played = CueLevels::playing(Cue::Thump, 0.3).to_array();
        assert_eq!(
            played,
            [
                0.0, 0.0, 0.0, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0
            ]
        );
        assert_eq!(CueLevels::playing(Cue::None, 0.3).to_array(), [0.0; 13]);
        let s = Frame::schema();
        for cue in CueLevels::NAMES {
            for prefix in ["ffb_played_", "ffb_hz_", "ffb_wave_"] {
                let name = format!("{prefix}{cue}");
                assert!(s.channels.iter().any(|c| c.name == name), "{name}");
            }
        }
    }

    #[test]
    fn schema_names_are_unique_and_rows_are_compact() {
        let s = Frame::schema();
        let mut names: Vec<_> = s.channels.iter().map(|c| c.name.as_str()).collect();
        let n = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), n, "duplicate channel names");
        // Rows are compressed on disk; this only catches a runaway channel.
        assert!(s.row_len() <= 576, "{} bytes", s.row_len());
    }

    #[test]
    fn from_sample_zeroes_suspension_off_the_ground() {
        let f = Frame::from_sample(&Sample {
            contact: [true, false, true, true],
            suspension_compression: [0.1, 0.2, 0.3, 0.4],
            gear: 300,
            ..Sample::default()
        });
        assert_eq!(f.suspension, [0.1, 0.0, 0.3, 0.4]);
        assert_eq!(GEARS[usize::from(f.gear)], "16");
        assert_eq!(GEARS[usize::from(gear_code(Some(-1)))], "N");
        assert_eq!(GEARS[usize::from(gear_code(Some(0)))], "R");
        assert_eq!(GEARS[usize::from(gear_code(None))], "none");
        assert_eq!(f.wheel_pov, 0xFFFF);
    }

    #[test]
    fn pack_buttons_by_word() {
        let mut b = [false; 128];
        b[11] = true;
        b[70] = true;
        assert_eq!(pack_buttons(&b), [1 << 11, 0, 1 << 6, 0]);
        assert_eq!(
            pack_axes(&[-40000, 40000, 0, 0, 0, 0, 0, 1])[..2],
            [-32768, 32767]
        );
    }
}
