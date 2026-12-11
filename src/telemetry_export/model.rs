//! The `ffb_model` stream: what the FFB model's frame stage worked from each recorded frame
//! (its [`Conditions`]), the target it handed the device stage ([`Target`]), and the outputs
//! the `frame` stream doesn't carry. With the settings in the metadata and `setting` events,
//! enough to run a recording back through the model.

use crate::drvp::{self, Ty, bits32, enumeration};
use crate::ffb::{Category, Conditions, Cue, Output, Target, Waveform};

const NAN: f32 = f32::NAN;

crate::drvp_stream! {
    /// The FFB model's inputs, device-stage target and remaining outputs, one row with each
    /// `frame` row.
    pub struct Model: "ffb_model" {
        /// The categories switched on.
        enabled: u32 = bits32(&Category::NAMES), "";
        /// Master gain (`ffb.gain`).
        gain: f32 = Ty::F32, "";
        /// Minimum force (`ffb.min_force`).
        min_force: f32 = Ty::F32, "";
        /// The wheel's lock-to-lock rotation.
        rotation_deg: f32 = Ty::F32, "deg";
        driving: bool = Ty::Bool, "";
        /// A hub menu, slowed time or photo mode.
        paused: bool = Ty::Bool, "";
        /// The game's player-vehicle update counter (the watchdog's input).
        player_updates: u32 = Ty::U32, "";
        /// Forward speed.
        speed: f32 = Ty::F32, "m/s";
        /// Soft-lock wall, ± of the half rotation (NaN for none).
        lock: f32 = Ty::F32, "";
        /// Throttle pedal the wheelspin cue reads.
        throttle: f32 = Ty::F32, "";
        /// Brake pedal the brake buzz reads.
        brake: f32 = Ty::F32, "";
        /// The wheel-data effects' strengths (`ffb.*_feel`).
        feel: [f32; 10] = Ty::F32, "", [
            "brake", "load", "heave", "flat", "grind",
            "road", "texture", "counter", "torque_steer", "water",
        ];
        /// Front road-wheel angle, right positive (NaN when unknown).
        road_wheel_deg: f32 = Ty::F32, "deg";
        flat_tires: u8 = Ty::U8, "";
        /// Autodrive: the rim position the wheel is turned to (NaN otherwise).
        follow: f32 = Ty::F32, "";
        /// The front wheels' surface names.
        surface: [String; 2] = Ty::Str, "", ["fl", "fr"];
        stalled: bool = Ty::Bool, "";
        stall_shudder: bool = Ty::Bool, "";
        /// The car is in water.
        in_water: bool = Ty::Bool, "";
        /// The gear the model sees (-1 neutral, 0 reverse; -2 unknown).
        gear: i8 = Ty::I8, "";
        /// RPM as a fraction of idle..max (NaN when unknown).
        rpm_fraction: f32 = Ty::F32, "";
        engine_buzz: f32 = Ty::F32, "";
        shift_kick: f32 = Ty::F32, "";
        centering: f32 = Ty::F32, "";
        centering_damper: f32 = Ty::F32, "";
        /// Grip window: front slip angles where the steering starts to go light and is lightest.
        tire_window: [f32; 2] = Ty::F32, "deg", ["peak", "fade"];
        /// Steering weight for the car's mass.
        mass_weight: f32 = Ty::F32, "";
        /// The car's motion was read (the `motion_*` channels are NaN otherwise).
        motion: bool = Ty::Bool, "";
        motion_v: [f32; 2] = Ty::F32, "m/s", ["x", "y"];
        motion_heading: f32 = Ty::F32, "rad";
        motion_pitch: f32 = Ty::F32, "rad";
        motion_roll: f32 = Ty::F32, "rad";
        motion_world_velocity: [f32; 3] = Ty::F32, "m/s", drvp::XYZ;
        motion_forward: [f32; 2] = Ty::F32, "", ["x", "y"];
        /// The car's axes, row by row.
        motion_axes: [f32; 9] = Ty::F32, "", ["0x", "0y", "0z", "1x", "1y", "1z", "2x", "2y", "2z"];
        motion_in_air: bool = Ty::Bool, "";
        motion_wheel_slip: f32 = Ty::F32, "";
        motion_collision_force: [f32; 3] = Ty::F32, "", drvp::XYZ;
        /// The engine's chassis state was read (the `chassis_*` channels are NaN otherwise).
        chassis: bool = Ty::Bool, "";
        /// Counter-clockwise from above.
        chassis_yaw_rate: f32 = Ty::F32, "rad/s";
        /// Front wheels' steering angles, left positive.
        chassis_steer_deg: [f32; 2] = Ty::F32, "deg", ["fl", "fr"];
        chassis_contact: [bool; 4] = Ty::Bool, "", drvp::WHEELS;
        chassis_damper_force: [f32; 4] = Ty::F32, "N", drvp::WHEELS;
        /// Ground speed at each contact patch, along and across the wheel.
        chassis_ground_speed: [f32; 8] = Ty::F32, "m/s", [
            "fl_along", "fl_across", "fr_along", "fr_across",
            "rl_along", "rl_across", "rr_along", "rr_across",
        ];
        chassis_load: [f32; 4] = Ty::F32, "N", drvp::WHEELS;
        /// Each wheel's angular velocity.
        chassis_wheel_speed: [f32; 4] = Ty::F32, "rad/s", drvp::WHEELS;
        /// The rigid body's world velocity, z up.
        chassis_velocity: [f32; 3] = Ty::F32, "m/s", drvp::XYZ;
        chassis_spring_compression: [f32; 4] = Ty::F32, "m", drvp::WHEELS;
        chassis_suspension_travel: [f32; 4] = Ty::F32, "m", drvp::WHEELS;
        chassis_tire_radius: [f32; 4] = Ty::F32, "m", drvp::WHEELS;
        chassis_position: [f32; 3] = Ty::F32, "m", drvp::XYZ;
        /// Center of mass to the front and rear axle (NaN until known).
        chassis_axles: [f32; 2] = Ty::F32, "m", ["front", "rear"];
        chassis_two_wheels: bool = Ty::Bool, "";
        chassis_mass: f32 = Ty::F32, "kg";
        /// Device-stage target: the requested force.
        target_requested: f32 = Ty::F32, "";
        /// Device-stage target: high-speed centering pull at saturation.
        target_center: f32 = Ty::F32, "";
        /// Device-stage target: high-speed damper, force per rim deg/s.
        target_damping: f32 = Ty::F32, "";
        /// Device-stage target: impact jolt.
        target_impact: f32 = Ty::F32, "";
        /// Device-stage target: the vibration before the fade, its frequency, cue and wave.
        target_vibration: f32 = Ty::F32, "";
        target_vibration_hz: f32 = Ty::F32, "Hz";
        target_cue: u8 = enumeration(&Cue::NAMES), "";
        target_waveform: u8 = enumeration(&Waveform::NAMES), "";
        /// Device-stage target: condition strengths before the fade.
        target_spring: f32 = Ty::F32, "";
        target_damper: f32 = Ty::F32, "";
        target_friction: f32 = Ty::F32, "";
        /// Road texture cue strength, of its own full scale.
        out_road: f32 = Ty::F32, "";
        /// Impact thump strength.
        out_thump: f32 = Ty::F32, "";
        /// How much of the game's wheel slip counts as wheelspin.
        out_wheelspin: f32 = Ty::F32, "";
        /// The model's yaw rate, right positive.
        out_yaw_rate: f32 = Ty::F32, "deg/s";
        /// Engine buzz, shift kick and limiter as playing (0 while the gate is closed).
        out_engine: f32 = Ty::F32, "";
        out_shift: f32 = Ty::F32, "";
        out_limiter: f32 = Ty::F32, "";
        out_in_air: bool = Ty::Bool, "";
        /// Steering weight left by the front tires' grip (1 = full).
        out_tire_weight: f32 = Ty::F32, "";
        /// Steering weight factor from the front load.
        out_load_factor: f32 = Ty::F32, "";
        /// Road texture by surface, after its setting.
        out_texture: f32 = Ty::F32, "";
        /// The wheels could be read for the wheel-data effects.
        out_tires_usable: bool = Ty::Bool, "";
    }
}

impl Model {
    pub fn new(c: &Conditions, t: &Target, out: &Output) -> Self {
        let opt = |v: Option<f32>| v.unwrap_or(NAN);
        let m = c.motion.as_ref();
        let ch = c.chassis.as_ref();
        let m3 = |f: fn(&crate::car::Motion) -> [f32; 3]| m.map_or([NAN; 3], f);
        let c4 = |f: fn(&crate::car::Chassis) -> [f32; 4]| ch.map_or([NAN; 4], f);
        Model {
            enabled: c.enabled,
            gain: c.gain,
            min_force: c.min_force,
            rotation_deg: c.rotation_deg,
            driving: c.driving,
            paused: c.paused,
            player_updates: c.player_updates,
            speed: c.speed,
            lock: opt(c.lock),
            throttle: c.throttle,
            brake: c.brake,
            feel: [
                c.feel.brake,
                c.feel.load,
                c.feel.heave,
                c.feel.flat,
                c.feel.grind,
                c.feel.road,
                c.feel.texture,
                c.feel.counter,
                c.feel.torque_steer,
                c.feel.water,
            ],
            road_wheel_deg: opt(c.road_wheel.map(f32::to_degrees)),
            flat_tires: c.flat_tires,
            follow: opt(c.follow),
            surface: c.surfaces.clone(),
            stalled: c.stalled,
            stall_shudder: c.stall_shudder,
            in_water: c.in_water,
            gear: c.gear.map_or(-2, |g| g.clamp(-2, 127) as i8),
            rpm_fraction: opt(c.rpm_fraction),
            engine_buzz: c.engine_buzz,
            shift_kick: c.shift_kick,
            centering: c.centering,
            centering_damper: c.centering_damper,
            tire_window: [c.tire_window.0, c.tire_window.1],
            mass_weight: c.mass_weight,
            motion: m.is_some(),
            motion_v: m.map_or([NAN; 2], |m| [m.v_x, m.v_y]),
            motion_heading: m.map_or(NAN, |m| m.heading),
            motion_pitch: m.map_or(NAN, |m| m.pitch),
            motion_roll: m.map_or(NAN, |m| m.roll),
            motion_world_velocity: m3(|m| m.world_velocity),
            motion_forward: m.map_or([NAN; 2], |m| m.forward),
            motion_axes: m.map_or([NAN; 9], |m| std::array::from_fn(|i| m.axes[i / 3][i % 3])),
            motion_in_air: m.is_some_and(|m| m.in_air),
            motion_wheel_slip: m.map_or(NAN, |m| m.wheel_slip),
            motion_collision_force: m3(|m| m.collision_force),
            chassis: ch.is_some(),
            chassis_yaw_rate: ch.map_or(NAN, |c| c.yaw_rate),
            chassis_steer_deg: ch.map_or([NAN; 2], |c| c.steer_deg),
            chassis_contact: ch.map_or([false; 4], |c| c.contact),
            chassis_damper_force: c4(|c| c.damper_force),
            chassis_ground_speed: ch.map_or([NAN; 8], |c| {
                std::array::from_fn(|i| c.ground_speed[i / 2][i % 2])
            }),
            chassis_load: c4(|c| c.load),
            chassis_wheel_speed: c4(|c| c.wheel_speed),
            chassis_velocity: ch.map_or([NAN; 3], |c| c.velocity),
            chassis_spring_compression: c4(|c| c.spring_compression),
            chassis_suspension_travel: c4(|c| c.suspension_travel),
            chassis_tire_radius: c4(|c| c.tire_radius),
            chassis_position: ch.map_or([NAN; 3], |c| c.position),
            chassis_axles: ch.and_then(|c| c.axles).map_or([NAN; 2], |(f, r)| [f, r]),
            chassis_two_wheels: ch.is_some_and(|c| c.two_wheels),
            chassis_mass: ch.map_or(NAN, |c| c.mass),
            target_requested: t.requested,
            target_center: t.center,
            target_damping: t.damping,
            target_impact: t.impact,
            target_vibration: t.vibration,
            target_vibration_hz: t.vibration_hz,
            target_cue: t.cue as u8,
            target_waveform: t.cue.waveform() as u8,
            target_spring: t.spring,
            target_damper: t.damper,
            target_friction: t.friction,
            out_road: out.road,
            out_thump: out.thump,
            out_wheelspin: out.wheelspin,
            out_yaw_rate: out.yaw_rate,
            out_engine: out.engine,
            out_shift: out.shift,
            out_limiter: out.limiter,
            out_in_air: out.in_air,
            out_tire_weight: out.tire_weight,
            out_load_factor: out.tires.load_factor,
            out_texture: out.texture,
            out_tires_usable: out.tires.usable,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drvp::Stream;

    #[test]
    fn category_names_cover_every_bit() {
        assert_eq!(Category::NAMES.len(), Category::Centering as usize + 1);
        assert_eq!(Category::NAMES[Category::Centering as usize], "centering");
    }

    #[test]
    fn schema_names_are_unique() {
        let s = Model::schema();
        let mut names: Vec<_> = s.channels.iter().map(|c| c.name.as_str()).collect();
        let n = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), n);
    }
}
