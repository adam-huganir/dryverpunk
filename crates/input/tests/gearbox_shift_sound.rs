//! The gear-change sounds against the old gearbox's.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox::{self as old, StallCause};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::ClutchMode;
use dryverpunk_input::gearbox::control::{DrivetrainConfig, DrivetrainControl};
use dryverpunk_input::gearbox::engine::EngineState;
use dryverpunk_input::gearbox::input::Controls;
use dryverpunk_input::gearbox::paddles::{Paddles, PaddlesConfig};
use dryverpunk_input::gearbox::shift_sound::{ShiftCue, ShiftCues};
use dryverpunk_input::gearbox::shifter::{Selection, Source, Step};
use dryverpunk_logic::car::GearSpec;

const DRIVING_M_S: f32 = 10.0;

/// xorshift64
struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

fn code(gear: Gear) -> i32 {
    match gear {
        Gear::Neutral => -1,
        Gear::Reverse => 0,
        Gear::Forward(gear) => i32::from(gear),
    }
}

fn car_at(speed_m_s: f32) -> Car {
    let mut car = Car::default();
    car.motion.speed_m_s = speed_m_s;
    car
}

fn stall(car: &mut Car) {
    let start = Instant::now();
    for now in [start, start + Duration::from_secs(5)] {
        car.engine.simulated.update(
            Some(StallCause::StoppedInGear),
            false,
            false,
            false,
            ClutchMode::Assisted,
            now,
        );
    }
    assert!(matches!(
        car.engine.simulated.state(),
        EngineState::Off { .. }
    ));
}

/// What sounds as `gear` goes in.
fn put_in(cues: &mut ShiftCues, gear: Gear, car: &mut Car) -> Option<ShiftCue> {
    car.drivetrain.gearbox.current_gear = gear;
    cues.update(car)
}

#[test]
fn the_sounds_are_the_same() {
    let mut cues = ShiftCues::new(Gear::Neutral);
    let mut old_cues = old::ShiftCues::default();
    old_cues.update(Some(-1));
    let mut car = car_at(DRIVING_M_S);
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let (mut ups, mut downs, mut without_exhaust) = (0, 0, 0);

    for tick in 0..500_000 {
        if random.below(10) == 0 {
            car.drivetrain.gearbox.current_gear = match random.below(10) {
                0..=3 => Gear::Neutral,
                4 => Gear::Reverse,
                _ => Gear::Forward(1 + random.below(7) as u8),
            };
        }
        if random.below(30) == 0 {
            car.motion.speed_m_s = random.below(200) as f32 / 10.0 - 5.0;
        }
        let gear = car.drivetrain.gearbox.current_gear;
        // New: neutral at a standstill starts over.
        if gear == Gear::Neutral && car.motion.speed_m_s.abs() < 0.3 {
            old_cues = old::ShiftCues::default();
        }

        let cue = cues.update(&car);
        let old_cue = old_cues.update(Some(code(gear)));
        assert_eq!(
            cue.map(|cue| (cue.direction == Step::Up, code(cue.gear), cue.with_exhaust)),
            old_cue.map(|cue| (cue.up, cue.gear, cue.from_gear)),
            "tick {tick}, {gear:?}, {:?}",
            car.motion
        );
        if let Some(cue) = cue {
            ups += u32::from(cue.direction == Step::Up);
            downs += u32::from(cue.direction == Step::Down);
            without_exhaust += u32::from(!cue.with_exhaust);
        }
    }
    println!("up {ups}, down {downs}, without the exhaust {without_exhaust}");
    assert!([ups, downs, without_exhaust].iter().all(|n| *n > 50));
}

#[test]
fn a_gear_picked_at_a_standstill_sounds_like_the_first() {
    let mut cues = ShiftCues::new(Gear::Forward(3));
    let first = |direction, gear| {
        Some(ShiftCue {
            direction,
            gear,
            with_exhaust: false,
        })
    };
    let mut car = car_at(0.0);
    assert_eq!(put_in(&mut cues, Gear::Neutral, &mut car), None);
    assert_eq!(
        put_in(&mut cues, Gear::Forward(1), &mut car),
        first(Step::Up, Gear::Forward(1))
    );
    assert_eq!(put_in(&mut cues, Gear::Neutral, &mut car), None);
    assert_eq!(
        put_in(&mut cues, Gear::Reverse, &mut car),
        first(Step::Down, Gear::Reverse)
    );
}

#[test]
fn neutral_on_the_move_remembers_the_gear() {
    let mut cues = ShiftCues::new(Gear::Forward(3));
    let mut car = car_at(DRIVING_M_S);
    assert_eq!(put_in(&mut cues, Gear::Neutral, &mut car), None);
    assert_eq!(
        put_in(&mut cues, Gear::Forward(2), &mut car),
        Some(ShiftCue {
            direction: Step::Down,
            gear: Gear::Forward(2),
            with_exhaust: true,
        })
    );
}

#[test]
fn a_dead_engine_has_no_exhaust() {
    let mut cues = ShiftCues::new(Gear::Forward(1));
    let mut car = car_at(DRIVING_M_S);
    stall(&mut car);
    assert_eq!(
        put_in(&mut cues, Gear::Forward(2), &mut car),
        Some(ShiftCue {
            direction: Step::Up,
            gear: Gear::Forward(2),
            with_exhaust: false,
        })
    );
}

#[test]
fn the_control_sounds_a_paddle_shift_once() {
    let mut control = DrivetrainControl::new(
        DrivetrainConfig::default(),
        Box::new(Paddles::new(PaddlesConfig::default(), None)),
    );
    let mut car = car_at(DRIVING_M_S);
    car.drivetrain.gearbox.gears = [(0.0, 14.0), (5.0, 22.0), (9.0, 30.0)]
        .map(|(min_speed_m_s, max_speed_m_s)| GearSpec {
            min_speed_m_s,
            max_speed_m_s,
            min_rpm: 4500.0,
            max_rpm: 6600.0,
            torque_multiplier: 1.0,
        })
        .to_vec();
    let second = Selection {
        gear: Gear::Forward(2),
        source: Source::Paddles,
    };
    control.restart(second, &mut car);
    let mut now = Instant::now();
    let mut cue = |paddle_up| {
        now += Duration::from_millis(16);
        let controls = Controls {
            paddle_up,
            throttle: 0.5,
            ..Controls::default()
        };
        control.update(&controls, &mut car, now).shift_cue
    };

    assert_eq!(cue(false), None, "the gear already in");
    assert_eq!(
        cue(true),
        Some(ShiftCue {
            direction: Step::Up,
            gear: Gear::Forward(3),
            with_exhaust: true,
        })
    );
    assert_eq!(cue(true), None);
}
