//! Holding a stopped car, against the old gearbox, on random stops.

use std::time::Instant;

use dryverpunk_core::gearbox::{self as old, Hill, HillHold, Inputs};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::ClutchMode;
use dryverpunk_input::gearbox::control::{DrivetrainConfig, DrivetrainControl};
use dryverpunk_input::gearbox::engine::EngineState;
use dryverpunk_input::gearbox::hold::{HillStartConfig, StandstillHold};
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::paddles::{Paddles, PaddlesConfig};
use dryverpunk_input::gearbox::stall::StallCause;

mod common;
use common::{Random, TICK};

#[test]
fn holds_as_before() {
    for enabled in [false, true] {
        for own_clutch in [false, true] {
            drive(enabled, own_clutch);
        }
    }
}

fn drive(hill_start_enabled: bool, own_clutch: bool) {
    let config = HillStartConfig {
        enabled: hill_start_enabled,
        ..HillStartConfig::default()
    };
    let mut standstill_hold = StandstillHold::default();
    let mut car = Car::default();
    let mut raw = RawControls::default();
    let mut controls = Controls::default();

    let mut old_hill_hold = HillHold::default();
    let (mut old_last_gear, mut old_brake_latch) = (1, false);
    let mut was_holding = false;

    let mut random = Random::new();
    let start = Instant::now();
    let (mut held, mut held_uphill, mut held_by_engine, mut held_over_start_speed) = (0, 0, 0, 0);

    for tick in 0..500_000 {
        let now = start + TICK * tick;
        if random.below(60) == 0 {
            car.motion.speed_m_s = [0.0, 0.2, 0.4, 0.9, 1.1, -0.2, -0.9][random.below(7) as usize];
        }
        if random.below(200) == 0 {
            car.motion.pitch_rad =
                [None, Some(0.0), Some(0.1), Some(-0.1)][random.below(4) as usize];
        }
        if random.below(100) == 0 {
            raw.brake = AxisRange::PEDAL.value_at([0.0, 0.1, 0.3, 1.0][random.below(4) as usize]);
        }
        if random.below(200) == 0 {
            raw.handbrake = i32::from(random.below(4) == 0);
        }
        if random.below(200) == 0 {
            car.drivetrain.clutch.disengaged_by_pedal = random.below(2) == 0;
        }
        if random.below(50) == 0 {
            let engagement = [0.0, 0.05, 0.1, 0.5][random.below(4) as usize];
            car.drivetrain.clutch.engagement = own_clutch.then_some(engagement);
        }
        // Neutral stands for a refused gear too: the old gearbox held the car for one with the
        // engine dead.
        if random.below(200) == 0 {
            car.drivetrain.gearbox.current_gear =
                [Gear::Neutral, Gear::Reverse, Gear::Forward(1)][random.below(3) as usize];
        }
        let stall_cause = (random.below(300) == 0).then_some(StallCause::StoppedInGear);
        raw.start = i32::from(random.below(100) == 0);
        controls.update(&raw, now);
        car.engine.simulated.update(
            stall_cause,
            car.drivetrain.clutch.disengaged_by_pedal,
            &controls,
            false,
            ClutchMode::Strict,
            now,
        );

        let gear = car.drivetrain.gearbox.current_gear;
        let pedal_down = car.drivetrain.clutch.disengaged_by_pedal;
        let hill_hold = old_hill_hold.update(
            &Hill {
                held: hill_start_enabled && was_holding,
                gear: Some(gear),
                clutch_in: pedal_down,
                share: car.drivetrain.clutch.engagement,
                brake: controls.brake.position(),
                handbrake: raw.handbrake == 1,
                pitch: car.motion.pitch_rad.unwrap_or(f32::NAN),
            },
            now,
        );
        let engine_off = car.engine.simulated.state() != EngineState::Running;
        let old_decision = old::decide(
            gear,
            7,
            &mut old_last_gear,
            &mut old_brake_latch,
            was_holding,
            engine_off,
            &Inputs {
                shifter: Some(gear),
                clutch_in: pedal_down,
                slipping: false,
                choked: false,
                dead: false,
                own_clutch,
                was_stalled: engine_off,
                revving: false,
                brake: controls.brake.position(),
                throttle: controls.throttle.position(),
                handbrake: raw.handbrake == 1,
                speed: car.motion.speed_m_s,
                forward_gears: Some(7),
                min_speeds: &[],
                strict_clutch: false,
                stall_speeds: &[],
                refused: None,
                hill_hold,
                paddles: true, // so that it finds no stalls of its own
                blocked: false,
                throttle_start: true,
            },
        );

        car.drivetrain.clutch.disengaged_automatically = old_decision.auto_clutch;
        let game_gear = (old_decision.engaged >= 0).then_some(gear);
        let holding = standstill_hold.update(game_gear, &controls, &car, &config, now);
        assert_eq!(
            holding,
            old_decision.holding,
            "tick {tick}, {:?}, {gear:?}, {:?}, engine off {engine_off}, {raw:?}",
            car.motion,
            car.clutch().engagement
        );

        let braking = controls.brake.position() > 0.1 || raw.handbrake == 1;
        held += u32::from(holding);
        held_uphill += u32::from(holding && !braking && hill_hold);
        held_by_engine += u32::from(holding && !braking && !hill_hold);
        held_over_start_speed += u32::from(holding && car.motion.speed_m_s.abs() > 0.3);
        was_holding = holding;
    }
    println!(
        "hill start {hill_start_enabled}, own clutch {own_clutch}: held {held}, uphill {held_uphill}, by the engine {held_by_engine}, over the start speed {held_over_start_speed}"
    );
    assert!(
        [held, held_by_engine, held_over_start_speed]
            .iter()
            .all(|n| *n > 50)
    );
    assert_eq!(held_uphill > 50, hill_start_enabled);
}

#[test]
fn a_braked_stop_is_held_through_the_control() {
    let mut control = DrivetrainControl::new(
        DrivetrainConfig::default(),
        Box::new(Paddles::new(PaddlesConfig::default(), None)),
    );
    let mut car = Car::default();
    let mut controls = Controls::default();
    let mut raw = RawControls {
        brake: AxisRange::PEDAL.value_at(0.5),
        ..RawControls::default()
    };
    let now = Instant::now();
    controls.update(&raw, now);
    assert!(control.update(&controls, &mut car, false, now).holding);

    raw.brake = AxisRange::PEDAL.value_at(0.0);
    controls.update(&raw, now);
    assert!(!control.update(&controls, &mut car, false, now).holding);
}
