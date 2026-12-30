//! Force feedback: the effects, the safety gate and output shaping. The model is described in
//! `docs/design/ffb/model.md` and the gate in `docs/design/ffb/safety.md`.
//!
//! Two stages (`docs/design/ffb/model.md#update-rate`):
//! - [`Ffb::effects`] runs each game frame and turns the car's state into a [`Target`].
//! - A [`Shaper`] runs on the device thread at the device rate, on the latest target and the
//!   rim position read that tick (`shaper.rs`, with the gate in `safety.rs`).
//!
//! Effects, one [`Category`] switch each (see the effect pages under `docs/tasks/08-ffb/`):
//! aligning torque and slip (`aligning.rs`), impacts (`impact.rs`), road texture (`road.rs`),
//! the vibration cues (`vibration.rs`), and the base effects (`base.rs`): the wheel firmware's
//! spring, damper and friction, and the device stage's soft lock, high-speed centering and
//! damper.
//!
//! Car state comes from the engine's chassis data when readable ([`Chassis`]), otherwise from
//! estimates (heading change, commanded angle, `IsInAir`, 1.4 m axles). Tuning values are
//! constants in each module; the settings cover the master gain, the minimum force, the effect
//! strengths that players adjust and a switch per category.

mod aligning;
mod base;
mod curve;
mod flat;
mod impact;
mod road;
mod safety;
mod shaper;
mod surfaces;
mod tires;
mod types;
mod vibration;
mod water;

use std::time::Instant;

pub use aligning::{front_tire_slip, mass_weight, rear_slide};
pub use curve::Curve;
pub use road::{surface_level, unknown_surfaces};
pub use safety::{Gate, GateInputs, WATCHDOG};
pub use shaper::{FADE_IN, Shaped, Shaper, shape};
pub use surfaces::TEXTURE_UNKNOWN;
pub use tires::TireFeel;
pub use types::{Category, Conditions, Cue, CueLevels, Output, Side, Target, Waveform};

use aligning::{TireWeight, YawRate};
use impact::Impacts;
use road::Road;
use tires::{BRAKE_VIB, GRIND_VIB, LOCK_VIB, SPIN_VIB, TireInputs, Tires};
use vibration::{CRANK_VIB, Cues, REAR_VIB, STALL_VIB, ShiftKick};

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
    road: Road,
    shift: ShiftKick,
    tire_weight: TireWeight,
    tires: Tires,
    water: water::Water,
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
            road: Road::default(),
            shift: ShiftKick::default(),
            tire_weight: TireWeight::default(),
            tires: Tires::default(),
            water: water::Water::default(),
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
        // A wheel that reports contact with no load on it isn't on the ground yet (seen while
        // still falling: the landing was called early and its thump missed).
        let in_air = match c.chassis {
            Some(ch) => ch.airborne() || ch.unloaded(),
            None => c.motion.is_some_and(|m| m.in_air),
        };
        let front_off = match c.chassis {
            Some(ch) => ch.front_off(),
            None => in_air,
        };
        self.impacts.update(c.motion, in_air, dt);
        // Sinking isn't a landing: the fall into the water played as a thump once the car
        // had settled.
        let water_fall = if c.in_water {
            self.impacts.no_landing()
        } else {
            0.0
        };
        // The water's own effect (`water.rs`), if it is on.
        let water = self.water.update(
            c.in_water && on(Category::Water),
            c.speed,
            water_fall,
            c.stalled,
            dt,
        );
        // Before its switch, like every cue's raw level below.
        let shift_raw = self.shift.update(c.gear.filter(|_| c.driving), c.speed, dt) * c.shift_kick;
        let shift = shift_raw * level(Category::Shift);
        let road = self.road.update(&c.surfaces, c.chassis, c.speed, dt);
        let flat = c.chassis.as_ref().map(flat::Chassis::from);
        let mut tires = self.tires.update(
            flat.as_ref(),
            &TireInputs {
                motion: c.motion,
                yaw_rate,
                road_wheel: c.road_wheel,
                throttle: c.throttle,
                brake: c.brake,
                flat_tires: c.flat_tires,
                bumps: road.bump,
                hit: self.impacts.hit,
                in_air,
            },
            dt,
        );
        tires.flat_pull *= level(Category::FlatTire);
        tires.wobble *= level(Category::FlatTire);
        tires.grind_pull *= level(Category::Grind);
        tires.grind_holds &= on(Category::Grind);
        tires.heave_force *= level(Category::Heave);
        tires.torque_steer *= level(Category::TorqueSteer);
        // Over a crest the rim goes quiet as well as light: the road texture and the damper
        // follow the body's weight.
        let quiet = if tires.usable {
            tires.vert_g.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let texture = road.texture * quiet;

        let tire_slip = c.chassis.as_ref().and_then(aligning::front_tire_slip);
        let tire = self
            .tire_weight
            .update(tire_slip, c.tire_window, tires.holds_grip(c.speed), dt);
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
            corner.aligning * tires.load_factor
        } else {
            0.0
        };
        // In a rear slide the rim is pulled toward the slide's angle; not against a wall, in
        // the air or on a motorcycle (no aligning torque there).
        let bike = c
            .chassis
            .is_some_and(|ch| ch.layout == dryverpunk_logic::car::Layout::Motorcycle);
        let counter = if on(Category::Aligning) && !front_off && !tires.holds_grip(c.speed) {
            // At the front tires' own grip weight: past their peak they have little to pull
            // with, so the rim still goes light at the limit.
            aligning::counter_steer(corner.slip_angle, corner.oversteer, corner.rear_slip)
                * tire.weight
        } else {
            0.0
        };
        // The wheels' own pushes: toward a flat tire or a wall, the suspension swell, the
        // flat tire wobble and torque steer.
        let requested = requested
            + aligning
            + counter
            + tires.flat_pull
            + tires.grind_pull
            + tires.heave_force
            + tires.wobble
            + tires.torque_steer;
        // In water the tires have nothing to push against.
        let requested = requested * water.light;
        // Against a wall, or on two wheels, front slip isn't a loss of grip: no front buzz.
        let grip_use = if tires.holds_grip(c.speed) {
            0.0
        } else {
            corner.grip_use
        };

        let wheel_slip = c.motion.map_or(0.0, |m| m.skid);
        let wheelspin = tires.spin_buzz(in_air);
        // Each cue's level whatever its `ffb.fx.*` switch says (recorded as `cue_raw`), then
        // with the switch.
        let mut cue_raw = CueLevels {
            front_buzz: vibration::front_buzz(grip_use),
            rear_rumble: REAR_VIB * corner.oversteer.abs(),
            wheelspin: SPIN_VIB * wheelspin,
            thump: self.impacts.thump.max(road.thump),
            road: texture,
            stall: if c.stall_shudder && !c.in_water {
                STALL_VIB
            } else {
                0.0
            },
            engine: if c.stalled {
                0.0
            } else {
                c.rpm_fraction
                    .map_or(0.0, |rpm| vibration::engine_buzz(rpm).0 * c.engine_buzz)
            },
            shift: shift_raw,
            limiter: vibration::limiter(c.stalled, c.rpm_fraction),
            crank: if c.crank { CRANK_VIB } else { 0.0 },
            brake: BRAKE_VIB * tires.brake_buzz(c.speed, in_air),
            lockup: if tires.locked { LOCK_VIB } else { 0.0 },
            grind: GRIND_VIB * tires.grind_rasp(c.speed),
        };
        if water.active {
            // No tires on a road: only the entry thump and the dying engine.
            cue_raw.front_buzz = 0.0;
            cue_raw.rear_rumble = 0.0;
            cue_raw.wheelspin = 0.0;
            cue_raw.brake = 0.0;
            cue_raw.lockup = 0.0;
            cue_raw.grind = 0.0;
            cue_raw.road = 0.0;
            // The bed under the wheels; hits and landings are already cleared.
            cue_raw.thump = 0.0;
            cue_raw.stall = if water.shudder { STALL_VIB } else { 0.0 };
        }
        cue_raw.thump = cue_raw.thump.max(water.splash);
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
            lockup: cue_raw.lockup * level(Category::Brake),
            grind: cue_raw.grind * level(Category::Grind),
        };
        let cues = Cues {
            front: cue_levels.front_buzz,
            rear: cue_levels.rear_rumble,
            spin: cue_levels.wheelspin,
            thump: cue_levels.thump,
            stall: cue_levels.stall,
            crank: cue_levels.crank,
            limiter: cue_levels.limiter,
            road: cue_levels.road,
            road_hz: road.texture_hz,
            shift,
            brake: cue_levels.brake,
            lock: cue_levels.lockup,
            grind: cue_levels.grind,
        };
        let ((vibration, vibration_hz, cue), engine) = vibration::with_engine(
            cues.strongest(),
            c.stalled,
            c.rpm_fraction,
            c.engine_buzz,
            level(Category::Engine),
        );

        let target = Target {
            requested,
            gain: c.gain,
            min_force: c.min_force,
            rotation_deg: c.rotation_deg,
            lock: c.lock.filter(|_| on(Category::SoftLock)),
            lock_strength: c.soft_lock,
            lock_ramp_deg: c.soft_lock_ramp_deg,
            follow: c.follow,
            impact: self.impacts.jolt * level(Category::Impact),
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
            // A motorcycle has no aligning torque to hand the weight over to: its spring
            // grows with speed and follows the front tire's load (light in a wheelie).
            spring: if bike {
                base::bike_spring(c.speed, front_off) * tires.load_factor
            } else {
                base::spring(c.speed, in_air)
            } * c.mass_weight
                * water.light
                * level(Category::Spring),
            damper: (base::damper(c.speed, c.parking_weight) * c.mass_weight * quiet + water.drag)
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
            grip_use,
            rear_slip: corner.rear_slip,
            oversteer: corner.oversteer * level(Category::RearRumble),
            road: texture / road::TEXTURE_MAX * level(Category::Road),
            thump: cue_levels.thump,
            in_air,
            engine,
            shift,
            limiter: cues.limiter,
            wheel_slip,
            wheelspin: wheelspin * level(Category::Wheelspin),
            yaw_rate: yaw_rate.to_degrees(),
            cue_levels,
            tires,
            tire_weight: tire.weight,
            counter,
            cue_raw,
            cue_hz: vibration::cue_hz(c.rpm_fraction, road.texture_hz),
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
    use dryverpunk_logic::car::{Axes, Motion, Vec3};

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

    fn engine_conditions(gear: i32) -> Conditions {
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
            in_water: false,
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
    fn bike_turns_off_aligning_and_front_buzz_only() {
        let all = Category::ALL_ON;
        assert_eq!(Category::for_vehicle(all, false), all);
        let bike = Category::for_vehicle(all, true);
        assert_eq!(
            bike,
            all & !Category::Aligning.bit() & !Category::FrontBuzz.bit()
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
    fn engine_buzz_plays_over_a_light_road_texture() {
        let on_road = |surface: &str, speed: f32| Conditions {
            speed,
            chassis: Some(chassis([0.0; 2], true)),
            surfaces: [format!("{surface}.physmat"), format!("{surface}.physmat")],
            ..engine_conditions(2)
        };
        // Asphalt in town is under the buzz: the buzz plays.
        let mut rig = Rig::faded_in();
        rig.ffb.road.texture = 0.02;
        let out = rig.update(0.0, &on_road("asphalt", 6.0));
        assert!(out.road > 0.0 && out.cue == Cue::Engine, "{out:?}");
        // Sand is stronger than the buzz: the road plays.
        let mut rig = Rig::faded_in();
        rig.ffb.road.texture = 0.25;
        let out = rig.update(0.0, &on_road("sand", 20.0));
        assert!(out.cue == Cue::Road && out.engine == 0.0, "{out:?}");
    }

    #[test]
    fn engine_buzz_returns_after_a_shift_kick() {
        let mut rig = Rig::new();
        rig.update(0.0, &engine_conditions(2));
        assert!(rig.update(0.0, &engine_conditions(3)).shift > 0.0);
        // The kick fades within a second, then the buzz is back.
        for _ in 0..60 {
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
    fn each_wheel_effect_has_its_switch() {
        let mut ch = chassis([0.0; 2], true);
        for wheel in ch.wheels.0.iter_mut() {
            wheel.tire_radius_m = 0.35;
            wheel.ground_speed_m_s = [20.0, 0.0];
        }
        // Every wheel locked under the brake, with the front right tire flat.
        let locked = |enabled: u32| Conditions {
            enabled,
            speed: 20.0,
            brake: 1.0,
            flat_tires: 0b0010,
            chassis: Some(ch),
            motion: Some(Motion {
                forward_speed_m_s: 20.0,
                world_velocity_m_s: Vec3::new(20.0, 0.0, 0.0),
                flat_forward: [1.0, 0.0],
                axes: Axes::flat([1.0, 0.0]),
                ..Motion::default()
            }),
            ..engine_conditions(2)
        };
        let (on, _) = Ffb::new().effects(0.0, &locked(Category::ALL_ON));
        assert!(on.cue_levels.brake > 0.0 && on.cue_levels.lockup > 0.0);
        assert!(on.tires.flat_pull > 0.0 && on.requested >= on.tires.flat_pull);
        let off = Category::ALL_ON & !Category::Brake.bit() & !Category::FlatTire.bit();
        let (off, _) = Ffb::new().effects(0.0, &locked(off));
        assert_eq!((off.cue_levels.brake, off.cue_levels.lockup), (0.0, 0.0));
        assert_eq!(off.cue_raw.brake, on.cue_raw.brake);
        assert_eq!((off.tires.flat_pull, off.tires.wobble), (0.0, 0.0));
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
