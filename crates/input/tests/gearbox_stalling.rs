//! Stalling and restarting with the lever, through `DrivetrainControl` and the old gearbox's
//! parts.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox::{self as old, Blocked, Inputs};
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
use common::avenger::{FORWARD, car};
use common::{
    LeverOrPaddle, Random, TICK, car_with, controls_with_instant_lever, gates_in, lever_at,
    old_state, stall_speeds,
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

#[test]
fn stalls_and_starts_as_before() {
    for strict_clutch in [false, true] {
        drive(strict_clutch);
    }
}

fn drive(strict_clutch: bool) {
    let mut control = control(strict_clutch);
    let mut car = car();
    let mut lever = Gear::Neutral;
    let mut raw = RawControls {
        shifter: gates_in(lever),
        ..RawControls::default()
    };
    let mut controls = controls_with_instant_lever();

    let mut old_engine = old::Engine::default();
    old_engine.strict_clutch = strict_clutch;
    let mut blocked = Blocked::default();
    let (mut old_last_gear, mut old_brake_latch) = (1, false);
    let mut pedal_was_down = false;
    let (mut push_starts, mut throttle_starts) = (0, 0);

    let mut random = Random::new();
    let start = Instant::now();
    let (mut speed_m_s, mut acceleration) = (0.0_f32, 0.0_f32);
    let (mut stalls, mut saves, mut dead, mut starts, mut driven) = (0, 0, 0, 0, 0);

    for tick in 0..500_000 {
        let now = start + TICK * tick;
        if random.below(60) == 0 {
            acceleration = random.share() - 0.5;
        }
        speed_m_s = (speed_m_s + acceleration).clamp(-4.0, 40.0);
        if random.below(80) == 0 {
            raw.throttle = AxisRange::PEDAL.value_at(random.below(2) as f32);
        }
        if random.below(60) == 0 {
            raw.brake = AxisRange::PEDAL.value_at([0.0, 0.0, 0.3, 1.0][random.below(4) as usize]);
        }
        if random.below(40) == 0 {
            raw.clutch = AxisRange::PEDAL.value_at(random.below(2) as f32);
        }
        if random.below(80) == 0 {
            lever = random.gear();
            raw.shifter = gates_in(lever);
        }
        raw.start = i32::from(random.below(30) == 0);

        car.motion.speed_m_s = speed_m_s;
        let was = car.engine.simulated.state();
        controls.update(&raw, now);
        let decision = control.update(&controls, &mut car, false, now);
        let state = car.engine.simulated.state();

        let selected = match lever {
            Gear::Neutral => None,
            Gear::Reverse => Some(0),
            Gear::Forward(n) => Some(i32::from(n)),
        };
        let pedal_down = car.drivetrain.clutch.disengaged_by_pedal;
        let stall_speeds = stall_speeds(&car, &controls);
        let engine_off = old_engine.state() != old::EngineState::Running;
        let old_decision = old::decide(
            lever,
            FORWARD,
            &mut old_last_gear,
            &mut old_brake_latch,
            false,
            engine_off,
            &Inputs {
                shifter: Some(lever),
                clutch_in: pedal_down,
                slipping: false,
                choked: false,
                dead: false,
                own_clutch: false,
                was_stalled: engine_off,
                revving: false,
                brake: controls.brake.position(),
                throttle: controls.throttle.position(),
                handbrake: false,
                speed: speed_m_s,
                forward_gears: Some(FORWARD),
                min_speeds: &stall_speeds,
                strict_clutch,
                stall_speeds: &stall_speeds,
                refused: decision.refused, // tested on their own
                hill_hold: false,
                paddles: false,
                blocked: blocked.update(selected, pedal_down, speed_m_s, now),
                throttle_start: true,
            },
        );
        // A gear that is refused isn't in, and one that never stalls (NaN) always pulls: the old
        // gearbox didn't start it.
        let gear_in = selected.filter(|_| decision.refused.is_none());
        let never_stalls = gear_in
            .and_then(|gear| old::gear_value(gear, &stall_speeds))
            .is_some_and(f32::is_nan);
        let clutch_let_up = pedal_was_down && !pedal_down;
        pedal_was_down = pedal_down;
        let old_push_start = if never_stalls {
            clutch_let_up && speed_m_s >= old::PUSH_START_SPEED
        } else {
            old::push_start(gear_in, clutch_let_up, speed_m_s, &stall_speeds)
        };
        if old_push_start && old_engine.push_start() {
            push_starts += 1;
        }
        let pulling_gear = gear_in.filter(|_| !never_stalls);
        let throttle_start = old::auto_start(
            strict_clutch,
            controls.throttle.position(),
            pulling_gear,
            speed_m_s,
            &stall_speeds,
        );
        let old_started = old_engine.update(
            old_decision.stall,
            old_decision.clutch_in || selected.is_none(),
            controls.start.just_pressed(),
            throttle_start,
            now,
        );

        let at = format!(
            "tick {tick} at {speed_m_s} m/s, strict clutch {strict_clutch}, refused {:?}, {raw:?}",
            decision.refused
        );
        assert_eq!(old_state(state), old_engine.state(), "{at}");
        assert_eq!(
            car.engine.simulated.stall_cause(),
            old_engine.cause(),
            "{at}"
        );
        assert_eq!(
            decision.started_by.map(|by| by == StartedBy::Throttle),
            old_started,
            "{at}"
        );
        let driving = state == EngineState::Running
            && !old_decision.clutch_in
            && decision.refused.is_none()
            && lever != Gear::Neutral;
        assert_eq!(decision.game_gear, driving.then_some(lever), "{at}");

        match (was, state) {
            (EngineState::Running, EngineState::Stalling { .. }) => stalls += 1,
            (EngineState::Stalling { .. }, EngineState::Running) => saves += 1,
            (EngineState::Stalling { .. }, EngineState::Off { .. }) => dead += 1,
            (EngineState::Cranking { .. }, EngineState::Running) => starts += 1,
            _ => {}
        }
        throttle_starts += u32::from(decision.started_by == Some(StartedBy::Throttle));
        driven += u32::from(driving);
    }
    println!(
        "strict clutch {strict_clutch}: stalls {stalls}, saves {saves}, dead {dead}, starts {starts}, by the throttle {throttle_starts}, push {push_starts}, driven {driven}"
    );
    assert!(
        [stalls, saves, dead, starts, driven]
            .iter()
            .all(|n| *n > 50)
    );
    assert!(push_starts > 5);
    assert_eq!(throttle_starts > 50, !strict_clutch);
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
        assert_eq!(hold(&raw, &mut car, 600), EngineState::Running);
        raw.start = 0;
        assert_eq!(hold(&raw, &mut car, 1000), EngineState::Running);

        raw.start = 1;
        hold(&raw, &mut car, 800);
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
    let bands = old::GearBands {
        min_speeds: &TOP_SPEEDS.map(|top_speed| top_speed / 2.0),
        max_speeds: &TOP_SPEEDS,
        min_rpms: &[4000.0; 4],
        max_rpms: &[8000.0; 4],
    };
    let mut car = car_with(&bands, (800.0, 8000.0));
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
    for tick in 0..20 {
        let clutch_up = tick >= 10;
        if clutch_up {
            raw.clutch = AxisRange::PEDAL.value_at(0.0);
        }
        car.engine.rpm = Some(if tick > 10 { later_rpm } else { rpm });
        let now = start + TICK * tick;
        controls.update(&raw, now);
        control.update(&controls, &mut car, false, now);
    }
    car.engine.simulated.state() == EngineState::Running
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
