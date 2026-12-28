//! Gears refused for the car's speed, against the old gearbox, through `DrivetrainControl`.

use std::time::Instant;

use dryverpunk_core::gearbox::{self as old, GearBands, OverRev, OverRevHold};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::control::{DrivetrainConfig, DrivetrainControl};
use dryverpunk_input::gearbox::input::Controls;
use dryverpunk_input::gearbox::refusal::{RefusalConfig, Refused};
use dryverpunk_input::gearbox::shifter::{Selection, Shifter, ShifterInput, Source};
use dryverpunk_logic::car::{EngineSpec, GearSpec};

// The Type-66 Avenger.
const MIN_SPEEDS: [f32; 7] = [0.0, 12.0, 21.0, 27.0, 32.0, 36.0, 39.0];
const MAX_SPEEDS: [f32; 7] = [14.0, 22.0, 28.0, 33.0, 37.0, 40.0, 44.5];
const MIN_RPMS: [f32; 7] = [4488.0, 4620.0, 4824.0, 5168.0, 5382.0, 5600.0, 5832.0];
const MAX_RPMS: [f32; 7] = [6600.0, 6600.0, 6700.0, 6800.0, 6900.0, 7000.0, 8100.0];
const RANGE: (f32, f32) = (800.0, 8100.0);
const FORWARD: i32 = 7;

/// A gear from the lever, or from the paddles while the up paddle is held.
struct LeverOrPaddle;

impl Shifter for LeverOrPaddle {
    type Position = Selection;

    fn update(&mut self, input: &ShifterInput, _: Instant) -> Selection {
        Selection {
            gear: input.controls.raw_lever_position.unwrap_or(Gear::Neutral),
            source: if input.controls.paddle_up {
                Source::Paddles
            } else {
                Source::Lever
            },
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

fn as_number(gear: Gear) -> i32 {
    match gear {
        Gear::Neutral => -1,
        Gear::Reverse => 0,
        Gear::Forward(n) => i32::from(n),
    }
}

#[test]
fn refuses_for_speed_as_before() {
    for guard in [false, true] {
        drive(guard);
    }
}

fn drive(guard: bool) {
    let mut control = DrivetrainControl::new(
        DrivetrainConfig {
            refusal: RefusalConfig {
                over_rev_guard: guard,
                ..RefusalConfig::default()
            },
            ..DrivetrainConfig::default()
        },
        Box::new(LeverOrPaddle),
    );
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

    let bands = GearBands {
        min_speeds: &MIN_SPEEDS,
        max_speeds: &MAX_SPEEDS,
        min_rpms: &MIN_RPMS,
        max_rpms: &MAX_RPMS,
    };
    let limiter_speeds: Vec<f32> = (1..=FORWARD)
        .map(|gear| old::limiter_speed(gear, &bands, RANGE).unwrap_or(f32::NAN))
        .collect();
    let over_rev = OverRev {
        max_speeds: &MAX_SPEEDS,
        limiter_speeds: &limiter_speeds,
        forward: FORWARD,
        guard,
    };
    let mut hold = OverRevHold::default();
    let (mut gear_in, mut last_forward) = (Gear::Neutral, 0);

    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let now = Instant::now();
    let mut controls = Controls::default();
    let (mut speed_m_s, mut acceleration) = (0.0_f32, 0.0_f32);
    let (mut over_revs, mut reverses, mut only_remembered, mut kept_in) = (0, 0, 0, 0);

    for tick in 0..500_000 {
        if random.below(60) == 0 {
            acceleration = random.below(101) as f32 / 100.0 - 0.5;
        }
        speed_m_s = (speed_m_s + acceleration).clamp(-8.0, 55.0);
        if random.below(40) == 0 {
            controls.raw_lever_position = Some(match random.below(9) {
                0 => Gear::Reverse,
                1 => Gear::Neutral,
                n => Gear::Forward(n as u8 - 1),
            });
        }
        if random.below(30) == 0 {
            controls.clutch = random.below(2) as f32;
        }
        if random.below(200) == 0 {
            controls.paddle_up = !controls.paddle_up;
        }

        let selected = controls.raw_lever_position;
        let written = Some(as_number(gear_in));
        let too_fast = old::refuses_over_rev(selected, written, last_forward, speed_m_s, &over_rev)
            || old::refuses_reverse(selected, written, speed_m_s);
        let old_refused = hold
            .update(
                too_fast,
                selected,
                !controls.paddle_up,
                controls.clutch > 0.5,
                now,
            )
            .then_some(if selected == Some(Gear::Reverse) {
                Refused::RollingForward
            } else {
                Refused::OverRev
            });
        // In with the clutch pressed too.
        let selected = selected.unwrap_or(Gear::Neutral);
        gear_in = if old_refused.is_some() {
            Gear::Neutral
        } else {
            selected
        };
        if let Gear::Forward(n) = gear_in {
            last_forward = i32::from(n);
        }

        car.motion.speed_m_s = speed_m_s;
        let decision = control.update(&controls, &mut car, now);
        let at = format!("tick {tick} at {speed_m_s} m/s, guard {guard}, {controls:?}");
        assert_eq!(decision.refused, old_refused, "{at}");
        assert_eq!(car.drivetrain.gearbox.current_gear, gear_in, "{at}");
        assert!(
            old_refused.is_none() || decision.game_gear.is_none(),
            "{at}"
        );

        over_revs += u32::from(old_refused == Some(Refused::OverRev));
        reverses += u32::from(old_refused == Some(Refused::RollingForward));
        only_remembered += u32::from(old_refused.is_some() && !too_fast);
        kept_in += u32::from(matches!(gear_in, Gear::Forward(n)
                if old::over_revs(i32::from(n), speed_m_s, &over_rev, false)));
    }
    println!(
        "over-revs {over_revs}, reverses {reverses}, only remembered {only_remembered}, kept in {kept_in}"
    );
    assert!(
        [over_revs, reverses, only_remembered, kept_in]
            .iter()
            .all(|n| *n > 50)
    );
}
