//! The H-shifter, alone and with the paddles, against the old gearbox.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox::{
    self as old, GearBands, GearSpeeds, HighGears, LeverStart, OverRev, Sequential, SettledGear,
};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::control::DrivetrainConfig;
use dryverpunk_input::gearbox::input::Controls;
use dryverpunk_input::gearbox::lever::{HShifter, LeverConfig};
use dryverpunk_input::gearbox::paddles::{Paddles, PaddlesConfig};
use dryverpunk_input::gearbox::shifter::{Selection, Shifter, ShifterInput, Source};
use dryverpunk_logic::car::{EngineSpec, GearSpec};

// The Type-66 Avenger, and an 8th gear.
const MIN_SPEEDS: [f32; 8] = [0.0, 12.0, 21.0, 27.0, 32.0, 36.0, 39.0, 43.0];
const MAX_SPEEDS: [f32; 8] = [14.0, 22.0, 28.0, 33.0, 37.0, 40.0, 44.5, 55.0];
const MIN_RPMS: [f32; 8] = [
    4488.0, 4620.0, 4824.0, 5168.0, 5382.0, 5600.0, 5832.0, 5900.0,
];
const MAX_RPMS: [f32; 8] = [
    6600.0, 6600.0, 6700.0, 6800.0, 6900.0, 7000.0, 7500.0, 8100.0,
];
const RANGE: (f32, f32) = (800.0, 8100.0);
const FORWARD: i32 = 8;
const LEVER_GEARS: u8 = 6;
const TICK: Duration = Duration::from_millis(16);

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

/// The old parts that turned the raw position into a gear.
#[derive(Default)]
struct OldLever {
    lever: old::Lever,
    start: LeverStart,
    settled_gear: SettledGear,
    high_gears: HighGears,
}

impl OldLever {
    /// `None` until the lever moves.
    fn update(&mut self, raw: Gear, car: &Car, strict: bool, now: Instant) -> Option<Gear> {
        let last_forward = car.drivetrain.gearbox.last_forward_gear;
        let last = self
            .settled_gear
            .update(last_forward.map_or(0, i32::from), now);
        let speeds = GearSpeeds {
            min: &MIN_SPEEDS,
            max: &MAX_SPEEDS,
            stall_share: if strict { 1.0 } else { 0.5 },
        };
        let position = self.start.update(self.lever.update(raw, now))?;
        let speed_m_s = car.motion.speed_m_s;
        Some(
            self.high_gears
                .update(position, FORWARD, last, speed_m_s, &speeds),
        )
    }
}

/// Mostly up and down through the gears, as a driver does.
fn next_position(random: &mut Random) -> Gear {
    match random.below(12) {
        0..=3 => Gear::Neutral,
        4 => Gear::Reverse,
        5..=7 => Gear::Forward(6),
        8 | 9 => Gear::Forward(1),
        10 => Gear::Forward(2),
        _ => Gear::Forward(3 + random.below(3) as u8),
    }
}

#[test]
fn the_lever_picks_the_same_gears() {
    for strict_clutch in [false, true] {
        let config = DrivetrainConfig {
            strict_clutch,
            ..DrivetrainConfig::default()
        };
        let mut h_shifter = HShifter::new(LeverConfig::default(), LEVER_GEARS);
        let mut old_lever = OldLever::default();
        let mut car = car();
        let mut controls = Controls::default();
        let mut raw_position = Gear::Neutral;
        let mut random = Random(0x9E37_79B9_7F4A_7C15);
        let start = Instant::now();
        let (mut high_gears, mut was_high) = (0, false);

        for tick in 0..500_000 {
            let now = start + TICK * tick;
            if random.below(30) == 0 {
                raw_position = next_position(&mut random);
            }
            if random.below(20) == 0 {
                car.motion.speed_m_s = random.below(560) as f32 / 10.0 - 4.0;
            }
            controls.raw_lever_position = Some(raw_position);

            let selection = h_shifter.update(
                &ShifterInput {
                    controls: &controls,
                    car: &car,
                    config: &config,
                },
                now,
            );
            let old_gear = old_lever
                .update(raw_position, &car, strict_clutch, now)
                .unwrap_or(Gear::Neutral);
            assert_eq!(
                selection.gear, old_gear,
                "tick {tick}, lever at {raw_position:?}, {:?}, strict clutch {strict_clutch}",
                car.motion
            );

            if let Gear::Forward(gear) = selection.gear {
                car.drivetrain.gearbox.last_forward_gear = Some(gear);
            }
            let high = matches!(selection.gear, Gear::Forward(gear) if gear > LEVER_GEARS);
            high_gears += u32::from(high && !was_high);
            was_high = high;
        }
        println!("strict clutch {strict_clutch}: {high_gears} times into a high gear");
        assert!(high_gears > 50);
    }
}

/// Whether the old paddles' press changes the gear.
fn press_shifts(gear: Gear, up: bool, clutch_in: bool, speed_m_s: f32, over_rev: &OverRev) -> bool {
    match (gear, up) {
        (Gear::Forward(gear), true) => i32::from(gear) < FORWARD,
        (Gear::Forward(1), false) => clutch_in || speed_m_s.abs() < 4.0,
        (Gear::Forward(_), false) => !old::downshift_waits(gear, speed_m_s, over_rev),
        (Gear::Neutral, true) => speed_m_s >= -1.0,
        (Gear::Neutral, false) => speed_m_s <= 1.0,
        (Gear::Reverse, up) => up,
    }
}

#[test]
fn the_lever_and_the_paddles_work_together_as_before() {
    let config = DrivetrainConfig::default();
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
        guard: false,
    };
    let stall_speeds = old::stall_speeds(FORWARD, &bands, RANGE, 0.5, false, 0.0);

    let mut paddles = both();
    let mut old_lever = OldLever::default();
    let mut old_paddles = Sequential::default();
    let mut car = car();
    let mut controls = Controls::default();
    let mut raw_position = Gear::Neutral;
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let start = Instant::now();
    let (mut from_lever, mut from_paddles, mut refused, mut stepped_down) = (0, 0, 0, 0);

    for tick in 0..500_000 {
        let now = start + TICK * tick;
        if random.below(60) == 0 {
            raw_position = next_position(&mut random);
        }
        if random.below(20) == 0 {
            car.motion.speed_m_s = random.below(560) as f32 / 10.0 - 4.0;
        }
        if random.below(50) == 0 {
            car.drivetrain.clutch.disengaged_by_pedal = random.below(2) == 0;
        }
        controls.raw_lever_position = Some(raw_position);
        let (up_held, down_held) = (controls.paddle_up, controls.paddle_down);
        // One at a time: both at once is a new rule.
        match random.below(24) {
            0 => controls.paddle_up = !controls.paddle_up,
            1 => controls.paddle_down = !controls.paddle_down,
            _ => {}
        }
        let (up, down) = (controls.paddle_up, controls.paddle_down);
        let speed_m_s = car.motion.speed_m_s;
        let clutch_in = car.drivetrain.clutch.disengaged_by_pedal;

        let selection = paddles.update(
            &ShifterInput {
                controls: &controls,
                car: &car,
                config: &config,
            },
            now,
        );

        let lever = old_lever.update(raw_position, &car, false, now);
        old_paddles.clutch(clutch_in);
        // The lever first, then a press if it shifts: a refused one changes nothing now.
        old_paddles.update(up_held, down_held, lever, FORWARD, speed_m_s);
        let pressed = (up && !up_held) || (down && !down_held);
        if pressed
            && !press_shifts(
                old_paddles.gear(),
                up && !up_held,
                clutch_in,
                speed_m_s,
                &over_rev,
            )
        {
            old_paddles.hold(up, down);
            refused += 1;
        } else {
            old_paddles.update(up, down, lever, FORWARD, speed_m_s);
        }
        let picked = old_paddles.gear();
        let old_gear = old_paddles.fit(&stall_speeds, speed_m_s);

        let at = format!("tick {tick}, {:?}, {controls:?}", car.motion);
        assert_eq!(selection.gear, old_gear, "{at}");
        assert_eq!(
            selection.source == Source::Lever,
            old_paddles.from_lever(),
            "{at}"
        );
        if let Gear::Forward(gear) = selection.gear {
            car.drivetrain.gearbox.last_forward_gear = Some(gear);
        }
        from_lever += u32::from(selection.source == Source::Lever);
        from_paddles += u32::from(selection.source == Source::Paddles);
        stepped_down += u32::from(old_gear != picked);
    }
    println!(
        "from the lever {from_lever}, the paddles {from_paddles}, refused {refused}, stepped down {stepped_down}"
    );
    assert!(
        [from_lever, from_paddles, refused, stepped_down]
            .iter()
            .all(|n| *n > 50)
    );
}

/// The paddles with an H-shifter.
fn both() -> Paddles {
    let h_shifter = HShifter::new(LeverConfig::default(), LEVER_GEARS);
    Paddles::new(PaddlesConfig::default(), Some(h_shifter))
}

/// Holds the controls for 100 ms: the selection at the end.
fn hold(
    shifter: &mut dyn Shifter<Position = Selection>,
    controls: &Controls,
    car: &Car,
    now: &mut Instant,
) -> Selection {
    let config = DrivetrainConfig::default();
    let input = ShifterInput {
        controls,
        car,
        config: &config,
    };
    shifter.update(&input, *now);
    *now += Duration::from_millis(100);
    shifter.update(&input, *now)
}

fn lever_at(gear: Gear) -> Controls {
    Controls {
        raw_lever_position: Some(gear),
        ..Controls::default()
    }
}

fn selection(gear: u8, source: Source) -> Selection {
    Selection {
        gear: Gear::Forward(gear),
        source,
    }
}

#[test]
fn a_refused_downshift_leaves_the_gear_the_levers() {
    let mut paddles = both();
    let mut car = car();
    car.motion.speed_m_s = 35.0;
    let mut now = Instant::now();
    hold(&mut paddles, &lever_at(Gear::Neutral), &car, &mut now);
    let mut controls = lever_at(Gear::Forward(4));
    let fourth_from_the_lever = selection(4, Source::Lever);
    assert_eq!(
        hold(&mut paddles, &controls, &car, &mut now),
        fourth_from_the_lever
    );

    controls.paddle_down = true;
    assert_eq!(
        hold(&mut paddles, &controls, &car, &mut now),
        fourth_from_the_lever
    );
}

#[test]
fn a_lever_move_into_the_paddles_gear_makes_it_the_levers() {
    let mut paddles = both();
    let mut car = car();
    car.motion.speed_m_s = 25.0;
    let mut now = Instant::now();
    hold(&mut paddles, &lever_at(Gear::Forward(4)), &car, &mut now);
    paddles.restart(selection(3, Source::Paddles));

    // Resting where it was left: ignored.
    let resting = hold(&mut paddles, &lever_at(Gear::Forward(4)), &car, &mut now);
    assert_eq!(resting, selection(3, Source::Paddles));
    let moved = hold(&mut paddles, &lever_at(Gear::Forward(3)), &car, &mut now);
    assert_eq!(moved, selection(3, Source::Lever));
}

#[test]
fn a_seven_gear_shifter_has_its_own_7th() {
    let mut h_shifter = HShifter::new(LeverConfig::default(), 7);
    let mut car = car();
    car.motion.speed_m_s = 44.0;
    car.drivetrain.gearbox.last_forward_gear = Some(7);
    let mut now = Instant::now();
    for _ in 0..5 {
        hold(&mut h_shifter, &lever_at(Gear::Neutral), &car, &mut now);
    }
    let seventh = hold(&mut h_shifter, &lever_at(Gear::Forward(7)), &car, &mut now);
    assert_eq!(seventh, selection(7, Source::Lever));
    let eighth = hold(&mut h_shifter, &lever_at(Gear::Forward(1)), &car, &mut now);
    assert_eq!(eighth, selection(8, Source::Lever));
}
