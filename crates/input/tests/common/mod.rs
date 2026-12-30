//! Shared by the gearbox tests.
#![allow(dead_code, reason = "each test file uses only some of it")]

pub mod avenger;

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::ClutchMode;
use dryverpunk_input::gearbox::control::{Decision, DrivetrainConfig, DrivetrainControl};
use dryverpunk_input::gearbox::engine::EngineState;
use dryverpunk_input::gearbox::input::{AxisRange, Controls, MAX_SHIFTER_GATES, RawControls};
use dryverpunk_input::gearbox::lever::gear_in;
use dryverpunk_input::gearbox::shifter::{Selection, Shifter, ShifterInput, Source};
use dryverpunk_input::gearbox::stall::StallCause;
use dryverpunk_logic::car::{EngineSpec, GearSpec};

pub const TICK: Duration = Duration::from_millis(16);

const RANDOM_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

/// xorshift64, the same numbers on every run.
pub struct Random(u64);

impl Random {
    pub fn new() -> Self {
        Self(RANDOM_SEED)
    }

    pub fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }

    /// 0 to 1, in hundredths.
    pub fn share(&mut self) -> f32 {
        self.below(101) as f32 / 100.0
    }

    /// R, N or 1st to 7th.
    pub fn gear(&mut self) -> Gear {
        match self.below(9) {
            0 => Gear::Reverse,
            1 => Gear::Neutral,
            n => Gear::Forward(n as u8 - 1),
        }
    }
}

/// A forward gear, from its slowest to its fastest.
pub const fn gear_spec(speeds_m_s: (f32, f32), rpms: (f32, f32)) -> GearSpec {
    GearSpec {
        min_speed_m_s: speeds_m_s.0,
        max_speed_m_s: speeds_m_s.1,
        min_rpm: rpms.0,
        max_rpm: rpms.1,
        torque_multiplier: 1.0,
    }
}

/// Stopped, in neutral. `rpm_range`: idle and max.
pub fn car_with(gears: &[GearSpec], rpm_range: (f32, f32)) -> Car {
    let mut car = Car::default();
    car.engine.spec = EngineSpec {
        idle_rpm: rpm_range.0,
        max_rpm: rpm_range.1,
        ..EngineSpec::default()
    };
    car.drivetrain.gearbox.gears = gears.to_vec();
    car
}

pub fn pedal(position: f32) -> i32 {
    AxisRange::PEDAL.value_at(position)
}

/// The controls after one tick.
pub fn controls_with(raw: &RawControls) -> Controls {
    let mut controls = Controls::default();
    controls.update(raw, Instant::now());
    controls
}

/// No gears.
pub fn car_at(speed_m_s: f32) -> Car {
    let mut car = Car::default();
    car.motion.speed_m_s = speed_m_s;
    car
}

/// The H-shifter's gates with the lever in `gear`.
pub fn gates_in(gear: Gear) -> Option<[i32; MAX_SHIFTER_GATES]> {
    let mut gates = [0; MAX_SHIFTER_GATES];
    match gear {
        Gear::Neutral => {}
        Gear::Reverse => gates[0] = 1,
        Gear::Forward(gear) => gates[usize::from(gear)] = 1,
    }
    Some(gates)
}

/// Everything released, the lever in `gear`.
pub fn lever_at(gear: Gear) -> RawControls {
    RawControls {
        shifter: gates_in(gear),
        ..RawControls::default()
    }
}

/// A lever that counts at once, without waiting for it to settle.
pub fn controls_with_instant_lever() -> Controls {
    let mut controls = Controls::default();
    controls.shifter.min_time_pressed = Duration::ZERO;
    controls
}

/// Stands in for a shifter: the lever's gear, picked by the paddles while the up paddle is held.
pub struct LeverOrPaddle;

impl Shifter for LeverOrPaddle {
    type Position = Selection;

    fn update(&mut self, input: &ShifterInput, _: Instant) -> Selection {
        Selection {
            gear: gear_in(input.controls.shifter.pressed()),
            source: if input.controls.paddle_up.pressed() {
                Source::Paddles
            } else {
                Source::Lever
            },
        }
    }

    fn restart(&mut self, _: Selection) {}
}

/// Works a shifter by hand.
pub struct Driver {
    controls: Controls,
    now: Instant,
}

impl Driver {
    pub fn new() -> Self {
        Self {
            controls: Controls::default(),
            now: Instant::now(),
        }
    }

    /// Holds the controls for 100 ms: the shifter's position at the end.
    pub fn hold<S: Shifter>(
        &mut self,
        shifter: &mut S,
        raw: &RawControls,
        car: &Car,
    ) -> S::Position {
        let config = DrivetrainConfig::default();
        let mut tick_after = |time| {
            self.now += time;
            self.controls.update(raw, self.now);
            shifter.update(
                &ShifterInput {
                    controls: &self.controls,
                    car,
                    config: &config,
                    menu_open: false,
                },
                self.now,
            )
        };
        tick_after(Duration::ZERO);
        tick_after(Duration::from_millis(100))
    }
}

/// A drive through the whole drivetrain. The lever counts at once, and its gear is the paddles'
/// while the up paddle is held.
pub struct Drive {
    pub control: DrivetrainControl,
    pub car: Car,
    pub raw: RawControls,
    controls: Controls,
    now: Instant,
}

impl Drive {
    pub const TICK: Duration = Duration::from_millis(10);

    /// In neutral, everything released.
    pub fn new(config: DrivetrainConfig, car: Car) -> Self {
        let mut drive = Self {
            control: DrivetrainControl::new(config, Box::new(LeverOrPaddle)),
            car,
            raw: lever_at(Gear::Neutral),
            controls: controls_with_instant_lever(),
            now: Instant::now(),
        };
        drive.tick();
        drive
    }

    /// Gears go in without waiting for the engine.
    pub fn without_rev_match(mut config: DrivetrainConfig, car: Car) -> Self {
        config.rev_match.enabled = false;
        Self::new(config, car)
    }

    pub fn lever(&mut self, gear: Gear) -> &mut Self {
        self.raw.shifter = gates_in(gear);
        self
    }

    pub fn clutch(&mut self, position: f32) -> &mut Self {
        self.raw.clutch = pedal(position);
        self
    }

    pub fn throttle(&mut self, position: f32) -> &mut Self {
        self.raw.throttle = pedal(position);
        self
    }

    pub fn brake(&mut self, position: f32) -> &mut Self {
        self.raw.brake = pedal(position);
        self
    }

    /// Whose gear it is from now on.
    pub fn source(&mut self, source: Source) -> &mut Self {
        self.raw.paddle_up = i32::from(source == Source::Paddles);
        self
    }

    pub fn speed(&mut self, speed_m_s: f32) -> &mut Self {
        self.car.motion.speed_m_s = speed_m_s;
        self
    }

    pub fn tick(&mut self) -> Decision {
        self.now += Self::TICK;
        self.controls.update(&self.raw, self.now);
        self.control
            .update(&self.controls, &mut self.car, false, self.now)
    }

    /// The decision after this long.
    pub fn hold(&mut self, ms: u64) -> Decision {
        let ticks = Duration::from_millis(ms).div_duration_f32(Self::TICK) as u32;
        (0..ticks)
            .map(|_| self.tick())
            .last()
            .expect("at least a tick")
    }

    pub fn engine_state(&self) -> EngineState {
        self.car.engine.simulated.state()
    }

    /// Long enough ago for a throttle start.
    pub fn stall_engine(&mut self) {
        for _ in 0..2 {
            self.car.engine.simulated.update(
                Some(StallCause::StoppedInGear),
                false,
                &Controls::default(),
                false,
                ClutchMode::Assisted,
                self.now,
            );
            self.now += Duration::from_secs(2);
        }
        assert!(matches!(self.engine_state(), EngineState::Off { .. }));
    }
}
