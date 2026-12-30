//! The gear-change sounds.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::ClutchMode;
use dryverpunk_input::gearbox::control::{DrivetrainConfig, DrivetrainControl};
use dryverpunk_input::gearbox::engine::EngineState;
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::paddles::{Paddles, PaddlesConfig};
use dryverpunk_input::gearbox::shift_sound::{ShiftCue, ShiftCues};
use dryverpunk_input::gearbox::shifter::{Selection, Source, Step};
use dryverpunk_input::gearbox::stall::StallCause;
use dryverpunk_logic::car::GearSpec;

mod common;
use common::{TICK, car_at};

const DRIVING_M_S: f32 = 10.0;

fn stall(car: &mut Car) {
    let start = Instant::now();
    for now in [start, start + Duration::from_secs(5)] {
        car.engine.simulated.update(
            Some(StallCause::StoppedInGear),
            false,
            &Controls::default(),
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
fn a_gear_sounds_once_and_up_or_down_from_the_last_one() {
    for (last_gear, gear, direction) in [
        (Gear::Forward(1), Gear::Forward(2), Step::Up),
        (Gear::Forward(5), Gear::Forward(7), Step::Up),
        (Gear::Forward(4), Gear::Forward(3), Step::Down),
        (Gear::Forward(1), Gear::Reverse, Step::Down),
        (Gear::Reverse, Gear::Forward(1), Step::Up),
    ] {
        for through_neutral in [false, true] {
            let mut cues = ShiftCues::new(last_gear);
            let mut car = car_at(DRIVING_M_S);
            if through_neutral {
                assert_eq!(put_in(&mut cues, Gear::Neutral, &mut car), None);
            }
            let cue = put_in(&mut cues, gear, &mut car);
            assert_eq!(
                cue,
                Some(ShiftCue {
                    direction,
                    gear,
                    with_exhaust: true,
                }),
                "from {last_gear:?}, through neutral {through_neutral}"
            );
            assert_eq!(put_in(&mut cues, gear, &mut car), None);
        }
    }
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
    let mut controls = Controls::default();
    let mut now = Instant::now();
    let mut cue = |paddle_up| {
        now += TICK;
        let raw = RawControls {
            paddle_up: i32::from(paddle_up),
            throttle: AxisRange::PEDAL.value_at(0.5),
            ..RawControls::default()
        };
        controls.update(&raw, now);
        control.update(&controls, &mut car, false, now).shift_cue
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
