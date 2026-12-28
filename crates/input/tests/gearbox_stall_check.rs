//! What stalls the engine, against the old gearbox, on random drives.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox::{self as old, Blocked, GearBands, Inputs};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::{ClutchMode, SlipState};
use dryverpunk_input::gearbox::engine::EngineState;
use dryverpunk_input::gearbox::input::Controls;
use dryverpunk_input::gearbox::refusal::Refused;
use dryverpunk_input::gearbox::shifter::Source;
use dryverpunk_input::gearbox::stall::{StallCause, StallCheck, StallConfig, StallInput};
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

/// xorshift64
struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }

    fn share(&mut self) -> f32 {
        self.below(101) as f32 / 100.0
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

fn as_number(gear: Gear) -> Option<i32> {
    match gear {
        Gear::Neutral => None,
        Gear::Reverse => Some(0),
        Gear::Forward(n) => Some(i32::from(n)),
    }
}

#[derive(Debug, Default)]
struct Seen {
    speed: u32,
    stopped_in_gear: u32,
    clutch: u32,
    wrong_way: u32,
    no_clutch: u32,
    saved_by_wheelspin: u32,
    held_still: u32,
}

#[test]
fn the_lever_stalls_as_before() {
    for own_clutch in [false, true] {
        let seen = drive(false, Source::Lever, own_clutch);
        assert!(seen.speed > 50 && seen.wrong_way > 50, "{seen:?}");
        assert_eq!(seen.stopped_in_gear + seen.no_clutch, 0, "{seen:?}");
        assert_eq!(seen.clutch > 50, own_clutch, "{seen:?}");
    }
}

#[test]
fn the_lever_with_strict_clutch_stalls_as_before() {
    for own_clutch in [false, true] {
        let seen = drive(true, Source::Lever, own_clutch);
        assert!(
            [
                seen.speed,
                seen.wrong_way,
                seen.stopped_in_gear,
                seen.no_clutch,
                seen.saved_by_wheelspin,
                seen.held_still,
            ]
            .iter()
            .all(|n| *n > 50),
            "{seen:?}"
        );
        assert_eq!(seen.clutch > 50, own_clutch, "{seen:?}");
    }
}

#[test]
fn the_paddles_never_stall() {
    for strict_clutch in [false, true] {
        let seen = drive(strict_clutch, Source::Paddles, false);
        let stalls = seen.speed + seen.stopped_in_gear + seen.wrong_way + seen.no_clutch;
        assert_eq!(stalls, 0, "{seen:?}");
    }
}

fn drive(strict_clutch: bool, source: Source, own_clutch: bool) -> Seen {
    let clutch_mode = ClutchMode::new(strict_clutch, source);
    let strict = clutch_mode == ClutchMode::Strict;
    let config = StallConfig::default();
    let mut stall_check = StallCheck::default();
    let mut car = car();
    let mut controls = Controls::default();

    let mut blocked = Blocked::default();
    let (mut old_last_gear, mut old_brake_latch) = (1, false);
    let mut last_engaged = -1;

    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let start = Instant::now();
    let (mut speed_m_s, mut acceleration, mut wheelspin_rpm) = (0.0_f32, 0.0_f32, 0.0_f32);
    let mut lever = Gear::Neutral;
    let mut refused = None;
    let mut slip = SlipState::default();
    let mut seen = Seen::default();

    for tick in 0..500_000 {
        let now = start + TICK * tick;
        if random.below(60) == 0 {
            acceleration = random.share() - 0.5;
        }
        speed_m_s = (speed_m_s + acceleration).clamp(-4.0, 40.0);
        if random.below(400) == 0 {
            // Against a wall for a while.
            (speed_m_s, acceleration) = (0.0, 0.0);
        }
        if random.below(80) == 0 {
            controls.throttle = [0.0, 0.05, 0.06, 1.0][random.below(4) as usize];
        }
        if random.below(60) == 0 {
            controls.brake = [0.0, 0.1, 0.3, 1.0][random.below(4) as usize];
        }
        if random.below(80) == 0 {
            controls.handbrake = random.below(4) == 0;
        }
        if random.below(60) == 0 {
            car.drivetrain.clutch.disengaged_by_pedal = random.below(3) == 0;
        }
        if random.below(80) == 0 {
            lever = match random.below(9) {
                0 => Gear::Reverse,
                1 => Gear::Neutral,
                n => Gear::Forward(n as u8 - 1),
            };
            refused = match random.below(8) {
                _ if lever == Gear::Neutral => None,
                // Only the lever's.
                0 if source == Source::Lever => Some(Refused::NoClutch),
                1 => Some(Refused::OverRev),
                2 => Some(Refused::RollingForward),
                _ => None,
            };
        }
        let pedal = car.drivetrain.clutch.disengaged_by_pedal;
        if pedal {
            refused = None;
        }
        if random.below(60) == 0 {
            wheelspin_rpm = random.share() * 3000.0;
        }
        if random.below(40) == 0 {
            slip = SlipState {
                slipping: random.below(3) == 0,
                engine_near_stall: random.below(4) == 0,
                stalled_engine: false,
            };
            if !slip.slipping {
                slip.stalled_engine = random.below(10) == 0;
            }
        }
        let slip_state = own_clutch.then_some(slip);
        let near_stall = own_clutch && slip.engine_near_stall;
        let dead = own_clutch && slip.stalled_engine;

        let selected = as_number(lever);
        let rpm = selected
            .and_then(|gear| old::matched_rpm(gear, speed_m_s, &BANDS, RANGE))
            .unwrap_or(RANGE.0)
            + wheelspin_rpm;

        let stall_speeds = old::stall_speeds(
            FORWARD,
            &BANDS,
            RANGE,
            config.max_share_of_min_speed,
            strict,
            controls.throttle,
        );
        let wheels_spin = old::spins_past_stall(last_engaged, rpm, &stall_speeds, &BANDS, RANGE);
        let slipping = (own_clutch && slip.slipping && !near_stall) || wheels_spin;
        let paddles = source == Source::Paddles;
        let held_still = blocked.update(
            selected.filter(|_| !paddles),
            pedal || slipping,
            speed_m_s,
            now,
        );
        let engine_off = car.engine.simulated.state() != EngineState::Running;
        let mut old_decision = |slipping| {
            old::decide(
                lever,
                FORWARD,
                &mut old_last_gear,
                &mut old_brake_latch,
                false,
                engine_off,
                &Inputs {
                    shifter: Some(lever),
                    clutch_in: pedal,
                    slipping,
                    choked: near_stall,
                    dead,
                    own_clutch,
                    was_stalled: engine_off,
                    revving: false,
                    brake: controls.brake,
                    throttle: controls.throttle,
                    handbrake: controls.handbrake,
                    speed: speed_m_s,
                    forward_gears: Some(FORWARD),
                    min_speeds: &MIN_SPEEDS,
                    strict_clutch,
                    stall_speeds: &stall_speeds,
                    refused,
                    hill_hold: false,
                    paddles,
                    blocked: held_still,
                },
            )
        };
        let without_wheelspin = old_decision(false).stall;
        let old_decision = old_decision(slipping);
        last_engaged = old_decision.engaged;

        car.motion.speed_m_s = speed_m_s;
        car.engine.rpm = Some(rpm);
        car.drivetrain.gearbox.current_gear = if refused.is_some() {
            Gear::Neutral
        } else {
            lever
        };
        car.drivetrain.clutch.disengaged_automatically = old_decision.auto_clutch;
        car.drivetrain.clutch.slip_state = slip_state;
        let stall_cause = stall_check.update(
            &StallInput {
                refused,
                clutch_mode,
                controls: &controls,
                car: &car,
            },
            &config,
            now,
        );
        assert_eq!(
            stall_cause, old_decision.stall,
            "tick {tick} at {speed_m_s} m/s, {rpm} RPM, lever {lever:?}, refused {refused:?}, \
             {clutch_mode:?}, {slip_state:?}, {controls:?}"
        );

        car.engine.simulated.update(
            stall_cause,
            old_decision.clutch_in || lever == Gear::Neutral,
            random.below(20) == 0,
            false,
            clutch_mode,
            now,
        );

        match stall_cause {
            Some(StallCause::Speed) => seen.speed += 1,
            Some(StallCause::StoppedInGear) => seen.stopped_in_gear += 1,
            Some(StallCause::Clutch) => seen.clutch += 1,
            Some(StallCause::WrongWay) => seen.wrong_way += 1,
            Some(StallCause::NoClutch) => seen.no_clutch += 1,
            None => {}
        }
        let foot_off_the_brake = controls.brake <= 0.1 && !controls.handbrake;
        seen.held_still +=
            u32::from(stall_cause == Some(StallCause::StoppedInGear) && foot_off_the_brake);
        seen.saved_by_wheelspin +=
            u32::from(wheels_spin && stall_cause.is_none() && without_wheelspin.is_some());
    }
    println!("{clutch_mode:?}, own clutch {own_clutch}: {seen:?}");
    seen
}
