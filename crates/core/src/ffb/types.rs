//! What goes into and comes out of the two FFB stages.

use std::time::Instant;

use super::safety::{Gate, GateInputs};
use super::shaper::Shaped;
use super::sounds::Sound;
use dryverpunk_logic::car::{Chassis, Motion, Wheel};
use dryverpunk_mixer::Force;

/// A vibration cue: one or more [`Sound`]s under one name. The HUD and the telemetry export its
/// number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cue {
    None = 0,
    FrontBuzz,
    RearRumble,
    Wheelspin,
    Thump,
    Stall,
    Limiter,
    Road,
    Shift,
    Engine,
    /// The starter turning a stalled engine (manual gearbox).
    Crank,
    /// The front tires near their grip limit under the brake (`braking.rs`).
    Brake,
}

impl Cue {
    /// Each cue's name, by number (`Cue::Road as usize`), for recordings.
    pub const NAMES: [&'static str; 12] = [
        "none",
        "front_buzz",
        "rear_rumble",
        "wheelspin",
        "thump",
        "stall",
        "limiter",
        "road",
        "shift",
        "engine",
        "crank",
        "brake",
    ];
}

/// A switchable FFB category, for testing effects one at a time (settings `ffb.fx.*`).
/// The discriminant is the bit in `Conditions::enabled`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Aligning,
    SoftLock,
    Impact,
    Spring,
    Damper,
    Friction,
    FrontBuzz,
    RearRumble,
    Wheelspin,
    Thump,
    Road,
    Stall,
    Engine,
    Shift,
    Limiter,
    Centering,
    /// The brake buzz.
    Brake,
    /// A flat tire's wobble and pull.
    FlatTire,
}

impl Category {
    /// Each category's name, by bit, for recordings.
    pub const NAMES: [&'static str; 18] = [
        "aligning",
        "soft_lock",
        "impact",
        "spring",
        "damper",
        "friction",
        "front_buzz",
        "rear_rumble",
        "wheelspin",
        "thump",
        "road",
        "stall",
        "engine",
        "shift",
        "limiter",
        "centering",
        "brake",
        "flat_tire",
    ];

    /// Every category on (the settings' default; checked by tests).
    pub const ALL_ON: u32 = (1 << (Category::FlatTire as u32 + 1)) - 1;

    /// Categories off on a motorcycle, whatever the settings: the car's tire model (aligning
    /// torque, and the front buzz from its grip limit, which a leaning bike reaches in ordinary
    /// corners) doesn't fit a bike. The braking cues and the flat tire aren't tuned for one.
    pub const BIKE_OFF: [Category; 4] = [
        Category::Aligning,
        Category::FrontBuzz,
        Category::Brake,
        Category::FlatTire,
    ];

    /// This category's bit in a mask.
    pub const fn bit(self) -> u32 {
        1 << self as u32
    }

    /// `enabled` with the [`Self::BIKE_OFF`] categories cleared when on a motorcycle.
    pub fn for_vehicle(enabled: u32, bike: bool) -> u32 {
        if bike {
            Self::BIKE_OFF
                .iter()
                .fold(enabled, |mask, &c| mask & !c.bit())
        } else {
            enabled
        }
    }
}

/// The car and the settings this game frame: what the frame stage ([`Ffb::effects`](super::Ffb::effects)) works from.
pub struct Conditions {
    /// The categories that are on, a bitmask of `Category`.
    pub enabled: u32,
    /// Master gain on everything the wheel gets (setting `ffb.gain`).
    pub gain: f32,
    /// Minimum force lifting small requests past the weak zone (the wheel profile's, or the
    /// setting `wheel.min_force`).
    pub min_force: f32,
    /// The wheel's lock-to-lock rotation, degrees (its profile or setting), for the soft lock.
    pub rotation_deg: f32,
    pub driving: bool,
    /// A hub menu (via CET), slowed time or photo mode (not the time system's paused state).
    pub paused: bool,
    /// The game's player-vehicle update counter; the watchdog watches it change.
    pub player_updates: u32,
    /// The car's forward speed, m/s.
    pub speed: f32,
    /// Soft-lock wall position (± of the half rotation, like the rim position), or `None` for
    /// no wall.
    pub lock: Option<f32>,
    /// The car's motion this tick, for aligning torque.
    pub motion: Option<Motion>,
    /// Throttle pedal, 0..1 (the wheel's pedal), for wheelspin.
    pub throttle: f32,
    /// Brake pedal, 0..1 (the wheel's pedal), for the braking cues.
    pub brake: f32,
    /// The front road-wheel angle, rad, right positive: the engine's when `chassis` is read,
    /// else what the game is commanded to. `None` skips the front slip angle, a CSV
    /// diagnostic (unknown car lock, or not in direct mode).
    pub road_wheel: Option<f32>,
    /// The engine's chassis state: yaw rate, steering angles, wheel contact and axle
    /// distances. When `None`, the FFB falls back to estimates from `motion`.
    pub chassis: Option<Chassis>,
    /// The flat tires (bit 0 front left, 1 front right, 2 rear right, 3 rear left); 0 none.
    pub flat_tires: u8,
    /// Autodrive is steering: the rim position that matches the front tires, for the wheel to
    /// be turned to. `None` otherwise.
    pub follow: Option<f32>,
    /// The front wheels' surface names (`physMaterial`, e.g. `dirt.physmat`; "" if none).
    pub surfaces: [String; 2],
    /// The manual gearbox has stalled the engine: no engine buzz or limiter.
    pub stalled: bool,
    /// Play the stall shudder: as the engine stalls, and when the H-shifter refuses a gear
    /// without the clutch.
    pub stall_shudder: bool,
    /// The starter is turning a stalled engine: play the crank.
    pub crank: bool,
    /// The game's gear (-1 neutral, 0 reverse, 1.. forward), if known.
    pub gear: Option<i32>,
    /// RPM as a fraction of idle..max, `None` when unknown or the engine is off.
    pub rpm_fraction: Option<f32>,
    /// Engine buzz and shift kick strengths (settings `ffb.engine_buzz`, `ffb.shift_kick`).
    pub engine_buzz: f32,
    pub shift_kick: f32,
    /// High-speed centering and damper strengths (settings `ffb.centering`,
    /// `ffb.centering_damper`; 1 = designed level).
    pub centering: f32,
    pub centering_damper: f32,
    /// Grip from the tires: the front tire slip angles (degrees) where the steering starts to
    /// go light and where it is lightest (settings `ffb.tire_peak_deg`, `ffb.tire_fade_deg`).
    pub tire_window: (f32, f32),
    /// Steering weight for the car's mass ([`mass_weight`](super::mass_weight); 1 =
    /// unchanged): scales aligning torque, spring, damper and friction.
    pub mass_weight: f32,
    /// Steering weight when stopped: scales the parked friction and damper (setting
    /// `ffb.parking_weight`; 1 = designed level).
    pub parking_weight: f32,
    /// Soft-lock wall strength, a share of full force (setting `ffb.soft_lock`).
    pub soft_lock: f32,
    /// Degrees past the lock for the wall to reach full strength (the wheel profile's).
    pub soft_lock_ramp_deg: f32,
}

impl Conditions {
    pub(super) fn is_flat(&self, wheel: Wheel) -> bool {
        self.flat_tires & (1 << wheel.index()) != 0
    }

    pub(super) fn gate_inputs(&self) -> GateInputs {
        GateInputs {
            driving: self.driving,
            paused: self.paused,
            player_updates: self.player_updates,
        }
    }
}

/// One value per vibration cue.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CueLevels {
    pub front_buzz: f32,
    pub rear_rumble: f32,
    pub wheelspin: f32,
    pub thump: f32,
    pub road: f32,
    pub stall: f32,
    pub engine: f32,
    pub shift: f32,
    pub limiter: f32,
    pub crank: f32,
    pub brake: f32,
}

impl CueLevels {
    /// The cues, in [`CueLevels::to_array`] order.
    pub const CUES: [Cue; 11] = [
        Cue::FrontBuzz,
        Cue::RearRumble,
        Cue::Wheelspin,
        Cue::Thump,
        Cue::Road,
        Cue::Stall,
        Cue::Engine,
        Cue::Shift,
        Cue::Limiter,
        Cue::Crank,
        Cue::Brake,
    ];
    /// The cues' names, in [`CueLevels::to_array`] order.
    pub const NAMES: [&'static str; 11] = [
        "front_buzz",
        "rear_rumble",
        "wheelspin",
        "thump",
        "road",
        "stall",
        "engine",
        "shift",
        "limiter",
        "crank",
        "brake",
    ];

    pub fn to_array(&self) -> [f32; 11] {
        [
            self.front_buzz,
            self.rear_rumble,
            self.wheelspin,
            self.thump,
            self.road,
            self.stall,
            self.engine,
            self.shift,
            self.limiter,
            self.crank,
            self.brake,
        ]
    }

    /// The strengths of `sounds`, added up by their cue.
    pub(super) fn of(sounds: impl IntoIterator<Item = (Sound, f32)>) -> Self {
        let mut levels = Self::default();
        for (sound, strength) in sounds {
            if let Some(level) = sound.cue().and_then(|cue| levels.get_mut(cue)) {
                *level += strength;
            }
        }
        levels
    }

    /// The strongest cue and its level, [`Cue::None`] when all are silent.
    pub fn strongest(&self) -> (Cue, f32) {
        Self::CUES
            .into_iter()
            .zip(self.to_array())
            .fold(
                (Cue::None, 0.0),
                |best, cue| {
                    if cue.1 > best.1 { cue } else { best }
                },
            )
    }

    /// 0 for [`Cue::None`].
    pub fn get(mut self, cue: Cue) -> f32 {
        self.get_mut(cue).copied().unwrap_or_default()
    }

    pub(super) fn get_mut(&mut self, cue: Cue) -> Option<&mut f32> {
        Some(match cue {
            Cue::None => return None,
            Cue::FrontBuzz => &mut self.front_buzz,
            Cue::RearRumble => &mut self.rear_rumble,
            Cue::Wheelspin => &mut self.wheelspin,
            Cue::Thump => &mut self.thump,
            Cue::Stall => &mut self.stall,
            Cue::Limiter => &mut self.limiter,
            Cue::Road => &mut self.road,
            Cue::Shift => &mut self.shift,
            Cue::Engine => &mut self.engine,
            Cue::Crank => &mut self.crank,
            Cue::Brake => &mut self.brake,
        })
    }
}

/// One tick's result, for the wheel, the overlay and the telemetry CSV.
#[derive(Clone, Copy, Debug)]
pub struct Output {
    /// Total requested force: aligning torque, the pull and wobble below, plus any extra request
    /// (tests).
    pub requested: f32,
    /// Front slip angle estimate, degrees (NaN when not computed).
    pub slip_angle: f32,
    /// Aligning torque part of `requested`.
    pub aligning: f32,
    /// Parts of `requested`, right positive: the pull toward a flat front tire, and a flat
    /// tire's wobble.
    pub pull: f32,
    pub wobble: f32,
    /// Grip in use, 0..1, from the front tires' slip angle against the grip window's peak
    /// (0 without wheel data).
    pub grip_use: f32,
    /// Rear slip angle, degrees (NaN when not computed).
    pub rear_slip: f32,
    /// Rear slide, -1..1, signed toward counter-steer (drives the rear rumble).
    pub oversteer: f32,
    /// The strongest vibration playing, its strength and frequency (Hz).
    pub cue: Cue,
    pub vibration: f32,
    pub vibration_hz: f32,
    /// How strongly each cue plays, as sent to the wheel.
    pub played: CueLevels,
    /// Road texture cue strength, 0..1 of its own full scale, after the speed fade-in and
    /// before the gate's fade.
    pub road: f32,
    /// The same as `road`.
    pub surface: f32,
    /// The impact jolt, as sent.
    pub impact: f32,
    /// The car is in the air.
    pub in_air: bool,
    /// The game's wheel slip level (telemetry only), and the wheelspin buzz's share (0..1).
    pub wheel_slip: f32,
    pub wheelspin: f32,
    /// Yaw rate, deg/s, right positive (the engine's, or smoothed from the heading).
    pub yaw_rate: f32,
    /// The steering force, without the vibrations.
    pub force: f32,
    pub gate: Gate,
    pub fade: f32,
    pub clipped: bool,
    /// `force` without its clamps to ±1 (the shaper's `unclipped`): what the effects asked for
    /// in total. `clipped` is set when the effects passed ±1 before the gain, so with a gain
    /// below 1 a clipped `force` can be under full scale.
    pub unclipped: f32,
    /// The soft-lock part of `force` (after the fade).
    pub soft_lock: f32,
    /// The high-speed centering's pull, after the gain and the fade (before the minimum-force
    /// lift, which acts on the total).
    pub centering: f32,
    /// The high-speed damper's drag, after the gain and the fade (before the lift), and the
    /// rim speed it worked from, deg/s (right positive).
    pub speed_damper: f32,
    pub rim_speed: f32,
    /// Device effect strengths, 0..1 (zero while the gate is closed).
    pub spring: f32,
    pub damper: f32,
    pub friction: f32,
    /// What each cue asks for this frame, before the fade and making room for others. A hit only
    /// counts in the frame it happens.
    pub cue_levels: CueLevels,
    /// Each cue's level as `cue_levels` but whatever its `ffb.fx.*` switch says: what it would
    /// ask for switched on.
    pub cue_raw: CueLevels,
    /// Each cue's frequency, Hz, as it would play this frame.
    pub cue_hz: CueLevels,
}

impl From<Shaped> for Output {
    /// The device stage's values, every frame-stage value zero (NaN for the slip angles).
    fn from(s: Shaped) -> Self {
        let mut out = Output {
            requested: 0.0,
            slip_angle: f32::NAN,
            aligning: 0.0,
            pull: 0.0,
            wobble: 0.0,
            grip_use: 0.0,
            rear_slip: f32::NAN,
            oversteer: 0.0,
            cue: Cue::None,
            vibration: 0.0,
            vibration_hz: 0.0,
            played: CueLevels::default(),
            road: 0.0,
            surface: 0.0,
            impact: 0.0,
            in_air: false,
            wheel_slip: 0.0,
            wheelspin: 0.0,
            yaw_rate: 0.0,
            force: 0.0,
            gate: Gate::Open,
            fade: 0.0,
            clipped: false,
            unclipped: 0.0,
            soft_lock: 0.0,
            centering: 0.0,
            speed_damper: 0.0,
            rim_speed: 0.0,
            spring: 0.0,
            damper: 0.0,
            friction: 0.0,
            cue_levels: CueLevels::default(),
            cue_raw: CueLevels::default(),
            cue_hz: CueLevels::default(),
        };
        out.apply(&s);
        out
    }
}

impl Output {
    /// Take the device stage's values.
    pub fn apply(&mut self, s: &Shaped) {
        self.force = s.force;
        self.gate = s.gate;
        self.fade = s.fade;
        self.clipped = s.clipped;
        self.unclipped = s.unclipped;
        self.soft_lock = s.soft_lock;
        self.centering = s.centering;
        self.speed_damper = s.speed_damper;
        self.rim_speed = s.rim_speed;
        self.impact = s.impact;
        self.played = s.played;
        (self.cue, self.vibration) = s.played.strongest();
        self.vibration_hz = self.cue_hz.get(self.cue);
        self.spring = s.spring;
        self.damper = s.damper;
        self.friction = s.friction;
    }
}

/// What the device stage ([`Shaper`](super::Shaper)) needs from one game frame: the effects
/// computed from the car, before the gate, the slew limit, the gain and the fade. The device
/// thread shapes the latest one against the wheel's position at its own rate.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    /// Total requested force ([`Output::requested`]), full scale ±1, unclamped.
    pub requested: f32,
    pub gain: f32,
    pub min_force: f32,
    pub rotation_deg: f32,
    /// Soft-lock wall position, `None` for no wall or the soft lock switched off.
    pub lock: Option<f32>,
    /// The wall's force at the end of its ramp, 0..1 (setting `ffb.soft_lock`).
    pub lock_strength: f32,
    /// Degrees past the lock for the wall to reach `lock_strength` (the wheel profile's).
    pub lock_ramp_deg: f32,
    /// Autodrive: turn the rim to this position (±1 over the half rotation) instead of the
    /// aligning torque and centering.
    pub follow: Option<f32>,
    /// High-speed centering pull at saturation for this frame's speed, car mass and setting
    /// (0 when off); the device stage applies it to the rim position.
    pub center: f32,
    /// High-speed damper, force per rim degree per second (0 when off); the device stage
    /// applies it to the rim speed.
    pub damping: f32,
    /// The vibrations that play on, 1 at their track's full volume.
    pub held: [(Sound, f32); 9],
    pub road_hz: f32,
    pub engine_hz: f32,
    /// Device effect strengths before the gain and the fade.
    pub spring: f32,
    pub damper: f32,
    pub friction: f32,
    pub gate: GateInputs,
    /// When the frame was computed: a target older than [`WATCHDOG`](super::WATCHDOG) closes
    /// the gate (the game loop stopped or hangs).
    pub at: Instant,
}

/// A force that plays out by itself. 1 is its track's full volume.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub sound: Sound,
    pub force: Force,
}
