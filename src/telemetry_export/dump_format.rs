//! File-only `DRVL` v2 binary record format (`240` bytes/record) for per-drive `.drvp`
//! troubleshooting captures (`debug.telemetry_dump`).
//!
//! All multi-byte values are little-endian. Constants that do not change during a drive
//! (`rpm_idle`, `rpm_max`, `gear_count`, `mass`, `tire_radius_m`, `suspension_max_travel_m`)
//! live in the one-time `DRVL` JSON header instead of repeating every frame.
//!
//! | Offset | Type | Field | Notes |
//! | --- | --- | --- | --- |
//! | `0` | `u32` | `timestamp_ms` | Monotonic ms |
//! | `4` | `u16` | `flags` | See [`flag`] |
//! | `6` | `u8` | `flat_tires` | Flat-tire bitmask |
//! | `7` | `u8` | `ffb_cue` | Winning FFB `Cue` enum value |
//! | `8` | `u8` | `ffb_gate` | `ffb::Gate` enum value |
//! | `9` | `i8` | `gear` | Game/gearbox gear (`-1`=N, `0`=R, `1..`=forward) |
//! | `10` | `i8` | `shifter_gear` | Raw H-shifter (`-2`=none, `-1`=N, `0`=R, `1..6`=forward) |
//! | `11` | `u8` | `reserved` | Zero |
//! | `12` | `f32` | `speed` | Signed forward speed, m/s |
//! | `16` | `f32` | `rpm` | Engine RPM |
//! | `20` | `f32` | `distance_m` | Cumulative distance, m |
//! | `24` | `[f32; 3]` | `accel_local` | `[right, up, forward]` m/s^2 |
//! | `36` | `[f32; 3]` | `vel_local` | `[right, up, forward]` m/s |
//! | `48` | `f32` | `yaw_rate` | rad/s, right positive |
//! | `52` | `[f32; 3]` | `orientation` | `[yaw, pitch, roll]` rad |
//! | `64` | `[f32; 3]` | `world_pos` | `[x, y, z]` m |
//! | `76` | `f32` | `wheel_slip` | Longitudinal `IsSkidding` threshold |
//! | `80` | `f32` | `body_slip` | rad |
//! | `84` | `f32` | `steer_deg` | Physical rim angle, deg |
//! | `88` | `f32` | `road_wheel_deg` | Front road-wheel angle, deg |
//! | `92` | `[f32; 4]` | `damper_force` | `[FL, FR, RL, RR]` N |
//! | `108` | `[u16; 4]` | `suspension_01mm` | `[FL, FR, RL, RR]` in 0.1 mm (`0..6.5535` m) |
//! | `116` | `[u8; 4]` | `surface_rumble` | `[FL, FR, RL, RR]` `0..255` -> `0..1` |
//! | `120` | `[u16; 4]` | `pedals` | `[throttle, brake, clutch, handbrake]` `0..65535` -> `0..1` |
//! | `128` | `i16` | `steer` | `-32767..32767` -> `-1..1` |
//! | `130` | `u16` | `wheel_pov` | DirectInput POV hat hundredths of deg (`0xFFFF` = centered) |
//! | `132` | `u16` | `pad_buttons` | Dryverpunk's injected XInput pad button mask |
//! | `134` | `u16` | `xinput_buttons` | Real XInput controller 0 physical buttons |
//! | `136` | `u16` | `ffb_active_mask` | Bitmask of all 16 `ffb::Category` effects active/triggered |
//! | `138` | `u16` | `ffb_fade` | Gate fade-in multiplier `0..65535` -> `0..1` |
//! | `140` | `u16` | `ffb_vib_hz_x10` | Winning vibration frequency in 0.1 Hz units |
//! | `142` | `u16` | `ffb_vibration` | Winning vibration amplitude `0..65535` -> `0..1` |
//! | `144` | `i16` | `ffb_force` | Final shaped wheel force `-1..1` |
//! | `146` | `i16` | `ffb_aligning` | `Category::Aligning` torque `-1..1` |
//! | `148` | `i16` | `ffb_impact` | `Category::Impact` jolt `-1..1` |
//! | `150` | `i16` | `ffb_soft_lock` | `Category::SoftLock` wall `-1..1` |
//! | `152` | `i16` | `ffb_centering` | `Category::Centering` high-speed pull `-1..1` |
//! | `154` | `i16` | `ffb_speed_damper` | `Category::Centering` high-speed damper drag `-1..1` |
//! | `156` | `u16` | `ffb_spring` | `Category::Spring` firmware condition `0..1` |
//! | `158` | `u16` | `ffb_damper` | `Category::Damper` firmware condition `0..1` |
//! | `160` | `u16` | `ffb_friction` | `Category::Friction` firmware condition `0..1` |
//! | `162` | `u16` | `ffb_front_buzz` | `Category::FrontBuzz` triggered magnitude `0..1` |
//! | `164` | `u16` | `ffb_rear_rumble` | `Category::RearRumble` triggered magnitude `0..1` |
//! | `166` | `u16` | `ffb_wheelspin` | `Category::Wheelspin` triggered magnitude `0..1` |
//! | `168` | `u16` | `ffb_thump` | `Category::Thump` triggered magnitude `0..1` |
//! | `170` | `u16` | `ffb_road` | `Category::Road` triggered magnitude `0..1` |
//! | `172` | `u16` | `ffb_stall` | `Category::Stall` triggered magnitude `0..1` |
//! | `174` | `u16` | `ffb_engine` | `Category::Engine` triggered magnitude `0..1` |
//! | `176` | `u16` | `ffb_shift` | `Category::Shift` triggered magnitude `0..1` |
//! | `178` | `u16` | `ffb_limiter` | `Category::Limiter` triggered magnitude `0..1` |
//! | `180` | `[u32; 4]` | `wheel_buttons` | DirectInput wheel raw buttons `0..127` |
//! | `196` | `[i16; 8]` | `wheel_axes` | DirectInput wheel raw axes `[X, Y, Z, Rx, Ry, Rz, S0, S1]` |
//! | `212` | `u8` | `xinput_lt` | Real XInput controller 0 left trigger `0..255` |
//! | `213` | `u8` | `xinput_rt` | Real XInput controller 0 right trigger `0..255` |
//! | `214` | `i16` | `xinput_lx` | Real XInput controller 0 left stick X |
//! | `216` | `i16` | `xinput_ly` | Real XInput controller 0 left stick Y |
//! | `218` | `i16` | `xinput_rx` | Real XInput controller 0 right stick X |
//! | `220` | `i16` | `xinput_ry` | Real XInput controller 0 right stick Y |
//! | `222` | `u16` | `xinput_rumble_l` | Game's XInput controller 0 low-frequency rumble |
//! | `224` | `u16` | `xinput_rumble_r` | Game's XInput controller 0 high-frequency rumble |
//! | `226` | `[i16; 3]` | `ext_pedal_axes` | DirectInput separate-pedals raw `[throttle, brake, clutch]` |
//! | `232` | `u16` | `game_accelerate` | Game's own `Accelerate` input `0..65535` -> `0..1` |
//! | `234` | `u16` | `game_decelerate` | Game's own `Decelerate` input `0..65535` -> `0..1` |
//! | `236` | `i16` | `game_turn` | Game's own `TurnX` input `-32767..32767` -> `-1..1` |
//! | `238` | `u16` | `game_actions` | Game input actions and Dryverpunk hotkeys, see [`game_action`] |
//!
//! The `game_*` fields are what the game itself received (keyboard or pad), read before the
//! wheel's values are written: input that an overlay (Steam, Discord, CET) keeps from the game
//! never shows up there. No keyboard state is read for the record.

use crate::ffb::{Category, CueLevels};

use super::{Sample, finite};

/// Total size of a `DRVL` v2 debug record, bytes.
pub const RECORD_LEN: usize = 240;

/// Bit flags in the `u16` at offset `4`.
pub mod flag {
    pub const ACTIVE: u16 = 1 << 0;
    pub const IN_AIR: u16 = 1 << 1;
    pub const STALLED: u16 = 1 << 2;
    pub const BIKE: u16 = 1 << 3;
    pub const CONTACT_FL: u16 = 1 << 4;
    pub const CONTACT_FR: u16 = 1 << 5;
    pub const CONTACT_RL: u16 = 1 << 6;
    pub const CONTACT_RR: u16 = 1 << 7;
    pub const WINDOW_FOCUSED: u16 = 1 << 8;
    /// The input capture gates were open (driving, focused, no menu or overlay, settled).
    pub const INPUT_CAPTURED: u16 = 1 << 9;
    pub const FFB_CLIPPED: u16 = 1 << 10;
    pub const XINPUT_REAL_PAD: u16 = 1 << 11;
    pub const EXT_HANDBRAKE_ACTIVE: u16 = 1 << 12;
    /// The `game_*` axes were read from the game this tick.
    pub const GAME_INPUT_VALID: u16 = 1 << 13;
}

/// Bits in `game_actions: u16`. Bits `0..=10` are the game's own input actions (names from
/// the game's `r6/config/inputContexts.xml`), reported by the redscript input listener
/// (`redscript/dryverpunk/input_actions.reds`); bits `13..=15` are Dryverpunk's hotkeys
/// acting. A bit is set while the action is held and on the frame after a tap.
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
    pub const DRYVERPUNK_FFB_KILL: u16 = 1 << 13;
    pub const DRYVERPUNK_GEARBOX_TOGGLE: u16 = 1 << 14;
    pub const DRYVERPUNK_RECORD: u16 = 1 << 15;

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

/// One tick's complete troubleshooting snapshot written to a `.drvp` v2 file.
#[derive(Clone, Copy, Debug)]
pub struct DumpFrame {
    pub sample: Sample,
    pub window_focused: bool,
    pub input_captured: bool,
    pub game_input_valid: bool,
    pub ffb_clipped: bool,
    pub xinput_real_pad: bool,
    pub ext_handbrake_active: bool,
    pub ffb_gate: u8,
    /// Raw H-shifter position before gearbox logic: `-2`=none, `-1`=N, `0`=R, `1..=6`=forward.
    pub shifter_gear: i8,
    pub ffb_fade: f32,
    pub ffb_force: f32,
    pub ffb_aligning: f32,
    pub ffb_impact: f32,
    pub ffb_soft_lock: f32,
    pub ffb_centering: f32,
    pub ffb_speed_damper: f32,
    pub ffb_spring: f32,
    pub ffb_damper: f32,
    pub ffb_friction: f32,
    pub ffb_vibration: f32,
    pub ffb_vibration_hz: f32,
    pub ffb_cues: CueLevels,
    pub wheel_buttons: [u32; 4],
    pub wheel_axes: [i16; 8],
    pub wheel_pov: u16,
    pub pad_buttons: u16,
    pub xinput_buttons: u16,
    pub xinput_lt: u8,
    pub xinput_rt: u8,
    pub xinput_lx: i16,
    pub xinput_ly: i16,
    pub xinput_rx: i16,
    pub xinput_ry: i16,
    pub xinput_rumble_l: u16,
    pub xinput_rumble_r: u16,
    pub ext_pedal_axes: [i16; 3],
    /// The game's own `Accelerate` input `0..1` (see the module docs).
    pub game_accelerate: f32,
    /// The game's own `Decelerate` input `0..1`.
    pub game_decelerate: f32,
    /// The game's own `TurnX` input `-1..1`, right positive.
    pub game_turn: f32,
    /// [`game_action`] bits.
    pub game_actions: u16,
}

impl Default for DumpFrame {
    fn default() -> Self {
        Self {
            sample: Sample::default(),
            window_focused: false,
            input_captured: false,
            game_input_valid: false,
            ffb_clipped: false,
            xinput_real_pad: false,
            ext_handbrake_active: false,
            ffb_gate: 0,
            shifter_gear: -2,
            ffb_fade: 0.0,
            ffb_force: 0.0,
            ffb_aligning: 0.0,
            ffb_impact: 0.0,
            ffb_soft_lock: 0.0,
            ffb_centering: 0.0,
            ffb_speed_damper: 0.0,
            ffb_spring: 0.0,
            ffb_damper: 0.0,
            ffb_friction: 0.0,
            ffb_vibration: 0.0,
            ffb_vibration_hz: 0.0,
            ffb_cues: CueLevels::default(),
            wheel_buttons: [0; 4],
            wheel_axes: [0; 8],
            wheel_pov: 0xFFFF,
            pad_buttons: 0,
            xinput_buttons: 0,
            xinput_lt: 0,
            xinput_rt: 0,
            xinput_lx: 0,
            xinput_ly: 0,
            xinput_rx: 0,
            xinput_ry: 0,
            xinput_rumble_l: 0,
            xinput_rumble_r: 0,
            ext_pedal_axes: [0; 3],
            game_accelerate: 0.0,
            game_decelerate: 0.0,
            game_turn: 0.0,
            game_actions: 0,
        }
    }
}

/// Pack 128 DirectInput button booleans into four little-endian `u32` words.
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

/// Compute the 16-bit bitmask of [`Category`] effects active/triggered on this frame.
pub fn active_ffb_mask(f: &DumpFrame) -> u16 {
    const EPS: f32 = 1e-4;
    let mut mask = 0u16;
    let mut mark = |cat: Category, active: bool| {
        if active {
            mask |= cat.bit() as u16;
        }
    };
    mark(Category::Aligning, finite(f.ffb_aligning).abs() > EPS);
    mark(Category::SoftLock, finite(f.ffb_soft_lock).abs() > EPS);
    mark(Category::Impact, finite(f.ffb_impact).abs() > EPS);
    mark(Category::Spring, finite(f.ffb_spring) > EPS);
    mark(Category::Damper, finite(f.ffb_damper) > EPS);
    mark(Category::Friction, finite(f.ffb_friction) > EPS);
    mark(Category::FrontBuzz, finite(f.ffb_cues.front_buzz) > EPS);
    mark(Category::RearRumble, finite(f.ffb_cues.rear_rumble) > EPS);
    mark(Category::Wheelspin, finite(f.ffb_cues.wheelspin) > EPS);
    mark(Category::Thump, finite(f.ffb_cues.thump) > EPS);
    mark(Category::Road, finite(f.ffb_cues.road) > EPS);
    mark(Category::Stall, finite(f.ffb_cues.stall) > EPS);
    mark(Category::Engine, finite(f.ffb_cues.engine) > EPS);
    mark(Category::Shift, finite(f.ffb_cues.shift) > EPS);
    mark(Category::Limiter, finite(f.ffb_cues.limiter) > EPS);
    mark(
        Category::Centering,
        finite(f.ffb_centering).abs() > EPS || finite(f.ffb_speed_damper).abs() > EPS,
    );
    mask
}

fn q_u8_unit(v: f32) -> u8 {
    (finite(v).clamp(0.0, 1.0) * 255.0).round() as u8
}

fn q_u16_unit(v: f32) -> u16 {
    (finite(v).clamp(0.0, 1.0) * 65535.0).round() as u16
}

fn q_i16_signed(v: f32) -> i16 {
    (finite(v).clamp(-1.0, 1.0) * 32767.0).round() as i16
}

fn q_u16_01mm(meters: f32) -> u16 {
    (finite(meters).max(0.0) * 10_000.0)
        .round()
        .clamp(0.0, f32::from(u16::MAX)) as u16
}

fn q_u16_hz_x10(hz: f32) -> u16 {
    (finite(hz).max(0.0) * 10.0)
        .round()
        .clamp(0.0, f32::from(u16::MAX)) as u16
}

fn write_u16(buf: &mut [u8], offset: usize, value: u16) {
    buf[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_i16(buf: &mut [u8], offset: usize, value: i16) {
    buf[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(buf: &mut [u8], offset: usize, value: u32) {
    buf[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write_f32(buf: &mut [u8], offset: usize, value: f32) {
    buf[offset..offset + 4].copy_from_slice(&finite(value).to_le_bytes());
}

fn write_f32x3(buf: &mut [u8], offset: usize, values: [f32; 3]) {
    for (i, v) in values.into_iter().enumerate() {
        write_f32(buf, offset + i * 4, v);
    }
}

fn write_f32x4(buf: &mut [u8], offset: usize, values: [f32; 4]) {
    for (i, v) in values.into_iter().enumerate() {
        write_f32(buf, offset + i * 4, v);
    }
}

/// Encode `frame` into a compact fixed 240-byte `DRVL` v2 record.
pub fn encode_record(f: &DumpFrame) -> [u8; RECORD_LEN] {
    let s = &f.sample;
    let mut buf = [0u8; RECORD_LEN];

    write_u32(&mut buf, 0, s.timestamp_ms);

    let mut flags = 0u16;
    if s.active {
        flags |= flag::ACTIVE;
    }
    if s.in_air {
        flags |= flag::IN_AIR;
    }
    if s.stalled {
        flags |= flag::STALLED;
    }
    if s.bike {
        flags |= flag::BIKE;
    }
    for (i, &on) in s.contact.iter().enumerate() {
        if on {
            flags |= 1u16 << (4 + i);
        }
    }
    if f.window_focused {
        flags |= flag::WINDOW_FOCUSED;
    }
    if f.input_captured {
        flags |= flag::INPUT_CAPTURED;
    }
    if f.game_input_valid {
        flags |= flag::GAME_INPUT_VALID;
    }
    if f.ffb_clipped {
        flags |= flag::FFB_CLIPPED;
    }
    if f.xinput_real_pad {
        flags |= flag::XINPUT_REAL_PAD;
    }
    if f.ext_handbrake_active {
        flags |= flag::EXT_HANDBRAKE_ACTIVE;
    }
    write_u16(&mut buf, 4, flags);

    buf[6] = s.flat_tires;
    buf[7] = s.ffb_cue;
    buf[8] = f.ffb_gate;
    buf[9] = s.gear.clamp(i32::from(i8::MIN), i32::from(i8::MAX)) as i8 as u8;
    buf[10] = f.shifter_gear as u8;
    buf[11] = 0;

    write_f32(&mut buf, 12, s.speed);
    write_f32(&mut buf, 16, s.rpm.max(0.0));
    write_f32(&mut buf, 20, finite(s.distance_m).max(0.0));
    write_f32x3(&mut buf, 24, s.accel_local);
    write_f32x3(&mut buf, 36, s.vel_local);
    write_f32(&mut buf, 48, s.yaw_rate);
    write_f32x3(&mut buf, 52, [s.heading, s.pitch, s.roll]);
    write_f32x3(&mut buf, 64, s.world_pos);
    write_f32(&mut buf, 76, finite(s.wheel_slip).max(0.0));
    write_f32(&mut buf, 80, s.body_slip);
    write_f32(&mut buf, 84, s.steer_deg);
    write_f32(&mut buf, 88, s.road_wheel_deg);
    write_f32x4(&mut buf, 92, s.damper_force);

    for (i, (&comp, &contact)) in s
        .suspension_compression
        .iter()
        .zip(s.contact.iter())
        .enumerate()
    {
        let m = if contact && !s.in_air { comp } else { 0.0 };
        write_u16(&mut buf, 108 + i * 2, q_u16_01mm(m));
    }
    for (i, &r) in s.surface_rumble.iter().enumerate() {
        buf[116 + i] = q_u8_unit(r);
    }

    write_u16(&mut buf, 120, q_u16_unit(s.throttle));
    write_u16(&mut buf, 122, q_u16_unit(s.brake));
    write_u16(&mut buf, 124, q_u16_unit(s.clutch));
    write_u16(&mut buf, 126, q_u16_unit(s.handbrake));
    write_i16(&mut buf, 128, q_i16_signed(s.steer));
    write_u16(&mut buf, 130, f.wheel_pov);
    write_u16(&mut buf, 132, f.pad_buttons);
    write_u16(&mut buf, 134, f.xinput_buttons);

    write_u16(&mut buf, 136, active_ffb_mask(f));
    write_u16(&mut buf, 138, q_u16_unit(f.ffb_fade));
    write_u16(&mut buf, 140, q_u16_hz_x10(f.ffb_vibration_hz));
    write_u16(&mut buf, 142, q_u16_unit(f.ffb_vibration));
    write_i16(&mut buf, 144, q_i16_signed(f.ffb_force));
    write_i16(&mut buf, 146, q_i16_signed(f.ffb_aligning));
    write_i16(&mut buf, 148, q_i16_signed(f.ffb_impact));
    write_i16(&mut buf, 150, q_i16_signed(f.ffb_soft_lock));
    write_i16(&mut buf, 152, q_i16_signed(f.ffb_centering));
    write_i16(&mut buf, 154, q_i16_signed(f.ffb_speed_damper));
    write_u16(&mut buf, 156, q_u16_unit(f.ffb_spring));
    write_u16(&mut buf, 158, q_u16_unit(f.ffb_damper));
    write_u16(&mut buf, 160, q_u16_unit(f.ffb_friction));
    write_u16(&mut buf, 162, q_u16_unit(f.ffb_cues.front_buzz));
    write_u16(&mut buf, 164, q_u16_unit(f.ffb_cues.rear_rumble));
    write_u16(&mut buf, 166, q_u16_unit(f.ffb_cues.wheelspin));
    write_u16(&mut buf, 168, q_u16_unit(f.ffb_cues.thump));
    write_u16(&mut buf, 170, q_u16_unit(f.ffb_cues.road));
    write_u16(&mut buf, 172, q_u16_unit(f.ffb_cues.stall));
    write_u16(&mut buf, 174, q_u16_unit(f.ffb_cues.engine));
    write_u16(&mut buf, 176, q_u16_unit(f.ffb_cues.shift));
    write_u16(&mut buf, 178, q_u16_unit(f.ffb_cues.limiter));

    for (i, &word) in f.wheel_buttons.iter().enumerate() {
        write_u32(&mut buf, 180 + i * 4, word);
    }
    for (i, &axis) in f.wheel_axes.iter().enumerate() {
        write_i16(&mut buf, 196 + i * 2, axis);
    }

    buf[212] = f.xinput_lt;
    buf[213] = f.xinput_rt;
    write_i16(&mut buf, 214, f.xinput_lx);
    write_i16(&mut buf, 216, f.xinput_ly);
    write_i16(&mut buf, 218, f.xinput_rx);
    write_i16(&mut buf, 220, f.xinput_ry);
    write_u16(&mut buf, 222, f.xinput_rumble_l);
    write_u16(&mut buf, 224, f.xinput_rumble_r);
    for (i, &axis) in f.ext_pedal_axes.iter().enumerate() {
        write_i16(&mut buf, 226 + i * 2, axis);
    }
    write_u16(&mut buf, 232, q_u16_unit(f.game_accelerate));
    write_u16(&mut buf, 234, q_u16_unit(f.game_decelerate));
    write_i16(&mut buf, 236, q_i16_signed(f.game_turn));
    write_u16(&mut buf, 238, f.game_actions);

    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_u16(buf: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes(buf[offset..offset + 2].try_into().unwrap())
    }

    fn read_i16(buf: &[u8], offset: usize) -> i16 {
        i16::from_le_bytes(buf[offset..offset + 2].try_into().unwrap())
    }

    fn read_u32(buf: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(buf[offset..offset + 4].try_into().unwrap())
    }

    fn read_f32(buf: &[u8], offset: usize) -> f32 {
        f32::from_le_bytes(buf[offset..offset + 4].try_into().unwrap())
    }

    #[test]
    fn encodes_all_channels_into_240_bytes() {
        let mut buttons = [false; 128];
        buttons[11] = true; // G923 reverse
        buttons[70] = true;
        let f = DumpFrame {
            sample: Sample {
                active: true,
                timestamp_ms: 42_000,
                speed: -6.5,
                rpm: 3100.0,
                gear: 0,
                throttle: 0.5,
                brake: 0.25,
                clutch: 0.1,
                handbrake: 1.0,
                steer: -0.5,
                steer_deg: -135.0,
                road_wheel_deg: -15.0,
                accel_local: [1.5, -0.2, -3.5],
                vel_local: [0.3, 0.0, -6.5],
                yaw_rate: -0.2,
                heading: 1.2,
                pitch: 0.05,
                roll: -0.03,
                world_pos: [10.0, -20.0, 4.0],
                body_slip: 0.08,
                wheel_slip: 1.75,
                in_air: false,
                contact: [true, true, false, true],
                damper_force: [100.0, -150.0, 0.0, 40.0],
                suspension_compression: [0.24, 0.18, 0.10, 0.30],
                surface_rumble: [0.1, 0.5, 0.0, 0.2],
                distance_m: 123.4,
                stalled: true,
                bike: false,
                flat_tires: 0b0010,
                ffb_cue: 4,
                ..Sample::default()
            },
            window_focused: true,
            input_captured: true,
            game_input_valid: true,
            ffb_clipped: true,
            xinput_real_pad: true,
            ext_handbrake_active: true,
            ffb_gate: 0,
            shifter_gear: 0,
            ffb_fade: 0.75,
            ffb_force: -0.4,
            ffb_aligning: -0.25,
            ffb_impact: 0.6,
            ffb_soft_lock: -0.1,
            ffb_centering: 0.15,
            ffb_speed_damper: -0.05,
            ffb_spring: 0.3,
            ffb_damper: 0.2,
            ffb_friction: 0.1,
            ffb_vibration: 0.35,
            ffb_vibration_hz: 18.5,
            ffb_cues: CueLevels {
                front_buzz: 0.12,
                rear_rumble: 0.2,
                wheelspin: 0.08,
                thump: 0.35,
                road: 0.06,
                stall: 0.25,
                engine: 0.03,
                shift: 0.15,
                limiter: 0.2,
            },
            wheel_buttons: pack_buttons(&buttons),
            wheel_axes: pack_axes(&[-16384, 32767, -32768, 0, 100, -200, 300, -400]),
            wheel_pov: 9000,
            pad_buttons: 0x1000,
            xinput_buttons: 0x0010,
            xinput_lt: 128,
            xinput_rt: 255,
            xinput_lx: -12000,
            xinput_ly: 8000,
            xinput_rx: 4000,
            xinput_ry: -3000,
            xinput_rumble_l: 40000,
            xinput_rumble_r: 20000,
            ext_pedal_axes: [1000, -2000, 3000],
            game_accelerate: 1.0,
            game_decelerate: 0.0,
            game_turn: -0.5,
            game_actions: game_action::HANDBRAKE | game_action::DRYVERPUNK_FFB_KILL,
        };

        let rec = encode_record(&f);
        assert_eq!(rec.len(), RECORD_LEN);
        assert_eq!(read_u32(&rec, 0), 42_000);
        let expected_flags = flag::ACTIVE
            | flag::STALLED
            | flag::CONTACT_FL
            | flag::CONTACT_FR
            | flag::CONTACT_RR
            | flag::WINDOW_FOCUSED
            | flag::INPUT_CAPTURED
            | flag::FFB_CLIPPED
            | flag::XINPUT_REAL_PAD
            | flag::EXT_HANDBRAKE_ACTIVE
            | flag::GAME_INPUT_VALID;
        assert_eq!(read_u16(&rec, 4), expected_flags);
        assert_eq!(rec[6], 0b0010);
        assert_eq!(rec[7], 4);
        assert_eq!(rec[8], 0);
        assert_eq!(rec[9] as i8, 0);
        assert_eq!(rec[10] as i8, 0);
        assert_eq!(read_f32(&rec, 12), -6.5);
        assert_eq!(read_f32(&rec, 16), 3100.0);
        assert_eq!(read_u16(&rec, 108), 2400); // 0.24 m in 0.1 mm
        assert_eq!(read_u16(&rec, 112), 0); // RL airborne -> 0
        assert_eq!(read_u16(&rec, 136), Category::ALL_ON as u16);
        assert_eq!(read_u16(&rec, 140), 185); // 18.5 Hz * 10
        assert!((f32::from(read_i16(&rec, 144)) / 32767.0 - (-0.4)).abs() < 1e-3);
        assert!((f32::from(read_i16(&rec, 148)) / 32767.0 - 0.6).abs() < 1e-3);
        assert_eq!(read_u32(&rec, 180), 1 << 11);
        assert_eq!(read_u32(&rec, 188), 1 << (70 - 64));
        assert_eq!(read_i16(&rec, 196), -16384);
        assert_eq!(rec[212], 128);
        assert_eq!(rec[213], 255);
        assert_eq!(read_u16(&rec, 222), 40000);
        assert_eq!(read_u16(&rec, 224), 20000);
        assert_eq!(read_i16(&rec, 226), 1000);
        assert_eq!(read_i16(&rec, 228), -2000);
        assert_eq!(read_i16(&rec, 230), 3000);
        assert_eq!(read_u16(&rec, 232), 65535);
        assert_eq!(read_u16(&rec, 234), 0);
        assert_eq!(read_i16(&rec, 236), -16384);
        assert_eq!(
            read_u16(&rec, 238),
            game_action::HANDBRAKE | game_action::DRYVERPUNK_FFB_KILL
        );
    }
}
