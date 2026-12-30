//! What goes into and comes out of the two FFB stages.

use std::time::Instant;

use super::safety::{Gate, GateInputs};
use super::shaper::Shaped;
use super::tires::TireFeel;
use dryverpunk_logic::car::{Chassis, Motion};

/// The vibration cue playing (one at a time), for the HUD: its number is exported.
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
    /// Front tires slipping under the brake, a front wheel close to locked, and a wall
    /// grinding along the car (`tires.rs`).
    Brake,
    Lockup,
    Grind,
}

impl Cue {
    /// Each cue's name, by number (`Cue::Road as usize`), for recordings.
    pub const NAMES: [&'static str; 14] = [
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
        "lockup",
        "grind",
    ];
}

/// The shape of a vibration's wave on the wheel's periodic effect. Recordings carry the names
/// in their schema, so a new shape needs no format change; the wheel
/// (`directinput::Wheel::set_vibration`) has to play each one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Waveform {
    #[default]
    Sine = 0,
    /// A rising sawtooth (DirectInput `SawtoothUp`): a ramp, then a drop, each period.
    SawUp = 1,
}

impl Waveform {
    /// Each shape's name, by number, for recordings.
    pub const NAMES: [&'static str; 2] = ["sine", "saw_up"];
}

/// The side a vibration's first swing pulls the rim to, in our force convention (positive
/// pushes right). At low frequencies the first pull is felt, so each cue starts its wave on a
/// chosen side ([`Cue::first_pull`]); the wheel turns it into the periodic effect's phase
/// (`directinput::Wheel::set_vibration`), since the effect's direction is ignored for periodic
/// effects (G923).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Side {
    Left,
    #[default]
    Right,
}

impl Cue {
    /// The wave this cue plays.
    pub fn waveform(self) -> Waveform {
        match self {
            Cue::None
            | Cue::FrontBuzz
            | Cue::RearRumble
            | Cue::Wheelspin
            | Cue::Thump
            | Cue::Road
            | Cue::Shift
            | Cue::Engine
            | Cue::Brake
            | Cue::Lockup
            | Cue::Grind => Waveform::Sine,
            Cue::Stall | Cue::Crank | Cue::Limiter => Waveform::SawUp,
        }
    }

    /// The side this cue's first swing pulls to when it starts ([`Side`]).
    pub fn first_pull(self) -> Side {
        match self {
            Cue::None
            | Cue::FrontBuzz
            | Cue::RearRumble
            | Cue::Wheelspin
            | Cue::Thump
            | Cue::Stall
            | Cue::Limiter
            | Cue::Road
            | Cue::Shift
            | Cue::Engine
            | Cue::Crank
            | Cue::Brake
            | Cue::Lockup
            | Cue::Grind => Side::Right,
        }
    }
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
    /// The brake buzz and the lock-up pulse.
    Brake,
    /// The wall grind: its rasp, its pull and the steering keeping its weight.
    Grind,
    /// The flat tire's wobble and pull.
    FlatTire,
    /// The suspension swell.
    Heave,
    TorqueSteer,
    /// Driving into water.
    Water,
}

impl Category {
    /// Each category's name, by bit, for recordings.
    pub const NAMES: [&'static str; 22] = [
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
        "grind",
        "flat_tire",
        "heave",
        "torque_steer",
        "water",
    ];

    /// Every category on (the settings' default; checked by tests).
    pub const ALL_ON: u32 = (1 << (Category::Water as u32 + 1)) - 1;

    /// Categories off on a motorcycle, whatever the settings: the car's tire model (aligning
    /// torque, and the front buzz from its grip limit, which a leaning bike reaches in ordinary
    /// corners) doesn't fit a bike.
    pub const BIKE_OFF: [Category; 2] = [Category::Aligning, Category::FrontBuzz];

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
    /// Master gain on the shaped force (`gain` in the FFB model; setting `ffb.gain`).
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
    /// Brake pedal, 0..1 (the wheel's pedal), for the brake buzz and the lock-up pulse.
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
    /// The car is in water (the game's `IsInWater`): no landing thump, no stall shudder.
    pub in_water: bool,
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
    pub(super) fn gate_inputs(&self) -> GateInputs {
        GateInputs {
            driving: self.driving,
            paused: self.paused,
            player_updates: self.player_updates,
        }
    }
}

/// One value per vibration cue: in [`Output::cue_levels`] each candidate's triggered magnitude
/// (`0..1`, after its category switch and settings, before single-cue arbitration picks the
/// strongest cue to play on the sine motor), in [`Output::cue_raw`] the same before the switch,
/// in [`Output::cue_hz`] its frequency.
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
    pub lockup: f32,
    pub grind: f32,
}

impl CueLevels {
    /// The cues, in [`CueLevels::to_array`] order.
    pub const CUES: [Cue; 13] = [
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
        Cue::Lockup,
        Cue::Grind,
    ];
    /// The cues' names, in [`CueLevels::to_array`] order.
    pub const NAMES: [&'static str; 13] = [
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
        "lockup",
        "grind",
    ];

    pub fn to_array(&self) -> [f32; 13] {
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
            self.lockup,
            self.grind,
        ]
    }

    /// `level` on `cue`, zero on every other: what each cue played, one at a time.
    pub fn playing(cue: Cue, level: f32) -> Self {
        let mut out = CueLevels::default();
        let slot = match cue {
            Cue::None => return out,
            Cue::FrontBuzz => &mut out.front_buzz,
            Cue::RearRumble => &mut out.rear_rumble,
            Cue::Wheelspin => &mut out.wheelspin,
            Cue::Thump => &mut out.thump,
            Cue::Stall => &mut out.stall,
            Cue::Limiter => &mut out.limiter,
            Cue::Road => &mut out.road,
            Cue::Shift => &mut out.shift,
            Cue::Engine => &mut out.engine,
            Cue::Crank => &mut out.crank,
            Cue::Brake => &mut out.brake,
            Cue::Lockup => &mut out.lockup,
            Cue::Grind => &mut out.grind,
        };
        *slot = level;
        out
    }
}

/// One tick's result, for the wheel, the overlay and the telemetry CSV.
#[derive(Clone, Copy, Debug)]
pub struct Output {
    /// Total requested force: aligning torque plus any extra request (tests).
    pub requested: f32,
    /// Front slip angle estimate, degrees (NaN when not computed).
    pub slip_angle: f32,
    /// Aligning torque part of `requested`.
    pub aligning: f32,
    /// Grip in use, 0..1, from the front tires' slip angle against the grip window's peak
    /// (0 without wheel data).
    pub grip_use: f32,
    /// Rear slip angle, degrees (NaN when not computed).
    pub rear_slip: f32,
    /// Rear slide, -1..1, signed toward counter-steer (drives the rear rumble).
    pub oversteer: f32,
    /// Vibration strength (0..1, zero while the gate is closed) and frequency, Hz: slip, or
    /// an impact thump when that's stronger.
    pub vibration: f32,
    pub vibration_hz: f32,
    /// Which cue `vibration` is (None when nothing plays), its wave and the side its first
    /// swing pulls to.
    pub cue: Cue,
    pub waveform: Waveform,
    pub first_pull: Side,
    /// Road texture cue strength, 0..1 of its own full scale, after the speed fade-in and
    /// before the gate's fade.
    pub road: f32,
    /// Impact jolt part of `force` (after the fade), and the thump strength (hits, landings
    /// and bumps).
    pub impact: f32,
    pub thump: f32,
    /// The car is in the air.
    pub in_air: bool,
    /// Engine buzz and shift kick strengths, after their settings and switches (the engine
    /// buzz only counts when it is the cue playing).
    pub engine: f32,
    pub shift: f32,
    /// Rev limiter shudder strength (after its switch).
    pub limiter: f32,
    /// The game's wheel slip level (for telemetry), and the wheelspin cue's level, 0..1, from the
    /// wheels' own speeds.
    pub wheel_slip: f32,
    pub wheelspin: f32,
    /// Yaw rate, deg/s, right positive (the engine's, or smoothed from the heading).
    pub yaw_rate: f32,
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
    /// Triggered magnitude of every individual vibration cue candidate before arbitration.
    pub cue_levels: CueLevels,
    /// The readings and effects from the wheels' own data (`tires.rs`), the forces after their
    /// switches.
    pub tires: TireFeel,
    /// Share of the steering weight left by the front tires' grip (1 = full; grip from the
    /// tires, `aligning.rs`).
    pub tire_weight: f32,
    /// The counter-steer pull in a rear slide, as a force (right positive).
    pub counter: f32,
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
            grip_use: 0.0,
            rear_slip: f32::NAN,
            oversteer: 0.0,
            vibration: 0.0,
            vibration_hz: 0.0,
            cue: Cue::None,
            waveform: Waveform::Sine,
            first_pull: Side::Right,
            road: 0.0,
            impact: 0.0,
            thump: 0.0,
            in_air: false,
            engine: 0.0,
            shift: 0.0,
            limiter: 0.0,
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
            tires: TireFeel::default(),
            tire_weight: 1.0,
            counter: 0.0,
            cue_raw: CueLevels::default(),
            cue_hz: CueLevels::default(),
        };
        out.apply(&s);
        out
    }
}

impl Output {
    /// Take the device stage's values. While the gate is closed the engine buzz, shift kick
    /// and limiter read 0 (not playing), like the vibration.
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
        self.vibration = s.vibration;
        self.vibration_hz = s.vibration_hz;
        self.waveform = s.waveform;
        self.first_pull = s.first_pull;
        self.cue = s.cue;
        self.spring = s.spring;
        self.damper = s.damper;
        self.friction = s.friction;
        if s.gate != Gate::Open {
            (self.engine, self.shift, self.limiter) = (0.0, 0.0, 0.0);
        }
    }
}

/// What the device stage ([`Shaper`](super::Shaper)) needs from one game frame: the effects
/// computed from the car, before the gate, the slew limit, the gain and the fade. The device
/// thread shapes the latest one against the wheel's position at its own rate.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    /// Total requested force (aligning torque plus any extra request), full scale ±1, unclamped.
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
    /// Impact jolt, after its switch.
    pub impact: f32,
    /// High-speed centering pull at saturation for this frame's speed, car mass and setting
    /// (0 when off); the device stage applies it to the rim position.
    pub center: f32,
    /// High-speed damper, force per rim degree per second (0 when off); the device stage
    /// applies it to the rim speed.
    pub damping: f32,
    /// The vibration cue playing, its strength and frequency, before the fade.
    pub vibration: f32,
    pub vibration_hz: f32,
    pub cue: Cue,
    /// Device effect strengths before the fade.
    pub spring: f32,
    pub damper: f32,
    pub friction: f32,
    pub gate: GateInputs,
    /// When the frame was computed: a target older than [`WATCHDOG`](super::WATCHDOG) closes
    /// the gate (the game loop stopped or hangs).
    pub at: Instant,
}
