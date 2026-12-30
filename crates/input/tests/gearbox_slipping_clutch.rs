//! When the mod's own clutch works the gear.

use std::time::Instant;

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::clutch::{ClutchConfig, SlipState};
use dryverpunk_input::gearbox::control::{DrivetrainConfig, DrivetrainControl};
use dryverpunk_input::gearbox::input::{AxisRange, RawControls};
use dryverpunk_input::gearbox::shifter::Source;

mod common;
use common::avenger::{RANGE, car};
use common::{Drive, LeverOrPaddle, TICK, controls_with_instant_lever, lever_at};

const THIRD: Gear = Gear::Forward(3);

fn control(slips: bool) -> DrivetrainControl {
    let config = DrivetrainConfig {
        clutch: ClutchConfig {
            slips,
            ..ClutchConfig::default()
        },
        ..DrivetrainConfig::default()
    };
    DrivetrainControl::new(config, Box::new(LeverOrPaddle))
}

/// In 3rd at 24 m/s with the clutch slipping.
fn drive(source: Source) -> Drive {
    let mut config = DrivetrainConfig::default();
    config.clutch.slips = true;
    let mut drive = Drive::without_rev_match(config, car());
    drive.speed(24.0).source(source).lever(THIRD);
    drive
}

fn close(engagement: Option<f32>, expected: f32) -> bool {
    engagement.is_some_and(|engagement| (engagement - expected).abs() < 1e-3)
}

#[test]
fn the_pedal_decides_how_far_the_levers_gear_is_engaged() {
    let mut drive = drive(Source::Lever);
    for (pedal, engagement) in [(0.0, 1.0), (0.4, 0.75), (0.6, 0.25), (0.6915, 0.021)] {
        let decision = drive.clutch(pedal).tick();
        assert!(close(decision.clutch_engagement, engagement), "at {pedal}");
        assert_eq!(decision.game_gear, Some(THIRD), "at {pedal}");
    }
    // Under 0.02 it is open.
    for pedal in [0.6925, 1.0] {
        let decision = drive.clutch(pedal).tick();
        assert_eq!(decision.clutch_engagement, None, "at {pedal}");
        assert_eq!(decision.game_gear, None, "at {pedal}");
    }
}

#[test]
fn a_paddle_gear_is_the_games_until_the_pedal_slips_it() {
    let mut drive = drive(Source::Paddles);
    let decision = drive.tick();
    assert_eq!(decision.game_gear, Some(THIRD));
    assert_eq!(decision.clutch_engagement, None);

    assert!(close(drive.clutch(0.5).tick().clutch_engagement, 0.5));
    // It keeps the gear, until the next one.
    assert!(close(drive.clutch(0.0).hold(1000).clutch_engagement, 1.0));
    let decision = drive.lever(Gear::Forward(4)).tick();
    assert_eq!(decision.game_gear, Some(Gear::Forward(4)));
    assert_eq!(decision.clutch_engagement, None);
}

#[test]
fn a_pedal_let_up_in_one_tick_still_engages_a_paddle_gear() {
    let mut drive = drive(Source::Paddles);
    drive.clutch(1.0).tick();
    assert!(close(drive.clutch(0.0).tick().clutch_engagement, 1.0));
}

#[test]
fn a_gear_counts_as_slipping_until_the_game_tells() {
    let mut drive = drive(Source::Lever);
    drive.tick();
    assert!(drive.car.clutch().slipping());
    // Closed.
    drive.car.drivetrain.clutch.slip_state = Some(SlipState::default());
    drive.tick();
    assert!(!drive.car.clutch().slipping());
}

#[test]
fn it_only_engages_a_gear_that_drives_the_car() {
    let engaged = |change: fn(&mut Drive)| {
        let mut drive = drive(Source::Lever);
        drive.tick();
        change(&mut drive);
        drive.tick().clutch_engagement.is_some()
    };
    assert!(engaged(|_| {}));
    assert!(!engaged(|drive| {
        drive.lever(Gear::Neutral);
    }));
    assert!(!engaged(|drive| {
        drive.speed(-3.0).lever(Gear::Reverse);
    }));
    assert!(!engaged(|drive| {
        // Opened automatically.
        drive.brake(1.0);
    }));
    assert!(!engaged(Drive::stall_engine));
}

#[test]
fn a_held_car_stays_off_the_clutch() {
    let mut drive = drive(Source::Lever);
    drive.lever(Gear::Forward(1)).speed(0.0).brake(0.3);
    let decision = drive.clutch(0.6).hold(100);
    assert!(decision.holding);
    assert_eq!(decision.clutch_engagement, None);
}

#[test]
fn a_gear_waiting_for_the_engine_is_not_engaged() {
    let mut config = DrivetrainConfig::default();
    config.clutch.slips = true;
    let mut drive = Drive::new(config, car());
    drive.car.engine.rpm = Some(RANGE.0);
    let decision = drive.speed(24.0).lever(THIRD).tick();
    assert_eq!(decision.game_gear, None);
    assert_eq!(decision.clutch_engagement, None);
    let decision = drive.hold(500);
    assert_eq!(decision.game_gear, Some(THIRD));
    assert!(close(decision.clutch_engagement, 1.0));
}

/// Where the pedal is when 1st goes in, let up slowly from a stop.
fn pedal_when_first_goes_in(slips: bool) -> f32 {
    let mut control = control(slips);
    let mut car = car();
    let mut controls = controls_with_instant_lever();
    let mut now = Instant::now();
    (0..=100)
        .rev()
        .map(|percent| percent as f32 / 100.0)
        .find(|pedal| {
            now += TICK;
            let raw = RawControls {
                clutch: AxisRange::PEDAL.value_at(*pedal),
                ..lever_at(Gear::Forward(1))
            };
            controls.update(&raw, now);
            control.update(&controls, &mut car, false, now).game_gear == Some(Gear::Forward(1))
        })
        .expect("1st goes in")
}

#[test]
fn a_slipping_clutch_takes_the_gear_earlier() {
    let (slipping, open_or_closed) = (
        pedal_when_first_goes_in(true),
        pedal_when_first_goes_in(false),
    );
    assert!((0.67..0.7).contains(&slipping), "{slipping}");
    assert!((0.4..0.43).contains(&open_or_closed), "{open_or_closed}");
}

#[test]
fn a_dropped_clutch_slips_before_it_can_stall() {
    let mut control = control(true);
    let mut car = car();
    let mut controls = controls_with_instant_lever();
    let now = Instant::now();
    // 3rd at a speed that would stall it.
    car.motion.speed_m_s = 2.0;
    car.engine.rpm = Some(RANGE.0);
    let pressed = RawControls {
        clutch: AxisRange::PEDAL.value_at(1.0),
        ..lever_at(Gear::Forward(3))
    };
    controls.update(&pressed, now);
    control.update(&controls, &mut car, false, now);

    let released = lever_at(Gear::Forward(3));
    controls.update(&released, now + TICK);
    let decision = control.update(&controls, &mut car, false, now + TICK);
    assert!(car.engine.simulated.running());
    assert_eq!(decision.clutch_engagement, Some(1.0));
    assert!(car.clutch().slipping());
}
