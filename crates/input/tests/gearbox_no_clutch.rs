//! The lever moved without the clutch.

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::control::DrivetrainConfig;
use dryverpunk_input::gearbox::refusal::{RefusalConfig, Refused};
use dryverpunk_input::gearbox::shifter::Source;

mod common;
use common::Drive;
use common::avenger::car;

const THIRD: Gear = Gear::Forward(3);

/// In neutral at a speed that 2nd to 4th fit.
fn drive(lever_needs_clutch: bool) -> Drive {
    let config = DrivetrainConfig {
        refusal: RefusalConfig {
            lever_needs_clutch,
            ..RefusalConfig::default()
        },
        ..DrivetrainConfig::default()
    };
    let mut drive = Drive::without_rev_match(config, car());
    drive.speed(24.0);
    drive
}

#[test]
fn a_gear_stays_out_until_the_clutch_is_pressed() {
    let mut drive = drive(true);
    let decision = drive.lever(THIRD).tick();
    assert_eq!(decision.refused, Some(Refused::NoClutch));
    assert_eq!(decision.game_gear, None);
    assert_eq!(drive.car.drivetrain.gearbox.current_gear, Gear::Neutral);
    assert_eq!(drive.hold(5000).refused, Some(Refused::NoClutch));

    assert_eq!(drive.clutch(1.0).tick().refused, None);
    let decision = drive.clutch(0.0).hold(1000);
    assert_eq!((decision.refused, decision.game_gear), (None, Some(THIRD)));
}

#[test]
fn neutral_or_a_paddle_ends_it() {
    let mut drive = drive(true);
    assert!(drive.lever(THIRD).tick().refused.is_some());
    assert_eq!(drive.lever(Gear::Neutral).tick().refused, None);
    assert!(drive.lever(THIRD).tick().refused.is_some());
    assert_eq!(drive.source(Source::Paddles).tick().refused, None);
}

#[test]
fn a_clutch_press_just_before_counts() {
    for (ms, refused) in [(390, None), (410, Some(Refused::NoClutch))] {
        let mut drive = drive(true);
        drive.clutch(1.0).tick();
        drive.clutch(0.0).hold(ms);
        // The tick with the lever's move is one more.
        assert_eq!(drive.lever(THIRD).tick().refused, refused, "{ms} ms");
    }
}

#[test]
fn matched_revs_go_in_without_the_clutch() {
    // 3rd needs 5,628 rpm at 24 m/s, 281 either way.
    for (rpm, refused) in [
        (Some(5628.0), None),
        (Some(5900.0), None),
        (Some(5355.0), None),
        (Some(5920.0), Some(Refused::NoClutch)),
        (Some(5335.0), Some(Refused::NoClutch)),
        (None, Some(Refused::NoClutch)),
    ] {
        let mut drive = drive(true);
        drive.car.engine.rpm = rpm;
        assert_eq!(drive.lever(THIRD).tick().refused, refused, "{rpm:?}");
    }
}

#[test]
fn revs_never_fit_at_walking_pace_or_at_the_engines_limits() {
    let config = RefusalConfig::default();
    let fit = |gear, speed_m_s, rpm| {
        let mut car = car();
        car.motion.speed_m_s = speed_m_s;
        car.engine.rpm = Some(rpm);
        car.gearbox().gear(gear).unwrap().revs_fit(&config)
    };
    assert!(fit(1, 3.1, 1461.0));
    assert!(!fit(1, 2.9, 1367.0));
    assert!(!fit(3, 4.0, 800.0), "below idle");
    assert!(!fit(1, 20.0, 8100.0), "over the limiter");
}

#[test]
fn it_is_only_for_the_lever_and_by_setting_or_strict_clutch() {
    let refused = |strict_clutch, lever_needs_clutch, source| {
        let mut drive = drive(lever_needs_clutch);
        drive.control.config.strict_clutch = strict_clutch;
        drive.source(source).lever(THIRD).tick().refused
    };
    assert_eq!(refused(false, false, Source::Lever), None);
    assert_eq!(refused(true, false, Source::Lever), Some(Refused::NoClutch));
    assert_eq!(refused(false, true, Source::Lever), Some(Refused::NoClutch));
    assert_eq!(refused(true, true, Source::Paddles), None);
}
