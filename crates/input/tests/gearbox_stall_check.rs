//! What stalls the engine.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::{ClutchMode, SlipState};
use dryverpunk_input::gearbox::input::RawControls;
use dryverpunk_input::gearbox::refusal::Refused;
use dryverpunk_input::gearbox::stall::{StallCause, StallCheck, StallConfig, StallInput};

mod common;
use common::avenger::car;
use common::{Random, controls_with, pedal};

const ALL_MODES: [ClutchMode; 3] = [
    ClutchMode::Assisted,
    ClutchMode::Strict,
    ClutchMode::DualClutch,
];
const SPEED: Option<StallCause> = Some(StallCause::Speed);
const STOPPED_IN_GEAR: Option<StallCause> = Some(StallCause::StoppedInGear);
const WRONG_WAY: Option<StallCause> = Some(StallCause::WrongWay);

struct Check {
    stall_check: StallCheck,
    clutch_mode: ClutchMode,
    refused: Option<Refused>,
    car: Car,
    raw: RawControls,
    start: Instant,
}

impl Check {
    /// Everything released.
    fn new(clutch_mode: ClutchMode, gear: Gear, speed_m_s: f32) -> Self {
        let mut car = car();
        car.motion.speed_m_s = speed_m_s;
        car.drivetrain.gearbox.current_gear = gear;
        Self {
            stall_check: StallCheck::default(),
            clutch_mode,
            refused: None,
            car,
            raw: RawControls::default(),
            start: Instant::now(),
        }
    }

    fn throttle(mut self, position: f32) -> Self {
        self.raw.throttle = pedal(position);
        self
    }

    fn brake(mut self, position: f32) -> Self {
        self.raw.brake = pedal(position);
        self
    }

    fn clutch_pressed(mut self) -> Self {
        self.car.drivetrain.clutch.disengaged_by_pedal = true;
        self
    }

    fn slip(mut self, slip_state: SlipState) -> Self {
        self.car.drivetrain.clutch.slip_state = Some(slip_state);
        self
    }

    fn cause(&mut self) -> Option<StallCause> {
        self.cause_at(0)
    }

    fn cause_at(&mut self, ms: u64) -> Option<StallCause> {
        self.stall_check.update(
            &StallInput {
                refused: self.refused,
                clutch_mode: self.clutch_mode,
                controls: &controls_with(&self.raw),
                car: &self.car,
            },
            &StallConfig::default(),
            self.start + Duration::from_millis(ms),
        )
    }
}

fn assisted(gear: Gear, speed_m_s: f32) -> Check {
    Check::new(ClutchMode::Assisted, gear, speed_m_s)
}

fn strict(gear: Gear, speed_m_s: f32) -> Check {
    Check::new(ClutchMode::Strict, gear, speed_m_s)
}

const FIRST: Gear = Gear::Forward(1);
const SECOND: Gear = Gear::Forward(2);
const THIRD: Gear = Gear::Forward(3);

#[test]
fn a_gear_from_2nd_up_stalls_when_too_slow() {
    for (gear, speed_m_s, throttle, cause) in [
        (SECOND, 2.6, 0.0, SPEED),
        (SECOND, 2.7, 0.0, None),
        (THIRD, 7.3, 0.0, SPEED),
        (THIRD, 7.4, 0.0, None),
        // The throttle pushes from idle.
        (THIRD, 7.3, 1.0, None),
        (THIRD, 5.9, 1.0, SPEED),
        (FIRST, 0.0, 0.0, None),
        (Gear::Reverse, 0.0, 0.0, None),
        (Gear::Neutral, 0.0, 0.0, None),
    ] {
        for (clutch_mode, cause) in [
            (ClutchMode::Assisted, cause),
            (ClutchMode::Strict, cause),
            (ClutchMode::DualClutch, None),
        ] {
            assert_eq!(
                Check::new(clutch_mode, gear, speed_m_s)
                    .throttle(throttle)
                    .cause(),
                cause,
                "{gear:?} at {speed_m_s} m/s, throttle {throttle}, {clutch_mode:?}"
            );
        }
    }
}

#[test]
fn rolling_against_the_gear_stalls_it() {
    for (gear, speed_m_s, cause) in [
        (FIRST, -1.1, WRONG_WAY),
        (FIRST, -0.9, None),
        (THIRD, -5.0, WRONG_WAY),
        (Gear::Reverse, 1.1, WRONG_WAY),
        (Gear::Reverse, 0.9, None),
        (Gear::Reverse, -5.0, None),
        (Gear::Neutral, -5.0, None),
    ] {
        let at = format!("{gear:?} at {speed_m_s} m/s");
        assert_eq!(assisted(gear, speed_m_s).cause(), cause, "{at}");
        assert_eq!(strict(gear, speed_m_s).cause(), cause, "{at}");
    }
}

#[test]
fn an_open_clutch_does_not_stall() {
    for (gear, speed_m_s) in [(THIRD, 2.0), (FIRST, -5.0), (FIRST, 0.0)] {
        let mut check = strict(gear, speed_m_s).brake(0.5).clutch_pressed();
        assert_eq!(check.cause(), None, "{gear:?} at {speed_m_s} m/s");
        let mut check = assisted(gear, speed_m_s);
        check.car.drivetrain.clutch.disengaged_automatically = true;
        assert_eq!(check.cause(), None, "{gear:?} at {speed_m_s} m/s");
    }
}

#[test]
fn a_shift_without_the_clutch_stalls_only_with_strict_clutch() {
    for (clutch_mode, refused, stalls) in [
        (ClutchMode::Strict, Refused::NoClutch, true),
        (ClutchMode::Assisted, Refused::NoClutch, false),
        (ClutchMode::Strict, Refused::OverRev, false),
        (ClutchMode::Strict, Refused::RollingForward, false),
    ] {
        let mut check = Check::new(clutch_mode, Gear::Neutral, 24.0);
        check.refused = Some(refused);
        assert_eq!(
            check.cause(),
            stalls.then_some(StallCause::NoClutch),
            "{refused:?}, {clutch_mode:?}"
        );
    }
}

#[test]
fn braking_to_a_stop_in_gear_stalls_with_strict_clutch() {
    for (gear, speed_m_s, cause) in [
        (FIRST, 2.4, STOPPED_IN_GEAR),
        (FIRST, 2.5, None),
        (THIRD, 7.3, STOPPED_IN_GEAR),
        (Gear::Reverse, -0.95, STOPPED_IN_GEAR),
        (Gear::Reverse, -1.05, None),
        (Gear::Neutral, 0.0, None),
    ] {
        let at = format!("{gear:?} at {speed_m_s} m/s");
        assert_eq!(strict(gear, speed_m_s).brake(0.3).cause(), cause, "{at}");
    }
    let mut handbrake = strict(FIRST, 1.0);
    handbrake.raw.handbrake = 1;
    assert_eq!(handbrake.cause(), STOPPED_IN_GEAR);

    assert_eq!(strict(FIRST, 1.0).cause(), None, "not braking");
    let mut hill_start = strict(FIRST, 1.0).brake(0.3).throttle(0.1);
    assert_eq!(hill_start.cause(), None);
    assert_eq!(assisted(FIRST, 1.0).brake(0.3).cause(), None);
    let mut paddles = Check::new(ClutchMode::DualClutch, FIRST, 1.0).brake(0.3);
    assert_eq!(paddles.cause(), None);
}

#[test]
fn held_still_in_gear_for_a_second_stalls_with_strict_clutch() {
    for (gear, speed_m_s) in [(FIRST, 0.0), (FIRST, 0.2), (Gear::Reverse, -0.2)] {
        let mut check = strict(gear, speed_m_s).throttle(1.0);
        assert_eq!(check.cause_at(0), None);
        assert_eq!(check.cause_at(990), None, "{gear:?}");
        assert_eq!(check.cause_at(1000), STOPPED_IN_GEAR, "{gear:?}");
    }
    for clutch_mode in [ClutchMode::Assisted, ClutchMode::DualClutch] {
        let mut check = Check::new(clutch_mode, FIRST, 0.0);
        check.cause_at(0);
        assert_eq!(check.cause_at(5000), None, "{clutch_mode:?}");
    }
}

#[test]
fn the_second_starts_over_once_the_car_moves_or_the_clutch_opens() {
    for change in [
        |car: &mut Car, on| car.motion.speed_m_s = if on { 0.4 } else { 0.0 },
        |car: &mut Car, on| car.drivetrain.clutch.disengaged_by_pedal = on,
        |car: &mut Car, on| {
            car.drivetrain.gearbox.current_gear = if on { Gear::Neutral } else { FIRST };
        },
    ] {
        let mut check = strict(FIRST, 0.0);
        check.cause_at(0);
        change(&mut check.car, true);
        check.cause_at(500);
        change(&mut check.car, false);
        check.cause_at(600);
        assert_eq!(check.cause_at(1590), None);
        assert_eq!(check.cause_at(1600), STOPPED_IN_GEAR);
    }
}

#[test]
fn spinning_wheels_keep_the_engine_alive() {
    // 3rd stalls at 800 rpm with the throttle. 365 over that, the wheels spin.
    for (rpm, cause) in [(1155.0, SPEED), (1175.0, None), (6000.0, None)] {
        let mut check = strict(THIRD, 24.0).throttle(1.0);
        assert_eq!(check.cause(), None);
        check.car.motion.speed_m_s = 3.0;
        check.car.engine.rpm = Some(rpm);
        assert_eq!(check.cause(), cause, "{rpm} rpm");
    }
    // Not from a gear that wasn't driving the wheels.
    let mut check = strict(THIRD, 3.0).throttle(1.0);
    check.car.engine.rpm = Some(6000.0);
    assert_eq!(check.cause(), SPEED);
}

#[test]
fn a_slipping_clutch_keeps_the_engine_alive_until_it_drags_it_down() {
    let slipping = SlipState {
        slipping: true,
        ..SlipState::default()
    };
    let near_stall = SlipState {
        engine_near_stall: true,
        ..slipping
    };
    let closed = SlipState::default();
    for (gear, speed_m_s, slip_state, cause) in [
        (THIRD, 2.0, slipping, None),
        (THIRD, 2.0, near_stall, SPEED),
        // The engine's own torque decides once it has closed.
        (THIRD, 2.0, closed, None),
        (FIRST, -5.0, slipping, None),
        (FIRST, -5.0, near_stall, WRONG_WAY),
        (FIRST, -5.0, closed, WRONG_WAY),
    ] {
        assert_eq!(
            assisted(gear, speed_m_s).slip(slip_state).cause(),
            cause,
            "{gear:?} at {speed_m_s} m/s, {slip_state:?}"
        );
    }
}

#[test]
fn an_engine_the_clutch_held_down_stalls_in_any_gear() {
    let stalled_engine = SlipState {
        stalled_engine: true,
        ..SlipState::default()
    };
    for clutch_mode in ALL_MODES {
        for gear in [FIRST, THIRD] {
            assert_eq!(
                Check::new(clutch_mode, gear, 18.0)
                    .slip(stalled_engine)
                    .cause(),
                Some(StallCause::Clutch),
                "{gear:?}, {clutch_mode:?}"
            );
        }
    }
}

#[test]
fn the_paddles_never_stall() {
    let mut random = Random::new();
    let mut check = Check::new(ClutchMode::DualClutch, Gear::Neutral, 0.0);
    for tick in 0..100_000 {
        if random.below(10) == 0 {
            check.car.drivetrain.gearbox.current_gear = random.gear();
        }
        if random.below(100) == 0 {
            check.car.motion.speed_m_s = random.share() * 50.0 - 10.0;
        }
        check.raw.throttle = pedal(random.share());
        check.raw.brake = pedal(random.share());
        check.raw.handbrake = random.below(2) as i32;
        check.car.engine.rpm = Some(800.0 + 7300.0 * random.share());
        check.car.drivetrain.clutch.disengaged_by_pedal = random.below(2) == 0;
        let cause = check.cause_at(tick * 16);
        assert_eq!(
            cause, None,
            "tick {tick}: {:?}, {:?}",
            check.car.motion, check.raw
        );
    }
}
