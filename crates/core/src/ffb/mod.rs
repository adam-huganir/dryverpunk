//! Force feedback: the effects, the safety gate and output shaping. The model is described in
//! `docs/design/ffb/model.md` and the gate in `docs/design/ffb/safety.md`.
//!
//! Two stages (`docs/design/ffb/model.md`):
//! - [`Ffb::effects`] runs each game frame and turns the car's state into a [`Target`].
//! - A [`Shaper`] runs on the device thread at the device rate, on the latest target and the
//!   rim position read that tick (`shaper.rs`, with the gate in `safety.rs`).
//!
//! Effects, one [`Category`] switch each (see `docs/design/ffb/model.md`):
//! aligning torque and slip (`aligning.rs`), impacts (`impact.rs`), bumps (`bumps.rs`), road
//! texture (`road.rs`), braking (`braking.rs`), wheelspin (`wheelspin.rs`), flat tires
//! (`flat_tire.rs`), slip, engine and gear shifts (`vibration.rs`), and the base effects
//! (`base.rs`): the wheel firmware's spring, damper and friction, and the device stage's
//! high-speed centering and damper. How the hits and vibrations feel is in `sounds.rs`.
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
mod sounds;
mod surfaces;
mod types;
mod vibration;
mod wheelspin;

use std::time::Instant;

pub use dryverpunk_mixer::WaveShape;
use dryverpunk_mixer::{Force, Signal};

pub use aligning::{mass_weight, rear_slide};
pub use road::{surface_level, unknown_surfaces};
pub use safety::{Gate, GateInputs, WATCHDOG};
pub use shaper::{FADE_IN, Shaped, Shaper, shape};
pub use sounds::Sound;
pub use surfaces::{SURFACE_UNKNOWN, SURFACES};
pub use types::{Category, Conditions, Cue, CueLevels, Hit, Output, Target};

use aligning::{TireWeight, YawRate};
use braking::brake_buzz;
use bumps::Bumps;
use flat_tire::FlatTire;
use impact::Impacts;
use road::Road;
use vibration::ShiftKick;
use wheelspin::wheelspin;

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
    /// (its device-stage fields still empty; see [`Output::apply`]), the [`Target`] for the
    /// device stage and the hits for it to play once. `requested` is an optional extra force (used by tests), full scale ±1,
    /// right positive.
    pub fn effects(&mut self, requested: f32, c: &Conditions) -> (Output, Target, Vec<Hit>) {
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
        let impact = self.impacts.update(c.motion, in_air, dt);
        let shifted = self.shift.update(c.gear.filter(|_| c.driving), c.speed);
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
        let when = |playing: bool| if playing { 1.0 } else { 0.0 };
        // The crash first pulls the way it jolts: against it, the two would cancel out.
        let crash = impact.crash * if impact.jolt < 0.0 { -1.0 } else { 1.0 };
        // Whatever the `ffb.fx.*` switches say.
        let hits = [
            (Sound::Jolt, impact.jolt),
            (Sound::Rattle, crash),
            (Sound::CrashThump, crash),
            (Sound::LandingThump, impact.landing),
            (Sound::BumpThump, bump),
            (Sound::ShiftKick, when(shifted) * c.shift_kick),
        ];
        let engine_strength = match c.rpm_fraction {
            Some(rpm) if !c.stalled => vibration::engine_strength(rpm) * c.engine_buzz,
            _ => 0.0,
        };
        let held = [
            (Sound::FrontBuzz, vibration::front_buzz(corner.grip_use)),
            (Sound::RearRumble, corner.oversteer.abs()),
            (Sound::Wheelspin, wheelspin),
            (Sound::Brake, brake_buzz(c)),
            (Sound::Road, road),
            (Sound::Engine, engine_strength),
            (
                Sound::Limiter,
                when(vibration::at_limiter(c.stalled, c.rpm_fraction)),
            ),
            (Sound::Stall, when(c.stall_shudder)),
            (Sound::Crank, when(c.crank)),
        ];
        let switched = |(sound, strength): (Sound, f32)| {
            let on = sound.switch().is_none_or(on);
            (sound, if on { strength } else { 0.0 })
        };
        let asked_for = |(sound, strength): (Sound, f32)| {
            (sound, strength.abs() * sound.track().volume * c.gain)
        };
        let cue_raw = CueLevels::of(hits.into_iter().chain(held).map(asked_for));
        let (hits, held) = (hits.map(switched), held.map(switched));
        let cue_levels = CueLevels::of(hits.into_iter().chain(held).map(asked_for));
        let engine_hz = vibration::engine_hz(c.rpm_fraction.unwrap_or(0.0));

        let target = Target {
            requested,
            gain: c.gain,
            min_force: c.min_force,
            rotation_deg: c.rotation_deg,
            lock: c.lock.filter(|_| on(Category::SoftLock)),
            lock_strength: c.soft_lock,
            lock_ramp_deg: c.soft_lock_ramp_deg,
            follow: c.follow,
            center: base::center_pull(c.speed)
                * c.mass_weight
                * c.centering
                * level(Category::Centering),
            damping: base::rim_damping(c.speed)
                * c.mass_weight
                * c.centering_damper
                * level(Category::Centering),
            held,
            road_hz,
            engine_hz,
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
        // A switched-off effect reads 0 (measurements such as grip use and wheel slip don't
        // change).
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
            in_air,
            wheel_slip,
            wheelspin: wheelspin * level(Category::Wheelspin),
            yaw_rate: yaw_rate.to_degrees(),
            cue_levels,
            cue_raw,
            cue_hz: cue_hz(road_hz, engine_hz),
            // The device stage's values, until [`Output::apply`].
            ..Output::from(Shaped::closed(Gate::Watchdog))
        };
        let hits = hits
            .into_iter()
            .filter(|(_, strength)| *strength != 0.0)
            .map(|(sound, strength)| Hit {
                sound,
                force: Force(strength),
            })
            .collect();
        (out, target, hits)
    }
}

/// Each cue's frequency, for recordings.
fn cue_hz(road_hz: f32, engine_hz: f32) -> CueLevels {
    let mut levels = CueLevels::default();
    for sound in Sound::ALL {
        let Some(level) = sound.cue().and_then(|cue| levels.get_mut(cue)) else {
            continue;
        };
        *level = match (sound, sound.track().signal) {
            (Sound::Road, _) => road_hz,
            (Sound::Engine, _) => engine_hz,
            (_, Signal::Wave { hz, .. }) => hz,
            (_, Signal::Steady | Signal::Clip(_)) => 0.0,
        };
    }
    levels
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::shaper::FOLLOW_MAX;
    use super::test_chassis as chassis;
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
            let (mut out, target, hits) = self.ffb.effects(requested, c);
            let shaped =
                self.shaper
                    .shape(&target, &hits, None, self.wheel, self.focused, target.at);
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
    fn the_engine_buzzes_unless_it_is_off_or_stalled() {
        let played = |c: &Conditions| Rig::faded_in().update(0.0, c).played.engine;
        let running = engine_conditions(2);
        assert!(played(&running) > 0.0);
        let stopped = [
            Conditions {
                engine_buzz: 0.0,
                ..engine_conditions(2)
            },
            Conditions {
                stalled: true,
                ..engine_conditions(2)
            },
            Conditions {
                rpm_fraction: None,
                ..engine_conditions(2)
            },
        ];
        for c in &stopped {
            assert_eq!(played(c), 0.0);
        }
    }

    #[test]
    fn everything_plays_together() {
        let mut rig = Rig::faded_in();
        rig.ffb.road.surface_level = 0.55;
        let on_sand = |gear| Conditions {
            speed: 20.0,
            chassis: Some(chassis([0.0; 2], true)),
            surfaces: ["sand.physmat".into(), "sand.physmat".into()],
            rpm_fraction: Some(1.0),
            ..engine_conditions(gear)
        };
        rig.update(0.0, &on_sand(2));
        let played = rig.update(0.0, &on_sand(3)).played;
        for level in [played.road, played.engine, played.limiter, played.shift] {
            assert!(level > 0.0, "{played:?}");
        }
    }

    #[test]
    fn a_gear_shift_kicks_once_and_dies_away() {
        let mut rig = Rig::faded_in();
        rig.update(0.0, &engine_conditions(2));
        let kick = rig.update(0.0, &engine_conditions(3));
        assert_eq!(kick.cue, Cue::Shift);
        assert_eq!(rig.ffb.effects(0.0, &engine_conditions(3)).2, []);
        let (_, target, _) = rig.ffb.effects(0.0, &engine_conditions(3));
        let later = Target {
            at: target.at + Duration::from_millis(300),
            gate: GateInputs {
                player_updates: 2,
                ..target.gate
            },
            ..target
        };
        let shaped = rig.shaper.shape(&later, &[], None, true, true, later.at);
        assert!(shaped.played.shift < 0.05 * kick.played.shift);
        assert!(shaped.played.engine > 0.0);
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
        assert_eq!((out.played, out.cue), (CueLevels::default(), Cue::None));
    }

    /// Driving at `speed_m_s` forward and to the side.
    fn driving(speed_m_s: f32) -> Option<Motion> {
        Some(Motion {
            world_velocity_m_s: Vec3::new(speed_m_s, speed_m_s, 0.0),
            flat_forward: [1.0, 0.0],
            axes: Axes::flat([1.0, 0.0]),
            ..Motion::default()
        })
    }

    /// The moment a car stops against a wall.
    fn crash(gain: f32) -> Output {
        let mut rig = Rig::faded_in();
        rig.ffb.impacts.update(driving(20.0), false, 0.016);
        let stopped = Conditions {
            gain,
            rpm_fraction: None,
            motion: driving(0.0),
            ..engine_conditions(2)
        };
        rig.update(0.0, &stopped)
    }

    #[test]
    fn a_hit_happens_in_one_frame() {
        let mut ffb = Ffb::new();
        ffb.impacts.update(driving(20.0), false, 0.016);
        let stopped = Conditions {
            motion: driving(0.0),
            ..engine_conditions(2)
        };
        let (_, _, hits) = ffb.effects(0.0, &stopped);
        let sounds: Vec<Sound> = hits.iter().map(|hit| hit.sound).collect();
        assert_eq!(sounds, [Sound::Jolt, Sound::Rattle, Sound::CrashThump]);
        assert_eq!(ffb.effects(0.0, &stopped).2, []);
    }

    #[test]
    fn a_switched_off_effect_does_not_hit() {
        let mut ffb = Ffb::new();
        ffb.impacts.update(driving(20.0), false, 0.016);
        let stopped = Conditions {
            enabled: Category::ALL_ON & !Category::Thump.bit(),
            motion: driving(0.0),
            ..engine_conditions(2)
        };
        let (out, _, hits) = ffb.effects(0.0, &stopped);
        assert!(hits.iter().all(|hit| hit.sound == Sound::Jolt));
        assert!(out.cue_raw.thump > 0.0 && out.cue_levels.thump == 0.0);
    }

    #[test]
    fn the_master_gain_scales_everything() {
        let at = |gain| {
            let pushed = Conditions {
                speed: 3.0,
                gain,
                rpm_fraction: Some(1.0),
                lock: Some(0.5),
                ..engine_conditions(2)
            };
            let (_, target, _) = Ffb::new().effects(0.0, &pushed);
            let mut shaper = Rig::faded_in().shaper;
            shaper.shape(&target, &[], Some(0.52), true, true, target.at)
        };
        let (full, half) = (at(1.0), at(0.5));
        for (full, half) in [
            (full.soft_lock, half.soft_lock),
            (full.force, half.force),
            (full.spring, half.spring),
            (full.damper, half.damper),
            (full.friction, half.friction),
            (full.played.limiter, half.played.limiter),
            (full.played.engine, half.played.engine),
            // Quiet enough that nothing makes room.
            (crash(0.4).impact, crash(0.2).impact),
            (crash(0.4).played.thump, crash(0.2).played.thump),
        ] {
            assert!(full != 0.0 && (half - 0.5 * full).abs() < 1e-3);
        }
        let off = at(0.0);
        assert_eq!((off.sent, off.spring, off.friction), (0.0, 0.0, 0.0));
    }

    /// Device ticks 2 ms apart at a standstill with the engine off.
    struct Parked {
        shaper: Shaper,
        target: Target,
    }

    impl Parked {
        fn new() -> Self {
            let parked = Conditions {
                speed: 0.0,
                rpm_fraction: None,
                ..engine_conditions(2)
            };
            Self {
                shaper: Rig::faded_in().shaper,
                target: Ffb::new().effects(0.0, &parked).1,
            }
        }

        fn tick(&mut self, hits: &[Hit]) -> Shaped {
            self.target.at += Duration::from_millis(2);
            self.target.gate.player_updates += 1;
            let now = self.target.at;
            self.shaper.shape(&self.target, hits, None, true, true, now)
        }

        fn rattle(force: f32) -> [Hit; 1] {
            [Hit {
                sound: Sound::Rattle,
                force: Force(force),
            }]
        }
    }

    #[test]
    fn a_crash_first_pulls_the_way_it_jolts_and_frees_the_rim() {
        for side in [-1.0, 1.0] {
            let mut parked = Parked::new();
            assert!(parked.tick(&[]).friction > 0.3);
            let hits = [Sound::Jolt, Sound::Rattle, Sound::CrashThump].map(|sound| Hit {
                sound,
                force: Force(side),
            });
            let hit = parked.tick(&hits);
            assert!(hit.sent * side > 0.5, "{}", hit.sent);
            assert_eq!(hit.friction, 0.0);
            for _ in 0..600 {
                parked.tick(&[]);
            }
            assert!(parked.tick(&[]).friction > 0.3);
        }
    }

    #[test]
    fn a_crash_over_several_frames_only_adds_what_is_stronger() {
        let mut parked = Parked::new();
        let first = parked.tick(&Parked::rattle(0.5)).played.thump;
        let weaker = parked.tick(&Parked::rattle(0.4)).played.thump;
        assert!(weaker < first);
        let stronger = parked.tick(&Parked::rattle(1.0)).played.thump;
        assert!((stronger - 2.0 * first).abs() < 0.01, "{first} {stronger}");
    }

    #[test]
    fn a_hit_while_the_gate_is_closed_does_not_play_later() {
        let mut parked = Parked::new();
        parked.shaper.set_killed(true);
        assert_eq!(parked.tick(&Parked::rattle(1.0)).sent, 0.0);
        parked.shaper.set_killed(false);
        for _ in 0..300 {
            assert_eq!(parked.tick(&[]).played.thump, 0.0);
        }
    }

    #[test]
    fn vibrations_are_felt_both_ways_at_full_steering_force() {
        let mut parked = Parked::new();
        parked.target.requested = 1.0;
        parked.target.gain = 1.0;
        parked.target.held = [(Sound::Stall, 1.0); 9];
        let forces: Vec<f32> = (0..300).map(|_| parked.tick(&[]).sent).collect();
        let settled = &forces[150..];
        let strongest = settled.iter().copied().fold(0.0, f32::max);
        let weakest = settled.iter().copied().fold(1.0, f32::min);
        let swing = 2.0 * Sound::Stall.track().volume;
        assert!(strongest > 0.95 && strongest <= 1.0, "{strongest}");
        assert!((strongest - weakest - swing).abs() < 0.05, "{weakest}");
    }

    #[test]
    fn the_soft_lock_gives_way_to_nothing() {
        let mut parked = Parked::new();
        parked.target.gain = 1.0;
        parked.target.lock = Some(0.5);
        parked.target.held = [(Sound::Stall, 1.0); 9];
        let now = parked.target.at;
        let shaped = (1..300).map(|tick| {
            let at = now + Duration::from_millis(2 * tick);
            parked.target.at = at;
            parked.target.gate.player_updates += 1;
            let hits = Parked::rattle(1.0);
            parked
                .shaper
                .shape(&parked.target, &hits, Some(1.0), true, true, at)
        });
        let last = shaped.last().unwrap();
        assert!((last.soft_lock + 1.0).abs() < 1e-3, "{last:?}");
    }

    #[test]
    fn rev_limiter_shudders_at_the_top_of_the_range() {
        let played = |rpm, stalled| {
            let c = Conditions {
                rpm_fraction: Some(rpm),
                stalled,
                ..engine_conditions(2)
            };
            Rig::faded_in().update(0.0, &c).played.limiter
        };
        assert_eq!(played(0.9, false), 0.0);
        assert!(played(1.0, false) > 0.0);
        assert_eq!(played(1.0, true), 0.0);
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
        let (_, slow, _) = Ffb::new().effects(0.0, &at(5.0));
        let (_, fast, _) = Ffb::new().effects(0.0, &at(30.0));
        assert_eq!(slow.center, 0.0);
        assert!((fast.center - base::CENTER_FORCE).abs() < 1e-6);
        let mut shaper = Shaper::new();
        shaper.opened_at = Some(fast.at - FADE_IN);
        // 10 degrees right on a 900-degree wheel: pulled left, and harder further out.
        let ten = 10.0 / 450.0;
        let near = shaper.shape(&fast, &[], Some(ten), true, true, fast.at);
        let far = shaper.shape(&fast, &[], Some(4.0 * ten), true, true, fast.at);
        assert!(near.force < 0.0 && near.centering < 0.0);
        assert!(far.force < near.force);
        // Inside the wheel's weak zone the minimum-force lift still gives a pull.
        let tiny = shaper.shape(&fast, &[], Some(1.0 / 450.0), true, true, fast.at);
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
        let mut out = shaper.shape(&t, &[], Some(0.0), true, true, now);
        for i in 1..50 {
            now += Duration::from_millis(2);
            out = shaper.shape(&t, &[], Some(step * i as f32), true, true, now);
        }
        assert!((out.rim_speed - 300.0).abs() < 5.0, "{}", out.rim_speed);
        assert!(out.speed_damper < 0.0 && out.force < 0.0);
        // Held still: the drag goes away.
        for _ in 0..50 {
            now += Duration::from_millis(2);
            out = shaper.shape(&t, &[], Some(step * 49.0), true, true, now);
        }
        assert!(out.speed_damper.abs() < 0.01);
    }

    #[test]
    fn a_switched_off_cue_keeps_its_raw_level() {
        let off = Conditions {
            enabled: Category::ALL_ON & !Category::Engine.bit(),
            ..engine_conditions(2)
        };
        let (out, _, _) = Ffb::new().effects(0.0, &off);
        assert_eq!(out.cue_levels.engine, 0.0);
        assert!(out.cue_raw.engine > 0.0, "{:?}", out.cue_raw);
        // Switched on, the two agree.
        let (on, _, _) = Ffb::new().effects(0.0, &engine_conditions(2));
        assert_eq!(on.cue_levels.engine, on.cue_raw.engine);
    }

    #[test]
    fn the_brake_buzz_has_a_switch() {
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
        let (on, ..) = Ffb::new().effects(0.0, &braking(Category::ALL_ON));
        assert!(on.cue_levels.brake > 0.0);
        let (off, ..) =
            Ffb::new().effects(0.0, &braking(Category::ALL_ON & !Category::Brake.bit()));
        assert_eq!(off.cue_levels.brake, 0.0);
        assert_eq!(off.cue_raw.brake, on.cue_raw.brake);
    }

    #[test]
    fn unclipped_force_keeps_what_the_clamps_cut() {
        let at = |requested: f32| {
            let (_, t, _) = Ffb::new().effects(
                requested,
                &Conditions {
                    speed: 5.0,
                    rpm_fraction: None,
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
            shaper.shape(&t, &[], None, true, true, t.at)
        };
        // Within range: the same as the force.
        let fits = at(0.5);
        assert!(!fits.clipped);
        assert!((fits.unclipped - fits.force).abs() < 1e-6, "{fits:?}");
        // 1.5: the force stops at full, the unclipped goes on.
        let full = 0.8 * Sound::Steering.track().volume;
        let over = at(1.5);
        assert!(over.clipped);
        assert!((over.force - full).abs() < 1e-4, "{}", over.force);
        assert!(
            (over.unclipped - (0.04 + 0.96 * 1.5) * full).abs() < 1e-4,
            "{}",
            over.unclipped
        );
    }

    #[test]
    fn fast_rim_fades_the_frame_request() {
        let (_, t, _) = Ffb::new().effects(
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
            let mut out = shaper.shape(&t, &[], Some(0.0), true, true, now);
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
                out = shaper.shape(&t, &[], Some(step * i as f32), true, true, now);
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
        let (_, target, _) = Ffb::new().effects(0.5, &engine_conditions(2));
        let mut shaper = Shaper::new();
        let open = shaper.shape(&target, &[], None, true, true, target.at);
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
        let stale = shaper.shape(&still_updating, &[], None, true, true, late);
        assert_eq!((stale.gate, stale.force), (Gate::Watchdog, 0.0));
    }

    #[test]
    fn follow_turns_the_rim_toward_the_tires() {
        let (_, mut target, _) = Ffb::new().effects(0.0, &engine_conditions(2));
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
                last = Some(shaper.shape(&target, &[], Some(position), true, true, now));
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
        let (on, _, _) = Ffb::new().effects(0.0, &c(Category::ALL_ON));
        assert!(on.pull > 0.0);
        assert_eq!(on.requested, on.aligning + on.pull + on.wobble);
        let (off, _, _) = Ffb::new().effects(0.0, &c(Category::ALL_ON & !Category::FlatTire.bit()));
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
