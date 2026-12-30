//! The buzz for a refused gear.

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::control::DrivetrainConfig;
use dryverpunk_input::gearbox::refusal::RefusalConfig;
use dryverpunk_input::gearbox::shifter::Source;

mod common;
use common::Drive;
use common::avenger::car;

const FIRST: Gear = Gear::Forward(1);
const THIRD: Gear = Gear::Forward(3);

/// In neutral, too fast for 1st and not for 3rd.
fn drive(strict_clutch: bool) -> Drive {
    let config = DrivetrainConfig {
        strict_clutch,
        refusal: RefusalConfig {
            lever_needs_clutch: true,
            ..RefusalConfig::default()
        },
        ..DrivetrainConfig::default()
    };
    let mut drive = Drive::without_rev_match(config, car());
    drive.speed(24.0);
    drive
}

#[test]
fn a_gear_too_low_for_the_speed_buzzes_at_once() {
    let mut drive = drive(false);
    assert!(drive.lever(FIRST).tick().refusal_buzz);
    assert!(drive.lever(Gear::Neutral).hold(1000).refused.is_none());

    drive.control.config.refusal.lever_needs_clutch = false;
    assert!(drive.lever(FIRST).tick().refusal_buzz);
    assert!(drive.hold(340).refusal_buzz);
    assert!(!drive.tick().refusal_buzz);
    assert!(!drive.hold(2000).refusal_buzz);
}

#[test]
fn with_the_clutch_pressed_it_buzzes_as_the_pedal_comes_up() {
    let mut drive = drive(false);
    assert!(!drive.clutch(1.0).lever(FIRST).hold(500).refusal_buzz);
    assert!(drive.clutch(0.0).tick().refusal_buzz);
}

#[test]
fn it_stops_when_the_lever_leaves_the_gear() {
    let mut drive = drive(false);
    assert!(drive.lever(FIRST).hold(100).refusal_buzz);
    assert!(!drive.lever(Gear::Neutral).tick().refusal_buzz);
}

#[test]
fn a_gear_without_the_clutch_buzzes_after_a_moment() {
    let mut drive = drive(false);
    drive.lever(THIRD).tick();
    assert!(!drive.hold(190).refusal_buzz);
    assert!(drive.tick().refusal_buzz);
    assert!(drive.hold(340).refusal_buzz);
    assert!(!drive.tick().refusal_buzz);
}

#[test]
fn the_clutch_in_time_saves_the_buzz() {
    let mut drive = drive(false);
    drive.lever(THIRD).hold(150);
    drive.clutch(1.0).tick();
    for _ in 0..100 {
        assert!(!drive.tick().refusal_buzz);
    }
}

#[test]
fn strict_clutch_stalls_instead_of_buzzing_for_the_clutch() {
    let mut drive = drive(true);
    drive.lever(THIRD);
    for _ in 0..100 {
        assert!(!drive.tick().refusal_buzz);
    }
    assert!(!drive.car.engine.simulated.running());
}

#[test]
fn the_paddles_never_buzz() {
    let mut drive = drive(false);
    drive.source(Source::Paddles).lever(FIRST);
    for _ in 0..100 {
        let decision = drive.tick();
        assert!(decision.refused.is_some() && !decision.refusal_buzz);
    }
}
