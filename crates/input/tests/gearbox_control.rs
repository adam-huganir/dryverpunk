//! `DrivetrainControl`: the shifter, the clutch and the rules together.

use std::time::Instant;

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::control::{DrivetrainConfig, DrivetrainControl};
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::paddles::{Paddles, PaddlesConfig};
use dryverpunk_input::gearbox::shifter::{Selection, Shifter, ShifterInput, Source};
use dryverpunk_input::gearbox::stall::StallCause;

mod common;
use common::avenger::{RANGE, car};
use common::{Drive, LeverOrPaddle, controls_with_instant_lever, lever_at};

#[test]
fn the_clutch_disengages_the_gear_which_stays_in() {
    let mut drive = Drive::without_rev_match(DrivetrainConfig::default(), car());
    let third = Gear::Forward(3);
    let decision = drive.speed(24.0).lever(third).tick();
    assert_eq!(decision.game_gear, Some(third));

    let decision = drive.clutch(1.0).tick();
    assert_eq!(decision.game_gear, None);
    assert_eq!(drive.car.drivetrain.gearbox.current_gear, third);
    assert!(drive.car.drivetrain.clutch.disengaged_by_pedal);
    assert!(decision.rolls_free(&drive.car));

    let decision = drive.clutch(0.0).tick();
    assert_eq!(decision.game_gear, Some(third));
}

#[test]
fn neutral_and_a_refused_gear_keep_the_last_gears() {
    let mut drive = Drive::without_rev_match(DrivetrainConfig::default(), car());
    drive.speed(24.0).lever(Gear::Forward(3)).tick();
    for gear in [Gear::Neutral, Gear::Forward(1), Gear::Reverse] {
        let decision = drive.lever(gear).tick();
        assert_eq!(decision.selection.gear, gear);
        assert_eq!(decision.game_gear, None, "{gear:?}");
        assert_eq!(decision.refused.is_some(), gear != Gear::Neutral);
        assert_eq!(decision.last_non_neutral_gear, Gear::Forward(3));
        let gearbox = &drive.car.drivetrain.gearbox;
        assert_eq!(gearbox.current_gear, Gear::Neutral, "{gear:?}");
        assert_eq!(gearbox.last_forward_gear, Some(3));
    }
    drive.speed(-0.5).lever(Gear::Neutral).tick();
    let decision = drive.lever(Gear::Reverse).tick();
    assert_eq!(decision.last_non_neutral_gear, Gear::Reverse);
    assert_eq!(drive.car.drivetrain.gearbox.last_forward_gear, Some(3));
}

#[test]
fn a_car_out_of_gear_rolls_free_unless_held_or_dead() {
    let rolls_free = |change: fn(&mut Drive)| {
        let mut drive = Drive::without_rev_match(DrivetrainConfig::default(), car());
        change(drive.speed(24.0).lever(Gear::Forward(3)));
        let decision = drive.tick();
        decision.rolls_free(&drive.car)
    };
    assert!(!rolls_free(|_| {}));
    assert!(rolls_free(|drive| {
        drive.clutch(1.0);
    }));
    assert!(rolls_free(|drive| {
        drive.lever(Gear::Neutral);
    }));
    assert!(!rolls_free(|drive| {
        // Held.
        drive.lever(Gear::Neutral).speed(0.0).brake(1.0);
    }));
    assert!(!rolls_free(Drive::stall_engine));
    assert!(rolls_free(|drive| {
        drive.clutch(1.0).stall_engine();
    }));
    assert!(rolls_free(|drive| {
        drive.lever(Gear::Neutral).stall_engine();
    }));
}

#[test]
fn a_restart_keeps_nothing_of_the_old_car() {
    let cases = [
        (Gear::Forward(3), Some(3), Gear::Forward(3)),
        (Gear::Reverse, None, Gear::Reverse),
        (Gear::Neutral, None, Gear::Forward(1)),
    ];
    for (gear, last_forward_gear, last_non_neutral_gear) in cases {
        let mut control = DrivetrainControl::new(
            DrivetrainConfig::default(),
            Box::new(Paddles::new(PaddlesConfig::default(), None)),
        );
        let now = Instant::now();
        let mut controls = Controls::default();
        let mut car = car();
        car.motion.speed_m_s = 25.0;
        let start = |gear| Selection {
            gear,
            source: Source::Paddles,
        };

        // The old car: in 5th, with the clutch pressed and the up paddle held.
        control.restart(start(Gear::Forward(4)), &mut car);
        let mut raw = RawControls {
            clutch: AxisRange::PEDAL.value_at(1.0),
            paddle_up: 1,
            ..RawControls::default()
        };
        controls.update(&raw, now);
        let decision = control.update(&controls, &mut car, false, now);
        assert_eq!(decision.selection.gear, Gear::Forward(5));
        assert_eq!(decision.game_gear, None);

        car.motion.speed_m_s = if gear == Gear::Forward(3) { 25.0 } else { 0.0 };
        control.restart(start(gear), &mut car);
        assert_eq!(car.drivetrain.gearbox.current_gear, gear);
        assert_eq!(car.drivetrain.gearbox.last_forward_gear, last_forward_gear);

        // The held paddle isn't a new press.
        raw.clutch = 0;
        controls.update(&raw, now);
        let decision = control.update(&controls, &mut car, false, now);
        assert_eq!(decision.selection.gear, gear);
        assert_eq!(
            decision.game_gear,
            Some(gear).filter(|gear| *gear != Gear::Neutral)
        );
        assert_eq!(decision.last_non_neutral_gear, last_non_neutral_gear);
        assert_eq!(car.drivetrain.gearbox.last_forward_gear, last_forward_gear);
    }
}

/// A shifter that stays where it is.
struct Fixed(Selection);

impl Shifter for Fixed {
    type Position = Selection;

    fn update(&mut self, _: &ShifterInput, _: Instant) -> Selection {
        self.0
    }

    fn restart(&mut self, position: Selection) {
        self.0 = position;
    }
}

#[test]
fn strict_clutch_turns_the_automatic_clutch_off_for_the_lever_only() {
    let hard_brake = RawControls {
        brake: AxisRange::PEDAL.value_at(1.0),
        ..RawControls::default()
    };
    let braking_to_a_stop = RawControls {
        brake: AxisRange::PEDAL.value_at(0.3),
        ..RawControls::default()
    };
    let handbrake = RawControls {
        handbrake: 1,
        ..RawControls::default()
    };
    for (raw, speed_m_s) in [
        (hard_brake, 25.0),
        (braking_to_a_stop, 2.0),
        (handbrake, 25.0),
    ] {
        for (strict_clutch, source, opens) in [
            (false, Source::Lever, true),
            (true, Source::Lever, false),
            (false, Source::Paddles, true),
            (true, Source::Paddles, true),
        ] {
            let gear = Gear::Forward(3);
            let mut control = DrivetrainControl::new(
                DrivetrainConfig {
                    strict_clutch,
                    ..DrivetrainConfig::default()
                },
                Box::new(Fixed(Selection { gear, source })),
            );
            let mut car = car();
            let mut controls = Controls::default();
            let now = Instant::now();
            car.motion.speed_m_s = speed_m_s;
            controls.update(&raw, now);
            let decision = control.update(&controls, &mut car, false, now);

            let at = format!("strict clutch {strict_clutch}, {source:?}, {raw:?}");
            assert_eq!(
                car.drivetrain.clutch.disengaged_automatically, opens,
                "{at}"
            );
            // Nothing opens the clutch for it, so stopping in gear stalls.
            let stalls = !opens && speed_m_s == 2.0;
            assert_eq!(
                car.engine.simulated.stall_cause(),
                stalls.then_some(StallCause::StoppedInGear),
                "{at}"
            );
            assert_eq!(
                decision.game_gear,
                (!opens && !stalls).then_some(gear),
                "{at}"
            );
        }
    }
}

#[test]
fn a_hard_brake_is_remembered_from_the_strict_lever_to_the_paddles() {
    let selection = |source| Selection {
        gear: Gear::Forward(3),
        source,
    };
    let mut control = DrivetrainControl::new(
        DrivetrainConfig {
            strict_clutch: true,
            ..DrivetrainConfig::default()
        },
        Box::new(TakesOver {
            before: selection(Source::Lever),
            after: selection(Source::Paddles),
        }),
    );
    let mut car = car();
    car.motion.speed_m_s = 30.0;
    let now = Instant::now();
    let mut controls = Controls::default();
    let mut raw = RawControls {
        brake: AxisRange::PEDAL.value_at(1.0),
        ..RawControls::default()
    };
    controls.update(&raw, now);
    control.update(&controls, &mut car, false, now);
    assert!(!car.drivetrain.clutch.disengaged_automatically);

    // Eased off, not released.
    raw.brake = AxisRange::PEDAL.value_at(0.3);
    raw.paddle_up = 1;
    controls.update(&raw, now);
    control.update(&controls, &mut car, false, now);
    assert!(car.drivetrain.clutch.disengaged_automatically);
}

#[test]
fn a_lever_past_the_top_gear_is_in_the_top_gear() {
    let mut control = DrivetrainControl::new(DrivetrainConfig::default(), Box::new(LeverOrPaddle));
    let mut car = car();
    car.motion.speed_m_s = 34.0;
    car.engine.rpm = Some(RANGE.1);
    car.drivetrain.gearbox.gears.truncate(5);
    let mut controls = controls_with_instant_lever();
    let now = Instant::now();

    controls.update(&lever_at(Gear::Forward(6)), now);
    let decision = control.update(&controls, &mut car, false, now);
    assert_eq!(decision.selection.gear, Gear::Forward(5));
    assert_eq!(decision.last_non_neutral_gear, Gear::Forward(5));
    assert_eq!(decision.game_gear, Some(Gear::Forward(5)));
}

#[test]
fn a_throttle_the_game_would_brake_with_only_revs_the_engine() {
    let mut control = DrivetrainControl::new(DrivetrainConfig::default(), Box::new(LeverOrPaddle));
    let mut car = car();
    let mut controls = controls_with_instant_lever();
    let now = Instant::now();
    // Rolling back with the clutch pressed.
    car.motion.speed_m_s = -2.0;
    car.engine.rpm = Some(RANGE.0);
    let mut raw = RawControls {
        clutch: AxisRange::PEDAL.value_at(1.0),
        throttle: AxisRange::PEDAL.value_at(1.0),
        brake: AxisRange::PEDAL.value_at(0.5),
        ..lever_at(Gear::Forward(1))
    };
    controls.update(&raw, now);
    let decision = control.update(&controls, &mut car, false, now);
    let pedals = decision.game_pedals(&controls, &car);
    assert_eq!(decision.rev_throttle(&car), Some(1.0));
    // Only the brake, which is the game's accelerator going backward.
    assert!((pedals.accelerate - 0.5).abs() < 1e-3);
    assert_eq!(pedals.decelerate, 0.0);
    assert!(decision.rolls_free(&car));

    // In R it drives the car.
    raw.shifter = lever_at(Gear::Reverse).shifter;
    raw.clutch = 0;
    raw.brake = 0;
    controls.update(&raw, now);
    let decision = control.update(&controls, &mut car, false, now);
    assert_eq!(decision.game_gear, Some(Gear::Reverse));
    assert_eq!(decision.rev_throttle(&car), None);
    assert!(decision.game_pedals(&controls, &car).decelerate > 0.0);
    assert!(!decision.rolls_free(&car));
}

/// `after` while the up paddle is held.
struct TakesOver {
    before: Selection,
    after: Selection,
}

impl Shifter for TakesOver {
    type Position = Selection;

    fn update(&mut self, input: &ShifterInput, _: Instant) -> Selection {
        if input.controls.paddle_up.pressed() {
            self.after
        } else {
            self.before
        }
    }

    fn restart(&mut self, _: Selection) {}
}
