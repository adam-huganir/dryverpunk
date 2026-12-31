//! Force feedback: the effects, the safety gate and output shaping. The model is described in
//! `docs/design/ffb/model.md` and the gate in `docs/design/ffb/safety.md`.
//!
//! Two stages (`docs/design/ffb/model.md`):
//! - [`Ffb::effects`] runs each game frame and turns the car's state into a [`Target`].
//! - A [`Shaper`] runs on the device thread at the device rate, on the latest target and the
//!   rim position read that tick (`shaper.rs`, with the gate in `safety.rs`).
//!
//! Effects, one [`Category`] switch each (see the effect pages under `docs/tasks/08-ffb/`):
//! aligning torque and slip (`aligning.rs`), impacts (`impact.rs`), bumps (`bumps.rs`), road texture (`road.rs`),
//! braking (`braking.rs`), wheelspin (`wheelspin.rs`), flat tires
//! (`flat_tire.rs`),
//! the vibration cues (`vibration.rs`, played by `wave.rs`), and the base effects (`base.rs`): the wheel firmware's
//! spring, damper and friction, and the device stage's soft lock, high-speed centering and
//! damper.
//!
//! Car state comes from the engine's chassis data when readable ([`Chassis`]), otherwise from
//! estimates (heading change, commanded angle, `IsInAir`, 1.4 m axles). Tuning values are
//! constants in each module; the settings cover the master gain, the minimum force, the effect
//! strengths that players adjust and a switch per category.

mod aligning;
mod base;
mod braking;
mod bumps;
mod flat_tire;
mod impact;
mod road;
mod safety;
mod shaper;
mod surfaces;
mod types;
mod vibration;
mod wave;
mod wheelspin;

use std::time::Instant;

pub use aligning::{mass_weight, rear_slide};
pub use road::{surface_level, unknown_surfaces};
pub use safety::{Gate, GateInputs, WATCHDOG};
pub use shaper::{FADE_IN, Shaped, Shaper, shape};
pub use surfaces::{SURFACE_UNKNOWN, SURFACES};
pub use types::{Category, Conditions, Cue, CueLevels, Output, Side, Target, Waveform};

use aligning::{TireWeight, YawRate};
use braking::brake_buzz;
use bumps::Bumps;
use flat_tire::FlatTire;
use impact::Impacts;
use road::{ROAD_VIB, Road};
use vibration::{CRANK_VIB, Cues, REAR_VIB, STALL_VIB, ShiftKick};
use wheelspin::{SPIN_VIB, wheelspin};

#[cfg(any(doc, test))]
use dryverpunk_logic::car::Chassis;

/// A car on the ground at rest, with the front dampers at `front_damper`.
#[cfg(test)]
pub(crate) fn test_chassis(front_damper: [f32; 2], contact: bool) -> Chassis {
    use dryverpunk_logic::car::{PerWheel, WheelState};
    let wheel = |damper_force_n| WheelState {
        contact,
        damper_force_n,
        load_n: 3700.0,
        ..WheelState::default()
    };
    Chassis {
        wheels: PerWheel([
            wheel(front_damper[0]),
            wheel(front_damper[1]),
            wheel(0.0),
            wheel(0.0),
        ]),
        ..Chassis::default()
    }
}

/// A wheel on the ground at `speed_m_s` with this slip ratio.
#[cfg(test)]
fn rolling_wheel(speed_m_s: f32, slip_ratio: f32) -> dryverpunk_logic::car::WheelState {
    const TIRE_RADIUS_M: f32 = 0.34;
    dryverpunk_logic::car::WheelState {
        contact: true,
        ground_speed_m_s: [speed_m_s, 0.0],
        tire_radius_m: TIRE_RADIUS_M,
        angular_velocity_rad_s: speed_m_s * (1.0 + slip_ratio) / TIRE_RADIUS_M,
        ..Default::default()
    }
}

/// 0 below `start`, then from a half up to 1 at `full`: a cue that begins clearly.
fn from_half(value: f32, (start, full): (f32, f32)) -> f32 {
    if value < start {
        return 0.0;
    }
    0.5 + 0.5 * ((value - start) / (full - start)).min(1.0)
}

/// `parked` below `speeds.0`, `moving` above `speeds.1`, linear between.
fn by_speed(speed: f32, (parked, moving): (f32, f32), (from, to): (f32, f32)) -> f32 {
    let t = ((speed.abs() - from) / (to - from)).clamp(0.0, 1.0);
    parked + (moving - parked) * t
}

/// The frame stage: the effects computed from the car each game frame (they only change when
/// the game's data does).
pub struct Ffb {
    last_tick: Instant,
    yaw: YawRate,
    impacts: Impacts,
    bumps: Bumps,
    road: Road,
    shift: ShiftKick,
    tire_weight: TireWeight,
    flat_tire: FlatTire,
}

impl Default for Ffb {
    fn default() -> Self {
        Self::new()
    }
}

impl Ffb {
    pub fn new() -> Self {
        Ffb {
            last_tick: Instant::now(),
            yaw: YawRate::default(),
            impacts: Impacts::default(),
            bumps: Bumps::default(),
            road: Road::default(),
            shift: ShiftKick::default(),
            tire_weight: TireWeight::default(),
            flat_tire: FlatTire::default(),
        }
    }

    /// The frame stage: the effects from this frame's car state, as the frame's [`Output`]
    /// (its device-stage fields still empty; see [`Output::apply`]) and the [`Target`] for the
    /// device stage. `requested` is an optional extra force (used by tests), full scale ±1,
    /// right positive.
    pub fn effects(&mut self, requested: f32, c: &Conditions) -> (Output, Target) {
        let on = |category: Category| c.enabled & category.bit() != 0;
        let level = |category: Category| if on(category) { 1.0 } else { 0.0 };
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;

        // Every tracker runs whether or not the gate is open, so opening it replays nothing.
        let yaw_rate = self.yaw.update(c.motion, c.chassis, dt);
        // In the air: no wheel touching (engine), else the game's IsInAir. Aligning torque
        // also needs a front wheel on the ground.
        let in_air = match c.chassis {
            Some(ch) => ch.airborne(),
            None => c.motion.is_some_and(|m| m.in_air),
        };
        let front_off = match c.chassis {
            Some(ch) => ch.front_off(),
            None => in_air,
        };
        self.impacts.update(c.motion, in_air, dt);
        // Before its switch, like every cue's raw level below.
        let shift_raw = self.shift.update(c.gear.filter(|_| c.driving), c.speed, dt) * c.shift_kick;
        let shift = shift_raw * level(Category::Shift);
        let bump = self.bumps.update(c, dt);
        let road = self.road.update(&c.surfaces, c.chassis, c.speed, dt);
        let road_hz = road::ripple_hz(c.speed);

        let tire_slip = c.chassis.as_ref().and_then(aligning::front_tire_slip);
        let tire = self.tire_weight.update(tire_slip, c.tire_window, dt);
        let corner = aligning::cornering(
            c.motion,
            c.road_wheel,
            yaw_rate,
            c.chassis.and_then(|ch| ch.axles_m),
            front_off,
            c.mass_weight,
            tire,
        );
        let aligning = if on(Category::Aligning) {
            corner.aligning
        } else {
            0.0
        };
        let flat_tire = self.flat_tire.update(c, dt);
        let pull = flat_tire.pull * level(Category::FlatTire);
        let wobble = flat_tire.wobble * level(Category::FlatTire);
        let requested = requested + aligning + pull + wobble;

        let wheel_slip = c.motion.map_or(0.0, |m| m.skid);
        let wheelspin = wheelspin(c);
        // Each cue's level whatever its `ffb.fx.*` switch says (recorded as `cue_raw`), then
        // with the switch.
        let cue_raw = CueLevels {
            front_buzz: vibration::front_buzz(corner.grip_use),
            rear_rumble: REAR_VIB * corner.oversteer.abs(),
            wheelspin: SPIN_VIB * wheelspin,
            thump: (self.impacts.thump() * c.gain).max(bump),
            road: ROAD_VIB * road,
            stall: if c.stall_shudder { STALL_VIB } else { 0.0 },
            engine: if c.stalled {
                0.0
            } else {
                c.rpm_fraction
                    .map_or(0.0, |rpm| vibration::engine_buzz(rpm).0 * c.engine_buzz)
            },
            shift: shift_raw,
            limiter: vibration::limiter(c.stalled, c.rpm_fraction),
            crank: if c.crank { CRANK_VIB } else { 0.0 },
            brake: brake_buzz(c),
        };
        let cue_levels = CueLevels {
            front_buzz: cue_raw.front_buzz * level(Category::FrontBuzz),
            rear_rumble: cue_raw.rear_rumble * level(Category::RearRumble),
            wheelspin: cue_raw.wheelspin * level(Category::Wheelspin),
            thump: cue_raw.thump * level(Category::Thump),
            road: cue_raw.road * level(Category::Road),
            stall: cue_raw.stall * level(Category::Stall),
            engine: cue_raw.engine * level(Category::Engine),
            shift,
            limiter: cue_raw.limiter * level(Category::Limiter),
            // The starter is part of the stall's switch.
            crank: cue_raw.crank * level(Category::Stall),
            brake: cue_raw.brake * level(Category::Brake),
        };
        let cues = Cues {
            front: cue_levels.front_buzz,
            rear: cue_levels.rear_rumble,
            spin: cue_levels.wheelspin,
            stall: cue_levels.stall,
            crank: cue_levels.crank,
            limiter: cue_levels.limiter,
            road: cue_levels.road,
            road_hz,
            shift,
            brake: cue_levels.brake,
        };
        let rattle = self.impacts.rattle * c.gain * level(Category::Thump);
        let ((mut vibration, vibration_hz, mut cue), mut engine) = vibration::with_engine(
            cues.strongest(),
            c.stalled,
            c.rpm_fraction,
            c.engine_buzz,
            level(Category::Engine),
        );
        // A hit has the whole motor.
        if rattle > 0.0 {
            (vibration, cue, engine) = (0.0, Cue::None, 0.0);
        }

        let target = Target {
            requested,
            gain: c.gain,
            min_force: c.min_force,
            rotation_deg: c.rotation_deg,
            lock: c.lock.filter(|_| on(Category::SoftLock)),
            lock_strength: c.soft_lock,
            lock_ramp_deg: c.soft_lock_ramp_deg,
            follow: c.follow,
            impact: self.impacts.jolt * c.gain * level(Category::Impact),
            center: base::center_pull(c.speed)
                * c.mass_weight
                * c.centering
                * level(Category::Centering),
            damping: base::rim_damping(c.speed)
                * c.mass_weight
                * c.centering_damper
                * level(Category::Centering),
            vibration,
            vibration_hz,
            cue,
            thump: cue_levels.thump,
            rattle,
            spring: base::spring(c.speed, in_air) * c.mass_weight * level(Category::Spring),
            damper: base::damper(c.speed, c.parking_weight)
                * c.mass_weight
                * level(Category::Damper),
            friction: base::friction(c.speed, c.parking_weight)
                * c.mass_weight
                * level(Category::Friction),
            gate: c.gate_inputs(),
            at: now,
        };
        // Cue strengths for the overlay and the CSV are after the on/off switches, so a
        // switched-off cue reads 0 (measurements such as grip use and wheel slip don't change).
        let out = Output {
            requested,
            slip_angle: corner.slip_angle.map_or(f32::NAN, f32::to_degrees),
            aligning,
            pull,
            wobble,
            grip_use: corner.grip_use,
            rear_slip: corner.rear_slip,
            oversteer: corner.oversteer * level(Category::RearRumble),
            road: road * level(Category::Road),
            surface: road * level(Category::Road),
            thump: cue_levels.thump,
            bump: bump * level(Category::Thump),
            in_air,
            engine,
            shift,
            limiter: cues.limiter,
            wheel_slip,
            wheelspin: wheelspin * level(Category::Wheelspin),
            yaw_rate: yaw_rate.to_degrees(),
            cue_levels,
            cue_raw,
            cue_hz: vibration::cue_hz(c.rpm_fraction, road_hz),
            // The device stage's values, until [`Output::apply`].
            ..Output::from(Shaped::closed(Gate::Watchdog))
        };
        (out, target)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::shaper::FOLLOW_MAX;
    use super::test_chassis as chassis;
    use super::vibration::{LIMITER_HZ, LIMITER_VIB};
    use super::*;
    use dryverpunk_logic::car::{Axes, Motion, PerWheel, Vec3};

    /// Both stages at once, with the device's view of the wheel fixed: [`Ffb::effects`], then
    /// the shaper on the frame's target.
    struct Rig {
        ffb: Ffb,
        shaper: Shaper,
        wheel: bool,
        focused: bool,
    }

    impl Rig {
        fn new() -> Self {
            Rig {
                ffb: Ffb::new(),
                shaper: Shaper::new(),
                wheel: true,
                focused: true,
            }
        }

        /// The gate opened long ago, so the fade-in is over.
        fn faded_in() -> Self {
            let mut rig = Rig::new();
            rig.shaper.opened_at = Some(Instant::now() - FADE_IN);
            rig
        }

        fn update(&mut self, requested: f32, c: &Conditions) -> Output {
            let (mut out, target) = self.ffb.effects(requested, c);
            let shaped = self
                .shaper
                .shape(&target, None, self.wheel, self.focused, target.at);
            out.apply(&shaped);
            out
        }
    }

    pub(super) fn engine_conditions(gear: i32) -> Conditions {
        Conditions {
            enabled: Category::ALL_ON,
            gain: 0.8,
            min_force: 0.04,
            rotation_deg: 900.0,
            // Gate open: the car's inputs updated (the counter changed).
            driving: true,
            paused: false,
            player_updates: 1,
            speed: 10.0,
            lock: None,
            motion: None,
            throttle: 0.0,
            brake: 0.0,
            road_wheel: None,
            chassis: None,
            flat_tires: 0,
            follow: None,
            surfaces: [String::new(), String::new()],
            stalled: false,
            stall_shudder: false,
            crank: false,
            gear: Some(gear),
            rpm_fraction: Some(0.5),
            engine_buzz: 1.0,
            shift_kick: 1.0,
            centering: 1.0,
            centering_damper: 1.0,
            mass_weight: 1.0,
            tire_window: (12.0, 22.0),
            parking_weight: 1.0,
            soft_lock: 1.0,
            soft_lock_ramp_deg: 20.0,
        }
    }

    #[test]
    fn bike_turns_off_the_car_only_effects() {
        let all = Category::ALL_ON;
        assert_eq!(Category::for_vehicle(all, false), all);
        let bike = Category::for_vehicle(all, true);
        assert_eq!(
            bike,
            all & !Category::Aligning.bit()
                & !Category::FrontBuzz.bit()
                & !Category::Brake.bit()
                & !Category::FlatTire.bit()
        );
        // A category the settings turned off stays off.
        let no_road = all & !Category::Road.bit();
        assert_eq!(
            Category::for_vehicle(no_road, true) & Category::Road.bit(),
            0
        );
    }

    #[test]
    fn mass_weight_scales_the_steering_conditions() {
        let base = Conditions {
            speed: 3.0,
            ..engine_conditions(2)
        };
        let light = Rig::faded_in().update(0.0, &base);
        let heavy = Rig::faded_in().update(
            0.0,
            &Conditions {
                mass_weight: 1.2,
                ..base
            },
        );
        assert!(light.spring > 0.0 && light.damper > 0.0 && light.friction > 0.0);
        assert!((heavy.spring - light.spring * 1.2).abs() < 1e-6);
        assert!((heavy.damper - light.damper * 1.2).abs() < 1e-6);
        assert!((heavy.friction - light.friction * 1.2).abs() < 1e-6);
    }

    #[test]
    fn engine_buzz_is_the_background_cue() {
        let mut rig = Rig::new();
        let out = rig.update(0.0, &engine_conditions(2));
        assert_eq!(out.engine, vibration::engine_buzz(0.5).0);
        // Off by its setting, when stalled, with the engine off, and under a shift kick.
        let off = Conditions {
            engine_buzz: 0.0,
            ..engine_conditions(2)
        };
        assert_eq!(rig.update(0.0, &off).engine, 0.0);
        let stalled = Conditions {
            stalled: true,
            ..engine_conditions(2)
        };
        assert_eq!(rig.update(0.0, &stalled).engine, 0.0);
        let engine_off = Conditions {
            rpm_fraction: None,
            ..engine_conditions(2)
        };
        assert_eq!(rig.update(0.0, &engine_off).engine, 0.0);
        let out = rig.update(0.0, &engine_conditions(3));
        assert!(out.shift > 0.0 && out.engine == 0.0, "{out:?}");
    }

    #[test]
    fn engine_buzz_plays_over_a_light_road_floor() {
        let on_road = |surface: &str| Conditions {
            speed: 20.0,
            chassis: Some(chassis([0.0; 2], true)),
            surfaces: [format!("{surface}.physmat"), format!("{surface}.physmat")],
            ..engine_conditions(2)
        };
        // Smooth asphalt's floor (0.08 of the road cue) is under the buzz: the buzz plays.
        let mut rig = Rig::faded_in();
        rig.ffb.road.surface_level = 0.08;
        // At idle too, where the buzz is weakest.
        for rpm_fraction in [0.0, 0.5] {
            let on_asphalt = Conditions {
                rpm_fraction: Some(rpm_fraction),
                ..on_road("asphalt")
            };
            let out = rig.update(0.0, &on_asphalt);
            assert!(out.road > 0.0 && out.cue == Cue::Engine, "{out:?}");
        }
        // Sand's texture is stronger than the buzz: the road plays.
        let mut rig = Rig::faded_in();
        rig.ffb.road.surface_level = 0.55;
        let out = rig.update(0.0, &on_road("sand"));
        assert!(out.cue == Cue::Road && out.engine == 0.0, "{out:?}");
    }

    #[test]
    fn engine_buzz_returns_after_a_shift_kick() {
        let mut rig = Rig::new();
        rig.update(0.0, &engine_conditions(2));
        assert!(rig.update(0.0, &engine_conditions(3)).shift > 0.0);
        // The kick fades within half a second, then the buzz is back.
        for _ in 0..30 {
            rig.ffb.shift.update(Some(3), 10.0, 0.016);
        }
        let out = rig.update(0.0, &engine_conditions(3));
        assert_eq!(out.shift, 0.0);
        assert!(out.engine > 0.0, "{out:?}");
    }

    #[test]
    fn closed_gate_reports_no_cues() {
        let mut rig = Rig::new();
        rig.wheel = false;
        let out = rig.update(
            0.0,
            &Conditions {
                rpm_fraction: Some(1.0),
                ..engine_conditions(2)
            },
        );
        assert_ne!(out.gate, Gate::Open);
        assert_eq!((out.engine, out.shift, out.limiter), (0.0, 0.0, 0.0));
    }

    #[test]
    fn playing_a_new_target_takes_its_cue_at_the_same_fade() {
        let mut rig = Rig::faded_in();
        let at = |rpm| Conditions {
            rpm_fraction: Some(rpm),
            ..engine_conditions(2)
        };
        // The device stage's result for one frame: the engine buzz.
        let (_, engine) = rig.ffb.effects(0.0, &at(0.5));
        let mut shaped = rig.shaper.shape(&engine, None, true, true, engine.at);
        assert_eq!(shaped.cue, Cue::Engine);
        // The next frame's target: the rev limiter.
        let (_, limiter) = rig.ffb.effects(0.0, &at(1.0));
        assert_eq!(limiter.cue, Cue::Limiter);
        shaped.play(&limiter);
        assert_eq!(shaped.cue, Cue::Limiter);
        assert_eq!(shaped.vibration, limiter.vibration * shaped.fade);
        assert_eq!(shaped.vibration_hz, limiter.vibration_hz);
        // Closed, nothing plays.
        let mut closed = Shaped::closed(Gate::Unfocused);
        closed.play(&limiter);
        assert_eq!((closed.vibration, closed.cue), (0.0, Cue::None));
    }

    #[test]
    fn a_thump_plays_along_with_another_vibration() {
        let mut rig = Rig::faded_in();
        // The rev limiter shudders as the car falls 6 m/s onto its wheels.
        let falling = |speed_down: f32, in_air| Conditions {
            rpm_fraction: Some(1.0),
            motion: Some(Motion {
                world_velocity_m_s: Vec3::new(0.0, 0.0, -speed_down),
                axes: Axes::flat([1.0, 0.0]),
                in_air,
                ..Motion::default()
            }),
            ..engine_conditions(2)
        };
        rig.ffb.impacts.update(falling(6.0, true).motion, true, 0.2);
        rig.ffb.impacts.update(falling(6.0, true).motion, true, 0.2);
        let out = rig.update(0.0, &falling(0.0, false));
        assert_eq!((out.cue, out.vibration), (Cue::Limiter, LIMITER_VIB));
        assert!(out.played_thump > 0.0);
        let played = out.played();
        assert_eq!(
            (played.limiter, played.thump),
            (LIMITER_VIB, out.played_thump)
        );
    }

    #[test]
    fn a_hit_silences_the_other_vibrations_until_its_rattle_ends() {
        let mut rig = Rig::faded_in();
        let driving = |speed| {
            Some(Motion {
                world_velocity_m_s: Vec3::new(speed, 0.0, 0.0),
                axes: Axes::flat([1.0, 0.0]),
                ..Motion::default()
            })
        };
        rig.ffb.impacts.update(driving(20.0), false, 0.016);
        rig.ffb.impacts.update(driving(0.0), false, 0.016);
        let stopped = Conditions {
            rpm_fraction: Some(1.0),
            motion: driving(0.0),
            ..engine_conditions(2)
        };
        let (_, target) = rig.ffb.effects(0.0, &stopped);
        assert!(target.rattle > 0.0 && target.thump > 0.0);
        assert_eq!((target.vibration, target.cue), (0.0, Cue::None));
        rig.ffb.impacts.update(driving(0.0), false, 2.0);
        let (_, target) = rig.ffb.effects(0.0, &stopped);
        assert_eq!((target.rattle, target.cue), (0.0, Cue::Limiter));
    }

    #[test]
    fn the_master_gain_scales_a_crash() {
        let crash = |gain| {
            let driving = |speed_m_s| {
                Some(Motion {
                    world_velocity_m_s: Vec3::new(speed_m_s, speed_m_s, 0.0),
                    flat_forward: [1.0, 0.0],
                    axes: Axes::flat([1.0, 0.0]),
                    ..Motion::default()
                })
            };
            let mut rig = Rig::faded_in();
            rig.ffb.impacts.update(driving(20.0), false, 0.016);
            rig.ffb.impacts.update(driving(0.0), false, 0.016);
            let stopped = Conditions {
                gain,
                motion: driving(0.0),
                ..engine_conditions(2)
            };
            let (_, target) = rig.ffb.effects(0.0, &stopped);
            (target.rattle + target.thump, target.impact.abs())
        };
        let (hit, jolt) = crash(0.8);
        assert!((hit - 0.6).abs() < 0.01, "{hit}");
        let (softer_hit, softer_jolt) = crash(0.4);
        assert!((softer_hit - 0.5 * hit).abs() < 0.01, "{softer_hit}");
        assert!((softer_jolt - 0.5 * jolt).abs() < 0.01, "{softer_jolt}");
        assert_eq!(crash(0.0), (0.0, 0.0));
    }

    #[test]
    fn a_crash_thumps_the_way_it_jolts_and_frees_the_rim() {
        let parked = Conditions {
            speed: 0.0,
            rpm_fraction: None,
            ..engine_conditions(2)
        };
        for jolt in [-0.2, 0.2] {
            let mut rig = Rig::faded_in();
            let (_, target) = rig.ffb.effects(0.0, &parked);
            let mut shape = |thump, ticks: u64| {
                let now = target.at + Duration::from_millis(2 * ticks);
                let target = Target {
                    impact: jolt,
                    thump,
                    at: now,
                    ..target
                };
                rig.shaper.shape(&target, None, true, true, now)
            };
            let calm = shape(0.0, 1);
            shape(0.4, 2);
            let hit = shape(0.4, 14);
            assert!(hit.sent.abs() > 0.5 && hit.sent.signum() == jolt.signum());
            assert!(calm.friction > 0.3 && hit.friction == 0.0);
            assert!(shape(0.1, 15).friction > 0.0);
        }
    }

    #[test]
    fn vibrations_add_to_the_steering_force() {
        let mut rig = Rig::faded_in();
        let (_, target) = rig.ffb.effects(
            1.0,
            &Conditions {
                gain: 1.0,
                rpm_fraction: Some(1.0),
                ..engine_conditions(2)
            },
        );
        let forces: Vec<Shaped> = (1..200)
            .map(|tick| {
                let now = target.at + Duration::from_millis(2 * u64::from(tick));
                // The game keeps updating the car, so the gate stays open.
                let gate = GateInputs {
                    player_updates: tick,
                    ..target.gate
                };
                let target = Target {
                    at: now,
                    gate,
                    ..target
                };
                rig.shaper.shape(&target, None, true, true, now)
            })
            .collect();
        // At full force, the half of the wave that pulls back is still felt.
        let last = &forces[150..];
        assert!(
            last.iter()
                .all(|shaped| shaped.force == 1.0 && shaped.sent <= 1.0)
        );
        let lowest = last.iter().map(|shaped| shaped.sent).fold(1.0, f32::min);
        assert!((lowest - (1.0 - LIMITER_VIB)).abs() < 0.02, "{lowest}");
    }

    #[test]
    fn rev_limiter_shudders_at_the_top_of_the_range() {
        let mut rig = Rig::new();
        let at = |rpm, stalled| Conditions {
            rpm_fraction: Some(rpm),
            stalled,
            ..engine_conditions(2)
        };
        assert_eq!(rig.update(0.0, &at(0.9, false)).limiter, 0.0);
        let out = rig.update(0.0, &at(1.0, false));
        assert_eq!(out.limiter, LIMITER_VIB);
        assert_eq!(out.engine, 0.0);
        assert_eq!(out.vibration_hz, LIMITER_HZ);
        assert_eq!(rig.update(0.0, &at(1.0, true)).limiter, 0.0);
    }

    #[test]
    fn killed_sends_no_force() {
        let mut rig = Rig::new();
        rig.shaper.set_killed(true);
        let out = rig.update(1.0, &engine_conditions(2));
        assert_eq!((out.gate, out.force), (Gate::Killed, 0.0));
    }

    #[test]
    fn centering_pulls_back_at_speed_from_the_device_position() {
        let at = |speed: f32| Conditions {
            speed,
            motion: None,
            ..engine_conditions(2)
        };
        let (_, slow) = Ffb::new().effects(0.0, &at(5.0));
        let (_, fast) = Ffb::new().effects(0.0, &at(30.0));
        assert_eq!(slow.center, 0.0);
        assert!((fast.center - base::CENTER_FORCE).abs() < 1e-6);
        let mut shaper = Shaper::new();
        shaper.opened_at = Some(fast.at - FADE_IN);
        // 10 degrees right on a 900-degree wheel: pulled left, and harder further out.
        let ten = 10.0 / 450.0;
        let near = shaper.shape(&fast, Some(ten), true, true, fast.at);
        let far = shaper.shape(&fast, Some(4.0 * ten), true, true, fast.at);
        assert!(near.force < 0.0 && near.centering < 0.0);
        assert!(far.force < near.force);
        // Inside the wheel's weak zone the minimum-force lift still gives a pull.
        let tiny = shaper.shape(&fast, Some(1.0 / 450.0), true, true, fast.at);
        assert!(tiny.force < 0.0);
        let switched_off = Conditions {
            enabled: Category::ALL_ON & !Category::Centering.bit(),
            ..at(30.0)
        };
        assert_eq!(Ffb::new().effects(0.0, &switched_off).1.center, 0.0);
    }

    #[test]
    fn speed_damper_drags_against_the_rim() {
        let at = |speed: f32| {
            Ffb::new()
                .effects(
                    0.0,
                    &Conditions {
                        speed,
                        ..engine_conditions(2)
                    },
                )
                .1
        };
        assert_eq!(at(5.0).damping, 0.0);
        // The centering off, to see the drag alone.
        let t = Target {
            center: 0.0,
            ..at(30.0)
        };
        let mut shaper = Shaper::new();
        shaper.opened_at = Some(t.at - FADE_IN);
        // The rim turning right at 300 deg/s (2 ms ticks on a 900-degree wheel).
        let step = 300.0 * 0.002 / 450.0;
        let mut now = t.at;
        let mut out = shaper.shape(&t, Some(0.0), true, true, now);
        for i in 1..50 {
            now += Duration::from_millis(2);
            out = shaper.shape(&t, Some(step * i as f32), true, true, now);
        }
        assert!((out.rim_speed - 300.0).abs() < 5.0, "{}", out.rim_speed);
        assert!(out.speed_damper < 0.0 && out.force < 0.0);
        // Held still: the drag goes away.
        for _ in 0..50 {
            now += Duration::from_millis(2);
            out = shaper.shape(&t, Some(step * 49.0), true, true, now);
        }
        assert!(out.speed_damper.abs() < 0.01);
    }

    #[test]
    fn a_switched_off_cue_keeps_its_raw_level() {
        let off = Conditions {
            enabled: Category::ALL_ON & !Category::Engine.bit(),
            ..engine_conditions(2)
        };
        let (out, _) = Ffb::new().effects(0.0, &off);
        assert_eq!(out.cue_levels.engine, 0.0);
        assert!(out.cue_raw.engine > 0.0, "{:?}", out.cue_raw);
        // Switched on, the two agree.
        let (on, _) = Ffb::new().effects(0.0, &engine_conditions(2));
        assert_eq!(on.cue_levels.engine, on.cue_raw.engine);
    }

    #[test]
    fn the_brake_buzz_plays_over_the_road_and_has_a_switch() {
        let mut locked = chassis([0.0; 2], true);
        for wheel in locked.wheels.0.iter_mut() {
            wheel.ground_speed_m_s = [20.0, 0.0];
            wheel.tire_radius_m = 0.34;
        }
        let braking = |enabled| Conditions {
            enabled,
            speed: 20.0,
            brake: 1.0,
            chassis: Some(locked),
            surfaces: ["sand.physmat".into(), "sand.physmat".into()],
            ..engine_conditions(2)
        };
        let (on, target) = Ffb::new().effects(0.0, &braking(Category::ALL_ON));
        assert!(on.cue_levels.brake > 0.0);
        assert_eq!(target.cue, Cue::Brake);
        let (off, target) =
            Ffb::new().effects(0.0, &braking(Category::ALL_ON & !Category::Brake.bit()));
        assert_eq!(off.cue_levels.brake, 0.0);
        assert_eq!(off.cue_raw.brake, on.cue_raw.brake);
        assert_ne!(target.cue, Cue::Brake);
    }

    #[test]
    fn unclipped_force_keeps_what_the_clamps_cut() {
        let at = |requested: f32| {
            let (_, t) = Ffb::new().effects(
                requested,
                &Conditions {
                    speed: 5.0,
                    ..engine_conditions(2)
                },
            );
            let mut shaper = Shaper::new();
            // One long tick: the slew limit reaches the request at once.
            let t = Target {
                at: Instant::now() + Duration::from_millis(300),
                ..t
            };
            shaper.opened_at = Some(t.at - FADE_IN);
            shaper.shape(&t, None, true, true, t.at)
        };
        // Within range: the same as the force.
        let fits = at(0.5);
        assert!(!fits.clipped);
        assert!((fits.unclipped - fits.force).abs() < 1e-6, "{fits:?}");
        // 1.5 at a gain of 0.8: the force stops at 0.8, the unclipped goes on.
        let over = at(1.5);
        assert!(over.clipped);
        assert!((over.force - 0.8).abs() < 1e-4, "{}", over.force);
        assert!(
            (over.unclipped - (0.04 + 0.96 * 1.5) * 0.8).abs() < 1e-4,
            "{}",
            over.unclipped
        );
    }

    #[test]
    fn fast_rim_fades_the_frame_request() {
        let (_, t) = Ffb::new().effects(
            0.5,
            &Conditions {
                speed: 30.0,
                ..engine_conditions(2)
            },
        );
        let t = Target {
            center: 0.0,
            damping: 0.0,
            ..t
        };
        let run = |deg_per_s: f32| {
            let mut shaper = Shaper::new();
            shaper.opened_at = Some(t.at - FADE_IN);
            let step = deg_per_s * 0.002 / 450.0;
            let mut now = t.at;
            let mut out = shaper.shape(&t, Some(0.0), true, true, now);
            for i in 1..200 {
                now += Duration::from_millis(2);
                // A fresh frame and car update each tick, so the watchdog stays open.
                let t = Target {
                    at: now,
                    gate: GateInputs {
                        player_updates: i,
                        ..t.gate
                    },
                    ..t
                };
                out = shaper.shape(&t, Some(step * i as f32), true, true, now);
            }
            out
        };
        let still = run(0.0);
        let fast = run(400.0);
        assert!((still.align_fade - 1.0).abs() < 1e-3);
        assert!((fast.align_fade - 0.2).abs() < 0.02, "{:?}", fast);
        assert!(fast.force < still.force * 0.5);
    }

    #[test]
    fn stale_target_closes_the_gate() {
        let (_, target) = Ffb::new().effects(0.5, &engine_conditions(2));
        let mut shaper = Shaper::new();
        let open = shaper.shape(&target, None, true, true, target.at);
        assert_eq!(open.gate, Gate::Open);
        // The car's inputs keep updating, but the game frame that made the target is old:
        // the game loop stopped, so the device thread must not keep the force on.
        let late = target.at + WATCHDOG + Duration::from_millis(1);
        let still_updating = Target {
            gate: GateInputs {
                player_updates: 2,
                ..target.gate
            },
            ..target
        };
        let stale = shaper.shape(&still_updating, None, true, true, late);
        assert_eq!((stale.gate, stale.force), (Gate::Watchdog, 0.0));
    }

    #[test]
    fn follow_turns_the_rim_toward_the_tires() {
        let (_, mut target) = Ffb::new().effects(0.0, &engine_conditions(2));
        target.follow = Some(0.2);
        target.gain = 1.0;
        target.min_force = 0.0;
        let mut shaper = Shaper::new();
        let mut now = target.at;
        // Each step is a fresh frame (the car updated, the target new), 50 ms apart, until the
        // fade-in is over.
        let mut run = |position: f32| {
            let mut last = None;
            for i in 0..40 {
                now += Duration::from_millis(50);
                target.at = now;
                target.gate.player_updates = 10 + i;
                last = Some(shaper.shape(&target, Some(position), true, true, now));
            }
            last.unwrap()
        };
        // Rim left of the goal: pushed right, capped.
        let left = run(0.0);
        assert!(
            left.force > 0.0 && left.force <= FOLLOW_MAX,
            "{}",
            left.force
        );
        let right = run(0.5);
        assert!(right.force < 0.0, "{}", right.force);
        let on = run(0.2);
        assert!(on.force.abs() < 0.05, "{}", on.force);
    }

    #[test]
    fn a_flat_tire_adds_its_forces_and_has_a_switch() {
        let c = |enabled| Conditions {
            enabled,
            speed: 20.0,
            flat_tires: 0b0010,
            chassis: Some(Chassis {
                wheels: PerWheel([rolling_wheel(20.0, 0.0); 4]),
                ..Chassis::default()
            }),
            ..engine_conditions(2)
        };
        let (on, _) = Ffb::new().effects(0.0, &c(Category::ALL_ON));
        assert!(on.pull > 0.0);
        assert_eq!(on.requested, on.aligning + on.pull + on.wobble);
        let (off, _) = Ffb::new().effects(0.0, &c(Category::ALL_ON & !Category::FlatTire.bit()));
        assert_eq!((off.pull, off.wobble), (0.0, 0.0));
        assert_eq!(off.requested, off.aligning);
    }

    #[test]
    fn closed_gate_sends_no_force() {
        let mut rig = Rig::new();
        rig.focused = false;
        let out = rig.update(1.0, &engine_conditions(2));
        assert_eq!(
            (out.gate, out.force, out.vibration),
            (Gate::Unfocused, 0.0, 0.0)
        );
    }
}
