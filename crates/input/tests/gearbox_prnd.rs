//! The PRND selector.

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::pedals::GamePedals;
use dryverpunk_input::gearbox::prnd::{Prnd, PrndConfig, PrndSelector};
use dryverpunk_input::gearbox::shifter::{Shifter, Step};

mod common;
use common::{Driver, car_at, controls_with, lever_at, pedal};

const CREEP_THROTTLE: f32 = 0.25;
const TOO_FAST_M_S: f32 = 10.0;

/// The position after pressing and releasing one paddle at this speed.
fn tap(selector: &mut PrndSelector, driver: &mut Driver, step: Step, speed_m_s: f32) -> Prnd {
    let raw = RawControls {
        paddle_up: i32::from(step == Step::Up),
        paddle_down: i32::from(step == Step::Down),
        ..RawControls::default()
    };
    let car = car_at(speed_m_s);
    let position = driver.hold(selector, &raw, &car);
    driver.hold(selector, &RawControls::default(), &car);
    position
}

#[test]
fn the_paddles_step_through_the_positions() {
    let mut selector = PrndSelector::new(PrndConfig::default());
    let mut driver = Driver::new();
    for (step, speed_m_s, position) in [
        (Step::Up, 0.0, Prnd::Drive),
        (Step::Up, 10.0, Prnd::Drive),
        (Step::Down, 10.0, Prnd::Neutral),
        // Reverse not while rolling forward.
        (Step::Down, 1.1, Prnd::Neutral),
        (Step::Down, 0.9, Prnd::Reverse),
        (Step::Up, -3.0, Prnd::Neutral),
        (Step::Down, -3.0, Prnd::Reverse),
        // Park only near a stop, either way, and out of it too.
        (Step::Down, -1.05, Prnd::Reverse),
        (Step::Down, -0.95, Prnd::Park),
        (Step::Down, 0.0, Prnd::Park),
        (Step::Up, 2.0, Prnd::Park),
        (Step::Up, 0.0, Prnd::Reverse),
    ] {
        assert_eq!(
            tap(&mut selector, &mut driver, step, speed_m_s),
            position,
            "{step:?} at {speed_m_s} m/s"
        );
    }
}

#[test]
fn the_lever_picks_reverse_neutral_and_drive() {
    let mut selector = PrndSelector::new(PrndConfig::default());
    let mut driver = Driver::new();
    let car = car_at(0.0);
    driver.hold(&mut selector, &lever_at(Gear::Neutral), &car);
    for (gear, position) in [
        (Gear::Forward(1), Prnd::Drive),
        (Gear::Neutral, Prnd::Neutral),
        (Gear::Forward(6), Prnd::Drive),
        (Gear::Reverse, Prnd::Reverse),
    ] {
        assert_eq!(
            driver.hold(&mut selector, &lever_at(gear), &car),
            position,
            "{gear:?}"
        );
    }
}

/// The game's pedals (accelerate, decelerate) in this position.
fn game_pedals(position: Prnd, speed_m_s: f32, (throttle, brake): (f32, f32)) -> (f32, f32) {
    let mut selector = PrndSelector::new(PrndConfig::default());
    selector.restart(position);
    let controls = controls_with(&RawControls {
        throttle: pedal(throttle),
        brake: pedal(brake),
        ..RawControls::default()
    });
    let pedals = selector.game_pedals(&controls, &car_at(speed_m_s));
    (pedals.accelerate, pedals.decelerate)
}

#[test]
fn each_position_uses_the_pedals_its_way() {
    for (position, speed_m_s, driver_pedals, expected) in [
        (Prnd::Drive, 5.0, (0.6, 0.0), (0.6, 0.0)),
        (Prnd::Drive, 5.0, (0.0, 0.8), (0.0, 0.8)),
        (Prnd::Drive, 0.0, (0.0, 0.8), (0.0, 0.0)),
        (Prnd::Reverse, -5.0, (0.6, 0.0), (0.0, 0.6)),
        (Prnd::Reverse, -5.0, (0.0, 0.5), (0.5, 0.0)),
        // No throttle in neutral, and nothing in park.
        (Prnd::Neutral, 5.0, (0.9, 0.4), (0.0, 0.4)),
        (Prnd::Park, 0.0, (0.9, 0.9), (0.0, 0.0)),
        // Creeping: 0.25 of throttle at a standstill, fading out at 1.5 m/s.
        (Prnd::Drive, 0.0, (0.0, 0.0), (0.25, 0.0)),
        (Prnd::Drive, 0.75, (0.0, 0.0), (0.125, 0.0)),
        (Prnd::Drive, 1.6, (0.0, 0.0), (0.0, 0.0)),
        (Prnd::Drive, -1.0, (0.0, 0.0), (0.25, 0.0)),
        (Prnd::Reverse, 0.0, (0.0, 0.0), (0.0, 0.25)),
        (Prnd::Reverse, -0.75, (0.0, 0.0), (0.0, 0.125)),
        (Prnd::Drive, 0.0, (0.1, 0.0), (0.25, 0.0)),
        (Prnd::Drive, 0.0, (0.0, 0.048), (0.25, 0.0)),
        (Prnd::Drive, 0.0, (0.0, 0.052), (0.0, 0.0)),
        (Prnd::Neutral, 0.0, (0.0, 0.0), (0.0, 0.0)),
    ] {
        let (accelerate, decelerate) = game_pedals(position, speed_m_s, driver_pedals);
        let near = |value: f32, expected: f32| (value - expected).abs() < 1e-3;
        assert!(
            near(accelerate, expected.0) && near(decelerate, expected.1),
            "{position:?} at {speed_m_s} m/s, {driver_pedals:?}: {accelerate}, {decelerate}"
        );
    }
}

#[test]
fn only_park_holds_the_handbrake() {
    let mut selector = PrndSelector::new(PrndConfig::default());
    for (position, holds) in [
        (Prnd::Park, true),
        (Prnd::Reverse, false),
        (Prnd::Neutral, false),
        (Prnd::Drive, false),
    ] {
        selector.restart(position);
        assert_eq!(selector.holds_handbrake(), holds, "{position:?}");
    }
}

#[test]
fn reverse_waits_for_the_car_to_slow_down() {
    let mut selector = PrndSelector::new(PrndConfig::default());
    let mut driver = Driver::new();
    let too_fast = car_at(TOO_FAST_M_S);
    let reverse = lever_at(Gear::Reverse);
    driver.hold(&mut selector, &lever_at(Gear::Neutral), &too_fast);
    assert_eq!(
        driver.hold(&mut selector, &reverse, &too_fast),
        Prnd::Neutral
    );
    assert_eq!(
        driver.hold(&mut selector, &reverse, &car_at(0.5)),
        Prnd::Reverse
    );
}

#[test]
fn a_refused_press_cancels_the_waiting_lever_move() {
    let mut selector = PrndSelector::new(PrndConfig::default());
    let mut driver = Driver::new();
    let too_fast = car_at(TOO_FAST_M_S);
    let reverse = lever_at(Gear::Reverse);
    driver.hold(&mut selector, &lever_at(Gear::Neutral), &too_fast);
    driver.hold(&mut selector, &reverse, &too_fast);
    let paddle_down = RawControls {
        paddle_down: 1,
        ..reverse
    };
    driver.hold(&mut selector, &paddle_down, &too_fast);
    assert_eq!(
        driver.hold(&mut selector, &reverse, &car_at(0.0)),
        Prnd::Neutral
    );
}

#[test]
fn a_reading_that_comes_back_is_not_a_lever_move() {
    let mut selector = PrndSelector::new(PrndConfig::default());
    let mut driver = Driver::new();
    let car = car_at(0.0);
    let in_gear = lever_at(Gear::Forward(1));
    driver.hold(&mut selector, &lever_at(Gear::Neutral), &car);
    assert_eq!(driver.hold(&mut selector, &in_gear, &car), Prnd::Drive);
    let paddle_down = RawControls {
        paddle_down: 1,
        ..in_gear
    };
    driver.hold(&mut selector, &paddle_down, &car);
    driver.hold(&mut selector, &RawControls::default(), &car);
    assert_eq!(driver.hold(&mut selector, &in_gear, &car), Prnd::Neutral);
}

#[test]
fn the_handbrake_stops_the_creep() {
    let mut selector = PrndSelector::new(PrndConfig::default());
    let car = car_at(0.0);
    for position in [Prnd::Drive, Prnd::Reverse] {
        selector.restart(position);
        let released = selector.game_pedals(&Controls::default(), &car);
        assert_eq!(
            released.accelerate.max(released.decelerate),
            CREEP_THROTTLE,
            "{position:?}"
        );
        let handbrake = RawControls {
            handbrake: 1,
            ..RawControls::default()
        };
        assert_eq!(
            selector.game_pedals(&controls_with(&handbrake), &car),
            GamePedals::default(),
            "{position:?}"
        );
    }
    selector.restart(Prnd::Drive);
    let both = RawControls {
        handbrake: 1,
        throttle: AxisRange::PEDAL.value_at(0.6),
        ..RawControls::default()
    };
    assert_eq!(
        selector.game_pedals(&controls_with(&both), &car).accelerate,
        0.6
    );
}

#[test]
fn engine_off_and_force_braking_stop_the_creep() {
    let mut selector = PrndSelector::new(PrndConfig::default());
    for position in [Prnd::Drive, Prnd::Reverse] {
        selector.restart(position);

        let mut engine_off = car_at(0.0);
        engine_off.engine.on = false;
        assert_eq!(
            selector.game_pedals(&Controls::default(), &engine_off),
            GamePedals::default(),
            "engine off in {position:?}"
        );

        let mut forced = car_at(0.0);
        forced.force_braking = true;
        assert_eq!(
            selector.game_pedals(&Controls::default(), &forced),
            GamePedals::default(),
            "force braking in {position:?}"
        );
    }
}

#[test]
fn it_starts_the_way_the_car_rolls() {
    assert_eq!(Prnd::starting_at(0.0), Prnd::Neutral);
    assert_eq!(Prnd::starting_at(1.0), Prnd::Neutral);
    assert_eq!(Prnd::starting_at(-1.0), Prnd::Neutral);
    assert_eq!(Prnd::starting_at(1.1), Prnd::Drive);
    assert_eq!(Prnd::starting_at(-1.1), Prnd::Reverse);
    assert_eq!(Prnd::after_autodrive(0.0), Prnd::Drive);
    assert_eq!(Prnd::after_autodrive(20.0), Prnd::Drive);
    assert_eq!(Prnd::after_autodrive(-1.1), Prnd::Reverse);
}
