//! Random drives with the paddles and the pedals through `DrivetrainControl` and the old
//! gearbox's parts: the same gears on every tick.

use std::time::Instant;

use dryverpunk_core::gearbox::{self as old, GearBands, Inputs, OverRev, Sequential};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::control::{DrivetrainConfig, DrivetrainControl};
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

const BANDS: GearBands = GearBands {
    min_speeds: &MIN_SPEEDS,
    max_speeds: &MAX_SPEEDS,
    min_rpms: &MIN_RPMS,
    max_rpms: &MAX_RPMS,
};

fn gears() -> Vec<GearSpec> {
    (0..MIN_SPEEDS.len())
        .map(|i| GearSpec {
            min_speed_m_s: MIN_SPEEDS[i],
            max_speed_m_s: MAX_SPEEDS[i],
            min_rpm: MIN_RPMS[i],
            max_rpm: MAX_RPMS[i],
            torque_multiplier: 1.0,
        })
        .collect()
}

/// Stopped, in neutral.
fn car() -> Car {
    let mut car = Car::default();
    car.engine.spec = EngineSpec {
        idle_rpm: RANGE.0,
        max_rpm: RANGE.1,
        ..EngineSpec::default()
    };
    car.drivetrain.gearbox.gears = gears();
    car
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

#[test]
fn the_paddles_drive_the_gearbox_as_before() {
    let config = DrivetrainConfig::default();
    let mut control = DrivetrainControl::new(
        config,
        Box::new(Paddles::new(PaddlesConfig::default(), None)),
    );
    let mut car = car();
    let mut controls = Controls::default();

    let limiter_speeds: Vec<f32> = (1..=FORWARD)
        .map(|gear| old::limiter_speed(gear, &BANDS, RANGE).unwrap_or(f32::NAN))
        .collect();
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

    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let now = Instant::now();
    let (mut speed_m_s, mut acceleration) = (0.0_f32, 0.0_f32);
    let (mut pedal_in_gear, mut neutral, mut reverse, mut driven) = (0, 0, 0, 0);
    let (mut opened_automatically, mut refusals) = (0, 0);

    for tick in 0..500_000 {
        if random.below(60) == 0 {
            acceleration = random.below(101) as f32 / 100.0 - 0.5;
        }
        speed_m_s = (speed_m_s + acceleration).clamp(-8.0, 55.0);
        if random.below(80) == 0 {
            controls.throttle = random.below(2) as f32;
        }
        if random.below(20) == 0 {
            controls.clutch = random.below(101) as f32 / 100.0;
        }
        if random.below(40) == 0 {
            controls.brake = if random.below(2) == 0 {
                0.0
            } else {
                random.below(101) as f32 / 100.0
            };
        }
        if random.below(80) == 0 {
            controls.handbrake = random.below(4) == 0;
        }
        // One at a time: both at once is a new rule.
        let mut down_pressed = false;
        match random.below(12) {
            0 => controls.paddle_up = !controls.paddle_up,
            1 => {
                controls.paddle_down = !controls.paddle_down;
                down_pressed = controls.paddle_down;
            }
            _ => {}
        }

        let pedal_down = old_pedal.update(controls.clutch, config.clutch.pedal_engage_point);
        let (paddle_up, paddle_down) = (controls.paddle_up, controls.paddle_down);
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
            controls.throttle,
        );
        let selected = old_paddles.fit(&stall_speeds, speed_m_s);
        let written = Some(match gear_in {
            Gear::Neutral => -1,
            Gear::Reverse => 0,
            Gear::Forward(n) => i32::from(n),
        });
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
                brake: controls.brake,
                throttle: controls.throttle,
                handbrake: controls.handbrake,
                speed: speed_m_s,
                forward_gears: Some(FORWARD),
                min_speeds: &MIN_SPEEDS,
                strict_clutch: false,
                stall_speeds: &stall_speeds,
                refused: None,
                hill_hold: false,
                paddles: true,
                blocked: false,
            },
        )
        .auto_clutch;
        // New: at any speed.
        let handbrake_turn = controls.handbrake && controls.throttle <= 0.1;
        let auto_clutch = old_auto_clutch || handbrake_turn;

        car.motion.speed_m_s = speed_m_s;
        let decision = control.update(&controls, &mut car, now);

        let at = format!("tick {tick} at {speed_m_s} m/s, {controls:?}");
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
        let mut car = car();
        car.motion.speed_m_s = 25.0;
        let start = |gear| Selection {
            gear,
            source: Source::Paddles,
        };

        // The old car: in 5th, with the clutch pressed and the up paddle held.
        control.restart(start(Gear::Forward(4)), &mut car);
        let mut controls = Controls {
            clutch: 1.0,
            paddle_up: true,
            ..Controls::default()
        };
        let decision = control.update(&controls, &mut car, now);
        assert_eq!(decision.selection.gear, Gear::Forward(5));
        assert_eq!(decision.game_gear, None);

        car.motion.speed_m_s = if gear == Gear::Forward(3) { 25.0 } else { 0.0 };
        control.restart(start(gear), &mut car);
        assert_eq!(car.drivetrain.gearbox.current_gear, gear);
        assert_eq!(car.drivetrain.gearbox.last_forward_gear, last_forward_gear);

        // Within the release margin: only a pedal still counted as pressed would stay so. The
        // held paddle isn't a new press.
        controls.clutch = 0.45;
        let decision = control.update(&controls, &mut car, now);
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
    let hard_brake = Controls {
        brake: 1.0,
        ..Controls::default()
    };
    let braking_to_a_stop = Controls {
        brake: 0.3,
        ..Controls::default()
    };
    let handbrake = Controls {
        handbrake: true,
        ..Controls::default()
    };
    for (controls, speed_m_s) in [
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
            car.motion.speed_m_s = speed_m_s;
            let decision = control.update(&controls, &mut car, Instant::now());

            let at = format!("strict clutch {strict_clutch}, {source:?}, {controls:?}");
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
    let mut controls = Controls {
        brake: 1.0,
        ..Controls::default()
    };
    control.update(&controls, &mut car, now);
    assert!(!car.drivetrain.clutch.disengaged_automatically);

    // Eased off, not released.
    controls.brake = 0.3;
    controls.paddle_up = true;
    control.update(&controls, &mut car, now);
    assert!(car.drivetrain.clutch.disengaged_automatically);
}

/// `after` while the up paddle is held.
struct TakesOver {
    before: Selection,
    after: Selection,
}

impl Shifter for TakesOver {
    type Position = Selection;

    fn update(&mut self, input: &ShifterInput, _: Instant) -> Selection {
        if input.controls.paddle_up {
            self.after
        } else {
            self.before
        }
    }

    fn restart(&mut self, _: Selection) {}
}
