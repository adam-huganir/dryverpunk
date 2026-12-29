//! Random drives with the paddles and the pedals through `DrivetrainControl` and the old
//! gearbox's parts: the same gears on every tick.

use std::time::Instant;

use dryverpunk_core::gearbox::{self as old, Inputs, OverRev, Sequential};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::control::{DrivetrainConfig, DrivetrainControl};
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::paddles::{Paddles, PaddlesConfig};
use dryverpunk_input::gearbox::refusal::Refused;
use dryverpunk_input::gearbox::shifter::{Selection, Shifter, ShifterInput, Source};
use dryverpunk_input::gearbox::stall::StallCause;

mod common;
use common::avenger::{BANDS, FORWARD, MAX_SPEEDS, MIN_SPEEDS, RANGE, car};
use common::{LeverOrPaddle, Random, controls_with_instant_lever, lever_at, limiter_speeds};

#[test]
fn the_paddles_drive_the_gearbox_as_before() {
    let mut config = DrivetrainConfig::default();
    // A gear would wait for the engine.
    config.rev_match.enabled = false;
    let mut control = DrivetrainControl::new(
        config,
        Box::new(Paddles::new(PaddlesConfig::default(), None)),
    );
    let mut car = car();
    let mut raw = RawControls::default();
    let mut controls = Controls::default();

    let limiter_speeds = limiter_speeds(&BANDS, RANGE);
    let over_rev = OverRev {
        max_speeds: &MAX_SPEEDS,
        limiter_speeds: &limiter_speeds,
        forward: FORWARD,
        guard: config.refusal.over_rev_guard,
    };
    let mut old_paddles = Sequential::default();
    let mut old_pedal = old::ClutchPedal::default();
    let (mut old_last_gear, mut old_brake_latch) = (1, false);
    let mut last_non_neutral_gear = Gear::Forward(1);
    let mut last_forward_gear = None;
    let mut gear_in = Gear::Neutral;

    let mut random = Random::new();
    let now = Instant::now();
    let (mut speed_m_s, mut acceleration) = (0.0_f32, 0.0_f32);
    let (mut pedal_in_gear, mut neutral, mut reverse, mut driven) = (0, 0, 0, 0);
    let (mut opened_automatically, mut refusals) = (0, 0);

    for tick in 0..500_000 {
        if random.below(60) == 0 {
            acceleration = random.share() - 0.5;
        }
        speed_m_s = (speed_m_s + acceleration).clamp(-8.0, 55.0);
        if random.below(80) == 0 {
            raw.throttle = AxisRange::PEDAL.value_at(random.below(2) as f32);
        }
        if random.below(20) == 0 {
            raw.clutch = AxisRange::PEDAL.value_at(random.share());
        }
        if random.below(40) == 0 {
            let position = if random.below(2) == 0 {
                0.0
            } else {
                random.share()
            };
            raw.brake = AxisRange::PEDAL.value_at(position);
        }
        if random.below(80) == 0 {
            raw.handbrake = i32::from(random.below(4) == 0);
        }
        // One at a time: both at once is a new rule.
        let mut down_pressed = false;
        match random.below(12) {
            0 => raw.paddle_up = 1 - raw.paddle_up,
            1 => {
                raw.paddle_down = 1 - raw.paddle_down;
                down_pressed = raw.paddle_down == 1;
            }
            _ => {}
        }

        controls.update(&raw, now);

        let pedal_down = old_pedal.update(
            controls.clutch.position(),
            controls.clutch.config.press_point,
        );
        let (paddle_up, paddle_down) = (raw.paddle_up == 1, raw.paddle_down == 1);
        if down_pressed && old::downshift_waits(old_paddles.gear(), speed_m_s, &over_rev) {
            old_paddles.hold(paddle_up, paddle_down); // refused
        } else {
            old_paddles.clutch(pedal_down);
            old_paddles.update(paddle_up, paddle_down, None, FORWARD, speed_m_s);
        }
        let stall_speeds = old::stall_speeds(
            FORWARD,
            &BANDS,
            RANGE,
            config.stall.max_share_of_min_speed,
            false,
            controls.throttle.position(),
        );
        let selected = old_paddles.fit(&stall_speeds, speed_m_s);
        let written = Some(gear_in.into_game_int());
        let refused = old::refuses_over_rev(
            Some(selected),
            written,
            last_forward_gear.map_or(0, i32::from),
            speed_m_s,
            &over_rev,
        );
        let gear = if refused { Gear::Neutral } else { selected };
        gear_in = gear;
        if gear != Gear::Neutral {
            last_non_neutral_gear = gear;
        }
        if let Gear::Forward(n) = gear {
            last_forward_gear = Some(n);
        }

        let old_auto_clutch = old::decide(
            gear,
            FORWARD,
            &mut old_last_gear,
            &mut old_brake_latch,
            false,
            false,
            &Inputs {
                shifter: Some(gear),
                clutch_in: pedal_down,
                slipping: false,
                choked: false,
                dead: false,
                own_clutch: false,
                was_stalled: false,
                revving: false,
                brake: controls.brake.position(),
                throttle: controls.throttle.position(),
                handbrake: raw.handbrake == 1,
                speed: speed_m_s,
                forward_gears: Some(FORWARD),
                min_speeds: &MIN_SPEEDS,
                strict_clutch: false,
                stall_speeds: &stall_speeds,
                refused: None,
                hill_hold: false,
                paddles: true,
                blocked: false,
                throttle_start: true,
            },
        )
        .auto_clutch;
        // New: at any speed.
        let handbrake_turn = raw.handbrake == 1 && controls.throttle.position() <= 0.1;
        let auto_clutch = old_auto_clutch || handbrake_turn;

        car.motion.speed_m_s = speed_m_s;
        let decision = control.update(&controls, &mut car, false, now);

        let at = format!("tick {tick} at {speed_m_s} m/s, {raw:?}");
        assert_eq!(decision.selection.gear, selected, "{at}");
        assert_eq!(
            decision.refused,
            refused.then_some(Refused::OverRev),
            "{at}"
        );
        let gearbox = &car.drivetrain.gearbox;
        // In with the clutch pressed too.
        assert_eq!(gearbox.current_gear, gear, "{at}");
        assert_eq!(gearbox.last_forward_gear, last_forward_gear, "{at}");
        assert_eq!(
            decision.last_non_neutral_gear, last_non_neutral_gear,
            "{at}"
        );
        assert_eq!(
            car.drivetrain.clutch.disengaged_automatically, auto_clutch,
            "{at}"
        );
        assert_eq!(
            car.drivetrain.clutch.disengaged_by_pedal, pedal_down,
            "{at}"
        );
        let game_gear = (!pedal_down && !auto_clutch && gear != Gear::Neutral).then_some(gear);
        assert_eq!(decision.game_gear, game_gear, "{at}");

        pedal_in_gear += u32::from(pedal_down && gear != Gear::Neutral);
        opened_automatically += u32::from(auto_clutch && !pedal_down && gear != Gear::Neutral);
        refusals += u32::from(refused);
        neutral += u32::from(gear == Gear::Neutral);
        reverse += u32::from(gear == Gear::Reverse);
        driven += u32::from(game_gear.is_some());
    }
    println!(
        "pedal in gear {pedal_in_gear}, opened automatically {opened_automatically}, refused {refusals}, neutral {neutral}, reverse {reverse}, driven {driven}"
    );
    assert!(
        [
            pedal_in_gear,
            opened_automatically,
            refusals,
            neutral,
            reverse,
            driven
        ]
        .iter()
        .all(|n| *n > 50)
    );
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
