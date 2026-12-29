//! Shared by the gearbox tests.
#![allow(dead_code, reason = "each test file uses only some of it")]

pub mod avenger;

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox::{self as old, GearBands};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::control::DrivetrainConfig;
use dryverpunk_input::gearbox::engine::EngineState;
use dryverpunk_input::gearbox::input::{Controls, MAX_SHIFTER_GATES, RawControls};
use dryverpunk_input::gearbox::lever::gear_in;
use dryverpunk_input::gearbox::shifter::{Selection, Shifter, ShifterInput, Source};
use dryverpunk_input::gearbox::stall::StallConfig;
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

/// Stopped, in neutral. `rpm_range`: idle and max.
pub fn car_with(gears: &GearBands, rpm_range: (f32, f32)) -> Car {
    let mut car = Car::default();
    car.engine.spec = EngineSpec {
        idle_rpm: rpm_range.0,
        max_rpm: rpm_range.1,
        ..EngineSpec::default()
    };
    car.drivetrain.gearbox.gears = (0..gears.min_speeds.len())
        .map(|i| GearSpec {
            min_speed_m_s: gears.min_speeds[i],
            max_speed_m_s: gears.max_speeds[i],
            min_rpm: gears.min_rpms[i],
            max_rpm: gears.max_rpms[i],
            torque_multiplier: 1.0,
        })
        .collect();
    car
}

/// Each forward gear's, NaN for one that never stalls: the old rules take them as an input.
pub fn stall_speeds(car: &Car, controls: &Controls) -> Vec<f32> {
    (1..)
        .map_while(|gear| car.gearbox().gear(gear))
        .map(|gear| {
            gear.stall_speed_for(controls, &StallConfig::default())
                .unwrap_or(f32::NAN)
        })
        .collect()
}

/// No gears.
pub fn car_at(speed_m_s: f32) -> Car {
    let mut car = Car::default();
    car.motion.speed_m_s = speed_m_s;
    car
}

/// The old gearbox's, NaN where unknown.
pub fn limiter_speeds(gears: &GearBands, rpm_range: (f32, f32)) -> Vec<f32> {
    (1..=gears.min_speeds.len() as i32)
        .map(|gear| old::limiter_speed(gear, gears, rpm_range).unwrap_or(f32::NAN))
        .collect()
}

pub fn old_state(state: EngineState) -> old::EngineState {
    match state {
        EngineState::Running => old::EngineState::Running,
        EngineState::Stalling { .. } => old::EngineState::Stalling,
        EngineState::Off { .. } => old::EngineState::Off,
        EngineState::Cranking { .. } => old::EngineState::Cranking,
    }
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
