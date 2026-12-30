//! Gears refused for the car's speed.

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::control::DrivetrainConfig;
use dryverpunk_input::gearbox::refusal::{RefusalConfig, Refused};
use dryverpunk_input::gearbox::shifter::Source;

mod common;
use common::Drive;
use common::avenger::car;

const FIRST: Gear = Gear::Forward(1);
const SECOND: Gear = Gear::Forward(2);
const THIRD: Gear = Gear::Forward(3);

fn drive(over_rev_guard: bool) -> Drive {
    let config = DrivetrainConfig {
        refusal: RefusalConfig {
            over_rev_guard,
            ..RefusalConfig::default()
        },
        ..DrivetrainConfig::default()
    };
    Drive::without_rev_match(config, car())
}

#[test]
fn a_lever_gear_waits_for_the_clutch_once_the_car_is_slower() {
    let mut drive = drive(false);
    let decision = drive.speed(24.0).lever(FIRST).tick();
    assert_eq!(decision.refused, Some(Refused::OverRev));
    assert_eq!(decision.game_gear, None);
    assert_eq!(drive.car.drivetrain.gearbox.current_gear, Gear::Neutral);

    assert_eq!(drive.speed(10.0).hold(1000).refused, Some(Refused::OverRev));
    assert_eq!(drive.clutch(1.0).tick().refused, None);
    let decision = drive.clutch(0.0).tick();
    assert_eq!((decision.refused, decision.game_gear), (None, Some(FIRST)));
}

#[test]
fn the_clutch_does_not_help_while_the_car_is_too_fast() {
    let mut drive = drive(false);
    let decision = drive.speed(24.0).clutch(1.0).lever(FIRST).hold(100);
    assert_eq!(decision.refused, Some(Refused::OverRev));
    assert_eq!(drive.clutch(0.0).tick().refused, Some(Refused::OverRev));
}

#[test]
fn another_gear_goes_in_after_a_refused_one() {
    let mut drive = drive(false);
    assert!(drive.speed(24.0).lever(FIRST).tick().refused.is_some());
    assert_eq!(drive.lever(THIRD).tick().game_gear, Some(THIRD));
}

#[test]
fn a_paddle_gear_goes_in_once_the_car_is_slow_enough() {
    let mut drive = drive(false);
    drive.source(Source::Paddles).speed(24.0).lever(FIRST);
    assert_eq!(drive.tick().refused, Some(Refused::OverRev));
    assert_eq!(drive.speed(10.0).tick().game_gear, Some(FIRST));
}

#[test]
fn a_gear_already_in_stays_in() {
    let mut drive = drive(true);
    assert_eq!(drive.speed(10.0).lever(FIRST).tick().refused, None);
    let decision = drive.speed(30.0).tick();
    assert_eq!((decision.refused, decision.game_gear), (None, Some(FIRST)));
}

#[test]
fn the_guard_refuses_a_downshift_sooner_than_an_upshift() {
    // 2nd ends at 22 m/s.
    for (last_gear, refused) in [(THIRD, Some(Refused::OverRev)), (FIRST, None)] {
        let mut drive = drive(true);
        drive.speed(10.0).lever(last_gear).tick();
        // Through neutral: the last gear counts.
        drive.speed(25.0).lever(Gear::Neutral).tick();
        assert_eq!(drive.lever(SECOND).tick().refused, refused, "{last_gear:?}");
    }
}

#[test]
fn reverse_is_refused_while_rolling_forward() {
    for (speed_m_s, refused) in [
        (5.8, Some(Refused::RollingForward)),
        (0.5, None),
        (-5.8, None),
    ] {
        let decision = drive(false).speed(speed_m_s).lever(Gear::Reverse).tick();
        assert_eq!(decision.refused, refused, "{speed_m_s} m/s");
    }
}
