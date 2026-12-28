//! Stalling and restarting with the lever, through `DrivetrainControl` and the old gearbox's
//! parts.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox::{self as old, Blocked, GearBands, Inputs};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::ClutchMode;
use dryverpunk_input::gearbox::control::{Decision, DrivetrainConfig, DrivetrainControl};
use dryverpunk_input::gearbox::engine::{EngineState, StartedBy};
use dryverpunk_input::gearbox::input::Controls;
use dryverpunk_input::gearbox::paddles::{Paddles, PaddlesConfig};
use dryverpunk_input::gearbox::refusal::Refused;
use dryverpunk_input::gearbox::shifter::{Selection, Shifter, ShifterInput, Source};
use dryverpunk_input::gearbox::stall::StallCause;
use dryverpunk_logic::car::{EngineSpec, GearSpec};

// The Type-66 Avenger.
const MIN_SPEEDS: [f32; 7] = [0.0, 12.0, 21.0, 27.0, 32.0, 36.0, 39.0];
const MAX_SPEEDS: [f32; 7] = [14.0, 22.0, 28.0, 33.0, 37.0, 40.0, 44.5];
const MIN_RPMS: [f32; 7] = [4488.0, 4620.0, 4824.0, 5168.0, 5382.0, 5600.0, 5832.0];
const MAX_RPMS: [f32; 7] = [6600.0, 6600.0, 6700.0, 6800.0, 6900.0, 7000.0, 8100.0];
const RANGE: (f32, f32) = (800.0, 8100.0);
const FORWARD: i32 = 7;
const TICK: Duration = Duration::from_millis(16);

const BANDS: GearBands = GearBands {
    min_speeds: &MIN_SPEEDS,
    max_speeds: &MAX_SPEEDS,
    min_rpms: &MIN_RPMS,
    max_rpms: &MAX_RPMS,
};

/// The raw lever position, at once.
struct RawLever;

impl Shifter for RawLever {
    type Position = Selection;

    fn update(&mut self, input: &ShifterInput, _: Instant) -> Selection {
        Selection {
            gear: input.controls.raw_lever_position.unwrap_or(Gear::Neutral),
            source: Source::Lever,
        }
    }

    fn restart(&mut self, _: Selection) {}
}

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

/// Stopped, in neutral.
fn car() -> Car {
    let mut car = Car::default();
    car.engine.spec = EngineSpec {
        idle_rpm: RANGE.0,
        max_rpm: RANGE.1,
        ..EngineSpec::default()
    };
    car.drivetrain.gearbox.gears = (0..MIN_SPEEDS.len())
        .map(|i| GearSpec {
            min_speed_m_s: MIN_SPEEDS[i],
            max_speed_m_s: MAX_SPEEDS[i],
            min_rpm: MIN_RPMS[i],
            max_rpm: MAX_RPMS[i],
            torque_multiplier: 1.0,
        })
        .collect();
    car
}

fn control(strict_clutch: bool) -> DrivetrainControl {
    DrivetrainControl::new(
        DrivetrainConfig {
            strict_clutch,
            ..DrivetrainConfig::default()
        },
        Box::new(RawLever),
    )
}

fn as_old(state: EngineState) -> old::EngineState {
    match state {
        EngineState::Running => old::EngineState::Running,
        EngineState::Stalling { .. } => old::EngineState::Stalling,
        EngineState::Off { .. } => old::EngineState::Off,
        EngineState::Cranking { .. } => old::EngineState::Cranking,
    }
}

#[test]
fn stalls_and_starts_as_before() {
    for strict_clutch in [false, true] {
        drive(strict_clutch);
    }
}

fn drive(strict_clutch: bool) {
    let mut control = control(strict_clutch);
    let stall_config = control.config.stall;
    let mut car = car();
    let mut controls = Controls::default();

    let mut old_engine = old::Engine::default();
    old_engine.strict_clutch = strict_clutch;
    let mut blocked = Blocked::default();
    let (mut old_last_gear, mut old_brake_latch) = (1, false);
    let mut pedal_was_down = false;
    let (mut push_starts, mut throttle_starts) = (0, 0);

    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let start = Instant::now();
    let (mut speed_m_s, mut acceleration) = (0.0_f32, 0.0_f32);
    let (mut stalls, mut saves, mut dead, mut starts, mut driven) = (0, 0, 0, 0, 0);

    for tick in 0..500_000 {
        let now = start + TICK * tick;
        if random.below(60) == 0 {
            acceleration = random.below(101) as f32 / 100.0 - 0.5;
        }
        speed_m_s = (speed_m_s + acceleration).clamp(-4.0, 40.0);
        if random.below(80) == 0 {
            controls.throttle = random.below(2) as f32;
        }
        if random.below(60) == 0 {
            controls.brake = [0.0, 0.0, 0.3, 1.0][random.below(4) as usize];
        }
        if random.below(40) == 0 {
            controls.clutch = random.below(2) as f32;
        }
        if random.below(80) == 0 {
            controls.raw_lever_position = Some(match random.below(9) {
                0 => Gear::Reverse,
                1 => Gear::Neutral,
                n => Gear::Forward(n as u8 - 1),
            });
        }
        controls.start_pressed = random.below(30) == 0;

        car.motion.speed_m_s = speed_m_s;
        let was = car.engine.simulated.state();
        let decision = control.update(&controls, &mut car, now);
        let state = car.engine.simulated.state();

        let lever = controls.raw_lever_position.unwrap_or(Gear::Neutral);
        let selected = match lever {
            Gear::Neutral => None,
            Gear::Reverse => Some(0),
            Gear::Forward(n) => Some(i32::from(n)),
        };
        let pedal_down = car.drivetrain.clutch.disengaged_by_pedal;
        let stall_speeds = old::stall_speeds(
            FORWARD,
            &BANDS,
            RANGE,
            stall_config.max_share_of_min_speed,
            strict_clutch,
            controls.throttle,
        );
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
                brake: controls.brake,
                throttle: controls.throttle,
                handbrake: false,
                speed: speed_m_s,
                forward_gears: Some(FORWARD),
                min_speeds: &MIN_SPEEDS,
                strict_clutch,
                stall_speeds: &stall_speeds,
                refused: decision.refused, // tested on their own
                hill_hold: false,
                paddles: false,
                blocked: blocked.update(selected, pedal_down, speed_m_s, now),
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
            controls.throttle,
            pulling_gear,
            speed_m_s,
            &stall_speeds,
        );
        let old_started = old_engine.update(
            old_decision.stall,
            old_decision.clutch_in || selected.is_none(),
            controls.start_pressed,
            throttle_start,
            now,
        );

        let at = format!(
            "tick {tick} at {speed_m_s} m/s, strict clutch {strict_clutch}, refused {:?}, {controls:?}",
            decision.refused
        );
        assert_eq!(as_old(state), old_engine.state(), "{at}");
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
    let mut controls = Controls {
        raw_lever_position: Some(Gear::Neutral),
        ..Controls::default()
    };
    control.update(&controls, &mut car, now);

    controls.raw_lever_position = Some(Gear::Forward(3));
    let decision = control.update(&controls, &mut car, now);
    assert_eq!(decision.refused, Some(Refused::NoClutch));
    assert_eq!(
        car.engine.simulated.stall_cause(),
        Some(StallCause::NoClutch)
    );

    // `current_gear` is neutral now, which doesn't save it.
    now += Duration::from_millis(500);
    control.update(&controls, &mut car, now);
    assert!(matches!(
        car.engine.simulated.state(),
        EngineState::Off { .. }
    ));
}

#[test]
fn another_car_starts_running() {
    let mut control = control(false);
    let mut car = car();
    let controls = Controls {
        raw_lever_position: Some(Gear::Forward(3)),
        ..Controls::default()
    };
    control.update(&controls, &mut car, Instant::now());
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
    controls: &Controls,
    car: &mut Car,
) -> Decision {
    let mut now = Instant::now();
    let engine = &mut car.engine.simulated;
    let stall_cause = Some(StallCause::StoppedInGear);
    for _ in 0..2 {
        engine.update(stall_cause, false, false, false, ClutchMode::Assisted, now);
        now += Duration::from_secs(2);
    }
    assert!(matches!(engine.state(), EngineState::Off { .. }));

    control.update(controls, car, now);
    now += Duration::from_millis(500);
    let decision = control.update(controls, car, now);
    assert_eq!(decision.started_by, Some(StartedBy::Throttle));
    control.update(controls, car, now + TICK)
}

#[test]
fn a_throttle_start_leaves_the_lever_in_neutral() {
    let mut control = control(false);
    let mut car = car();
    let controls = Controls {
        throttle: 1.0,
        raw_lever_position: Some(Gear::Neutral),
        ..Controls::default()
    };
    let decision = start_by_throttle(&mut control, &controls, &mut car);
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
        let controls = Controls {
            throttle: 1.0,
            ..Controls::default()
        };
        let decision = start_by_throttle(&mut control, &controls, &mut car);
        assert_eq!(decision.selection.gear, gear);
        assert_eq!(
            decision.game_gear,
            Some(gear).filter(|gear| *gear != Gear::Neutral)
        );
    }
}
