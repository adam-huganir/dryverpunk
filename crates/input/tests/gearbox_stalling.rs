//! Stalling and restarting, through `DrivetrainControl`.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::{ClutchMode, SlipState};
use dryverpunk_input::gearbox::control::{Decision, DrivetrainConfig, DrivetrainControl};
use dryverpunk_input::gearbox::engine::{EngineState, StartedBy};
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::paddles::{Paddles, PaddlesConfig};
use dryverpunk_input::gearbox::refusal::Refused;
use dryverpunk_input::gearbox::shifter::{Selection, Source};
use dryverpunk_input::gearbox::stall::StallCause;

mod common;
use common::avenger::car;
use common::{
    Drive, LeverOrPaddle, TICK, car_with, controls_with_instant_lever, gates_in, gear_spec,
    lever_at,
};

fn control(strict_clutch: bool) -> DrivetrainControl {
    let mut config = DrivetrainConfig {
        strict_clutch,
        ..DrivetrainConfig::default()
    };
    // A gear would wait for the engine.
    config.rev_match.enabled = false;
    DrivetrainControl::new(config, Box::new(LeverOrPaddle))
}

/// Everything released.
fn driving(gear: Gear, speed_m_s: f32) -> Drive {
    let mut drive = Drive::without_rev_match(DrivetrainConfig::default(), car());
    drive.speed(speed_m_s).lever(gear);
    drive
}

#[test]
fn a_gear_too_high_stalls_unless_the_driver_saves_it() {
    // At 5 m/s 3rd is too slow and 2nd isn't.
    for (save, saved) in [
        (None, false),
        (Some((Gear::Forward(3), 1.0)), true),
        (Some((Gear::Forward(2), 0.0)), true),
        (Some((Gear::Neutral, 0.0)), true),
    ] {
        let mut drive = driving(Gear::Forward(3), 5.0);
        let decision = drive.tick();
        assert!(matches!(drive.engine_state(), EngineState::Stalling { .. }));
        assert_eq!(decision.game_gear, None);
        assert_eq!(drive.throttle(0.1).tick().throttle, 0.0);
        drive.throttle(0.0).hold(900);
        if let Some((gear, clutch)) = save {
            drive.lever(gear).clutch(clutch);
        }
        drive.hold(200);
        assert_eq!(drive.car.engine.simulated.running(), saved, "{save:?}");
    }
}

#[test]
fn letting_the_clutch_up_push_starts_a_rolling_car() {
    let (lever, paddles) = (Source::Lever, Source::Paddles);
    for (source, gear, speed_m_s, starts) in [
        // From 10 mph.
        (lever, Gear::Forward(1), 4.5, true),
        (lever, Gear::Forward(1), 4.4, false),
        // And from the gear's stall speed.
        (lever, Gear::Forward(3), 7.4, true),
        (lever, Gear::Forward(3), 7.3, false),
        (lever, Gear::Neutral, 20.0, false),
        (lever, Gear::Reverse, -20.0, false),
        // Refused.
        (lever, Gear::Forward(1), 24.0, false),
        (paddles, Gear::Forward(3), 20.0, false),
    ] {
        let mut drive = driving(gear, speed_m_s);
        drive.source(source).clutch(1.0).tick();
        drive.stall_engine();
        drive.tick();
        assert!(!drive.car.engine.simulated.running());
        drive.clutch(0.0).tick();
        assert_eq!(
            drive.car.engine.simulated.running(),
            starts,
            "{source:?}, {gear:?} at {speed_m_s} m/s"
        );
    }
}

#[test]
fn the_throttle_starts_the_engine_in_a_gear_that_pulls() {
    let (lever, paddles) = (Source::Lever, Source::Paddles);
    for (source, gear, speed_m_s, throttle, starts) in [
        (lever, Gear::Neutral, 0.0, 0.105, true),
        (lever, Gear::Neutral, 0.0, 0.095, false),
        (lever, Gear::Forward(1), 0.0, 1.0, true),
        (lever, Gear::Reverse, 0.0, 1.0, true),
        (lever, Gear::Forward(3), 5.9, 1.0, false),
        (lever, Gear::Forward(3), 6.1, 1.0, true),
        // They step down by themselves.
        (paddles, Gear::Forward(3), 0.0, 1.0, true),
    ] {
        for strict_clutch in [false, true] {
            let mut drive = driving(gear, speed_m_s);
            drive.control.config.strict_clutch = strict_clutch;
            drive.source(source).stall_engine();
            drive.throttle(throttle).tick();
            assert_eq!(
                matches!(drive.engine_state(), EngineState::Cranking { .. }),
                starts && (!strict_clutch || source == Source::Paddles),
                "{source:?}, {gear:?} at {speed_m_s} m/s, throttle {throttle}, \
                 strict clutch {strict_clutch}"
            );
        }
    }
}

#[test]
fn a_shift_without_the_clutch_stalls_until_restarted() {
    let mut control = control(true);
    let mut car = car();
    car.motion.speed_m_s = 25.0;
    let mut now = Instant::now();
    let mut controls = controls_with_instant_lever();
    let mut raw = RawControls {
        shifter: gates_in(Gear::Neutral),
        ..RawControls::default()
    };
    controls.update(&raw, now);
    control.update(&controls, &mut car, false, now);

    raw.shifter = gates_in(Gear::Forward(3));
    controls.update(&raw, now);
    let decision = control.update(&controls, &mut car, false, now);
    assert_eq!(decision.refused, Some(Refused::NoClutch));
    assert_eq!(
        car.engine.simulated.stall_cause(),
        Some(StallCause::NoClutch)
    );

    // `current_gear` is neutral now, which doesn't save it.
    now += Duration::from_millis(500);
    controls.update(&raw, now);
    control.update(&controls, &mut car, false, now);
    assert!(matches!(
        car.engine.simulated.state(),
        EngineState::Off { .. }
    ));
}

#[test]
fn another_car_starts_running() {
    let mut control = control(false);
    let mut car = car();
    let mut controls = controls_with_instant_lever();
    let now = Instant::now();
    let raw = RawControls {
        shifter: gates_in(Gear::Forward(3)),
        ..RawControls::default()
    };
    controls.update(&raw, now);
    control.update(&controls, &mut car, false, now);
    assert_ne!(car.engine.simulated.state(), EngineState::Running);

    let selection = Selection {
        gear: Gear::Forward(3),
        source: Source::Lever,
    };
    control.restart(selection, &mut car);
    assert_eq!(car.engine.simulated.state(), EngineState::Running);
}

/// Through a throttle start, from an engine that is off.
fn start_by_throttle(
    control: &mut DrivetrainControl,
    raw: &RawControls,
    car: &mut Car,
) -> Decision {
    let mut now = Instant::now();
    let mut controls = controls_with_instant_lever();
    let engine = &mut car.engine.simulated;
    let stall_cause = Some(StallCause::StoppedInGear);
    for _ in 0..2 {
        engine.update(
            stall_cause,
            false,
            &controls,
            false,
            ClutchMode::Assisted,
            now,
        );
        now += Duration::from_secs(2);
    }
    assert!(matches!(engine.state(), EngineState::Off { .. }));

    controls.update(raw, now);
    control.update(&controls, car, false, now);
    now += Duration::from_millis(500);
    controls.update(raw, now);
    let decision = control.update(&controls, car, false, now);
    assert_eq!(decision.started_by, Some(StartedBy::Throttle));
    now += TICK;
    controls.update(raw, now);
    control.update(&controls, car, false, now)
}

#[test]
fn a_throttle_start_leaves_the_lever_in_neutral() {
    let mut control = control(false);
    let mut car = car();
    let raw = RawControls {
        throttle: AxisRange::PEDAL.value_at(1.0),
        shifter: gates_in(Gear::Neutral),
        ..RawControls::default()
    };
    let decision = start_by_throttle(&mut control, &raw, &mut car);
    assert_eq!(decision.selection.gear, Gear::Neutral);
    assert_eq!(decision.game_gear, None);
}

#[test]
fn a_throttle_start_keeps_the_paddles_gear() {
    for gear in [Gear::Neutral, Gear::Reverse, Gear::Forward(1)] {
        let mut control = DrivetrainControl::new(
            DrivetrainConfig::default(),
            Box::new(Paddles::new(PaddlesConfig::default(), None)),
        );
        let mut car = car();
        let selection = Selection {
            gear,
            source: Source::Paddles,
        };
        control.restart(selection, &mut car);
        let raw = RawControls {
            throttle: AxisRange::PEDAL.value_at(1.0),
            ..RawControls::default()
        };
        let decision = start_by_throttle(&mut control, &raw, &mut car);
        assert_eq!(decision.selection.gear, gear);
        assert_eq!(
            decision.game_gear,
            Some(gear).filter(|gear| *gear != Gear::Neutral)
        );
    }
}

/// Holds the controls for `time`, one tick at a time.
fn hold(
    control: &mut DrivetrainControl,
    raw: &RawControls,
    controls: &mut Controls,
    car: &mut Car,
    now: &mut Instant,
    time: Duration,
) {
    let end = *now + time;
    while *now < end {
        *now += TICK;
        controls.update(raw, *now);
        control.update(controls, car, false, *now);
    }
}

#[test]
fn holding_the_start_input_switches_the_engine_off() {
    for strict_clutch in [false, true] {
        let mut control = control(strict_clutch);
        let mut car = car();
        car.motion.speed_m_s = 25.0;
        let mut controls = controls_with_instant_lever();
        let mut now = Instant::now();
        let mut raw = lever_at(Gear::Forward(3));
        raw.clutch = AxisRange::PEDAL.value_at(1.0);
        let mut hold = |raw: &RawControls, car: &mut Car, ms| {
            let time = Duration::from_millis(ms);
            hold(&mut control, raw, &mut controls, car, &mut now, time);
            car.engine.simulated.state()
        };
        assert_eq!(hold(&raw, &mut car, 100), EngineState::Running);

        // A stray press.
        raw.start = 1;
        assert_eq!(hold(&raw, &mut car, 680), EngineState::Running);
        raw.start = 0;
        assert_eq!(hold(&raw, &mut car, 1000), EngineState::Running);

        raw.start = 1;
        hold(&raw, &mut car, 720);
        assert_eq!(
            car.engine.simulated.stall_cause(),
            Some(StallCause::SwitchedOff)
        );
        // Still held, it doesn't start again.
        assert!(matches!(
            hold(&raw, &mut car, 2000),
            EngineState::Off { .. }
        ));

        // Neither the throttle nor a push start.
        raw.start = 0;
        raw.throttle = AxisRange::PEDAL.value_at(1.0);
        hold(&raw, &mut car, 3000);
        raw.clutch = 0;
        assert!(matches!(
            hold(&raw, &mut car, 3000),
            EngineState::Off { .. }
        ));

        // The press that starts it doesn't switch it off, however long.
        raw.throttle = 0;
        raw.clutch = AxisRange::PEDAL.value_at(1.0);
        raw.start = 1;
        assert_eq!(hold(&raw, &mut car, 5000), EngineState::Running);
    }
}

#[test]
fn a_start_input_held_in_a_menu_leaves_the_engine_running() {
    let mut control = control(false);
    let mut car = car();
    let mut controls = controls_with_instant_lever();
    let mut now = Instant::now();
    let mut raw = lever_at(Gear::Neutral);
    raw.start = 1;
    for tick in 0..200 {
        now += TICK;
        controls.update(&raw, now);
        // Held on after the menu closes.
        control.update(&controls, &mut car, tick < 100, now);
        assert!(car.engine.simulated.running(), "tick {tick}");
    }
}

#[test]
fn the_throttle_starts_nothing_when_switched_off_in_the_config() {
    let mut control = control(false);
    control.config.starter.throttle_start = false;
    let mut car = car();
    car.motion.speed_m_s = 25.0;
    let mut controls = controls_with_instant_lever();
    let mut now = Instant::now();
    let engine = &mut car.engine.simulated;
    for _ in 0..2 {
        let stall_cause = Some(StallCause::Speed);
        let mode = ClutchMode::Assisted;
        engine.update(stall_cause, false, &controls, false, mode, now);
        now += Duration::from_secs(2);
    }
    let mut raw = lever_at(Gear::Forward(3));
    raw.throttle = AxisRange::PEDAL.value_at(1.0);
    raw.clutch = AxisRange::PEDAL.value_at(1.0);
    let time = Duration::from_secs(3);
    hold(&mut control, &raw, &mut controls, &mut car, &mut now, time);
    assert!(matches!(
        car.engine.simulated.state(),
        EngineState::Off { .. }
    ));

    // A push start still does.
    raw.clutch = 0;
    hold(&mut control, &raw, &mut controls, &mut car, &mut now, TICK);
    assert!(car.engine.simulated.running());
}

#[test]
fn only_an_open_clutch_saves_an_engine_the_slipping_clutch_choked() {
    // Past the press point, where the clutch still slips, and all the way down.
    for (pedal, saved) in [(0.55, false), (1.0, true)] {
        let mut control = control(true);
        control.config.clutch.slips = true;
        let mut car = car();
        car.motion.speed_m_s = 0.5;
        let mut controls = controls_with_instant_lever();
        let mut now = Instant::now();
        let mut raw = lever_at(Gear::Forward(3));
        raw.clutch = AxisRange::PEDAL.value_at(0.55);
        hold(
            &mut control,
            &raw,
            &mut controls,
            &mut car,
            &mut now,
            TICK * 5,
        );
        assert!(car.drivetrain.clutch.disengaged_by_pedal);
        assert!(car.engine.simulated.running());

        // The game tells of it for one tick.
        car.drivetrain.clutch.slip_state = Some(SlipState {
            slipping: true,
            engine_near_stall: true,
            stalled_engine: false,
        });
        hold(&mut control, &raw, &mut controls, &mut car, &mut now, TICK);
        assert!(!car.engine.simulated.running());
        car.drivetrain.clutch.slip_state = Some(SlipState {
            slipping: true,
            ..SlipState::default()
        });

        raw.clutch = AxisRange::PEDAL.value_at(pedal);
        let time = Duration::from_secs(1);
        hold(&mut control, &raw, &mut controls, &mut car, &mut now, time);
        assert_eq!(car.engine.simulated.running(), saved, "pedal {pedal}");
    }
}

/// Lets the clutch up with a car whose gears are real ratios: 2nd stalls under 2 m/s. Returns
/// whether the engine keeps running with the revs falling to `later_rpm`.
fn pulls_away(gear: u8, speed_m_s: f32, throttle: f32, rpm: f32, later_rpm: f32) -> bool {
    const TOP_SPEEDS: [f32; 4] = [12.0, 20.0, 28.0, 36.0];
    let gears =
        TOP_SPEEDS.map(|top_speed| gear_spec((top_speed / 2.0, top_speed), (4000.0, 8000.0)));
    let mut car = car_with(&gears, (800.0, 8000.0));
    car.motion.speed_m_s = speed_m_s;
    let mut control = control(true);
    let mut controls = controls_with_instant_lever();
    let mut raw = RawControls {
        shifter: gates_in(Gear::Forward(gear)),
        clutch: AxisRange::PEDAL.value_at(1.0),
        throttle: AxisRange::PEDAL.value_at(throttle),
        ..RawControls::default()
    };
    let start = Instant::now();
    let mut kept_running = true;
    for tick in 0..20 {
        let clutch_up = tick >= 10;
        if clutch_up {
            raw.clutch = AxisRange::PEDAL.value_at(0.0);
        }
        car.engine.rpm = Some(if tick > 10 { later_rpm } else { rpm });
        let now = start + TICK * tick;
        controls.update(&raw, now);
        control.update(&controls, &mut car, false, now);
        kept_running &= car.engine.simulated.running();
    }
    kept_running
}

#[test]
fn a_revved_engine_pulls_away_in_second() {
    assert!(pulls_away(2, 1.0, 0.7, 4000.0, 3000.0));
    assert!(!pulls_away(2, 1.0, 0.0, 4000.0, 3000.0), "no throttle");
    assert!(
        !pulls_away(2, 1.0, 0.7, 4000.0, 800.0),
        "the revs fell to idle"
    );
    assert!(!pulls_away(3, 1.0, 0.7, 4000.0, 3000.0), "3rd is too tall");
}

#[test]
fn a_rolling_car_needs_fewer_revs_to_pull_away_in_second() {
    // 0.2 of 7,200 rpm over an idle of 800 at a standstill.
    for (speed_m_s, min_rpm) in [(0.0, 2240.0), (1.0, 1520.0), (1.5, 1160.0)] {
        assert!(pulls_away(2, speed_m_s, 1.0, min_rpm + 20.0, 3000.0));
        let too_few_rpm = min_rpm - 20.0;
        assert!(!pulls_away(2, speed_m_s, 1.0, too_few_rpm, too_few_rpm));
    }
}
