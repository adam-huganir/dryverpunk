//! The PRND selector against the old one.

use std::time::Instant;

use dryverpunk_core::gearbox::{self as old, LeverStart};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::control::DrivetrainConfig;
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::pedals::GamePedals;
use dryverpunk_input::gearbox::prnd::{Prnd, PrndConfig, PrndSelector};
use dryverpunk_input::gearbox::shifter::{Shifter, ShifterInput};

mod common;
use common::{Driver, Random, TICK, car_at, gates_in, lever_at};

const CREEP_THROTTLE: f32 = 0.25;
const TOO_FAST_M_S: f32 = 10.0;

/// Released, pressed all the way, or in between.
fn pedal(random: &mut Random) -> f32 {
    match random.below(4) {
        0 | 1 => 0.0,
        2 => 1.0,
        _ => random.share(),
    }
}

fn from_old(position: old::Prnd) -> Prnd {
    match position {
        old::Prnd::P => Prnd::Park,
        old::Prnd::R => Prnd::Reverse,
        old::Prnd::N => Prnd::Neutral,
        old::Prnd::D => Prnd::Drive,
    }
}

#[test]
fn positions_and_pedals_are_the_same() {
    let config = DrivetrainConfig::default();
    let mut selector = PrndSelector::new(PrndConfig::default());
    let mut old_selector = old::PrndSelector::default();
    let mut old_lever = old::Lever::default();
    let mut old_lever_start = LeverStart::default();
    let mut car = Car::default();
    let mut raw = RawControls::default();
    let mut menu_open = false;
    let mut controls = Controls::default();
    let mut raw_position = Gear::Neutral;
    let mut ticks_in_position = 0;
    let mut random = Random::new();
    let start = Instant::now();
    let mut ticks_in = [0; 4];
    let (mut waiting, mut creeping, mut menu_presses) = (0, 0, 0);

    for tick in 0..500_000 {
        let now = start + TICK * tick;
        ticks_in_position += 1;
        // The lever working in a menu is a new rule: it rests, and the car keeps its speed.
        if !menu_open && random.below(60) == 0 {
            raw_position = match random.below(4) {
                0 => Gear::Neutral,
                1 => Gear::Reverse,
                _ => Gear::Forward(1 + random.below(6) as u8),
            };
            ticks_in_position = 0;
        }
        if !menu_open && random.below(20) == 0 {
            car.motion.speed_m_s = match random.below(3) {
                0 => 0.0,
                1 => random.below(400) as f32 / 100.0 - 2.0,
                _ => random.below(300) as f32 / 10.0 - 10.0,
            };
        }
        if random.below(15) == 0 {
            raw.throttle = AxisRange::PEDAL.value_at(pedal(&mut random));
            raw.brake = AxisRange::PEDAL.value_at(pedal(&mut random));
        }
        if menu_open {
            menu_open = random.below(20) != 0;
        } else {
            menu_open = ticks_in_position > 5 && random.below(200) == 0;
        }
        raw.shifter = gates_in(raw_position);
        let (up_held, down_held) = (raw.paddle_up == 1, raw.paddle_down == 1);
        // One at a time: both at once is a new rule.
        match random.below(24) {
            0 => raw.paddle_up = 1 - raw.paddle_up,
            1 => raw.paddle_down = 1 - raw.paddle_down,
            _ => {}
        }
        let (up, down) = (raw.paddle_up == 1, raw.paddle_down == 1);
        let speed_m_s = car.motion.speed_m_s;

        controls.update(&raw, now);
        let position = selector.update(
            &ShifterInput {
                controls: &controls,
                car: &car,
                config: &config,
                menu_open,
            },
            now,
        );
        let pedals = selector.game_pedals(&controls, &car);

        let lever = old_lever_start.update(old_lever.update(raw_position, now));
        let old_position = if menu_open {
            old_selector.hold(up, down)
        } else {
            old_selector.update(up, down, lever, speed_m_s)
        };
        let old_pedals = old::prnd_pedals(
            old_position,
            controls.throttle.position(),
            controls.brake.position(),
            speed_m_s,
            CREEP_THROTTLE,
        );

        let at = format!(
            "tick {tick}, {:?}, {raw:?}, menu open {menu_open}",
            car.motion
        );
        assert_eq!(position, from_old(old_position), "{at}");
        assert_eq!(
            pedals,
            GamePedals {
                accelerate: old_pedals.accel,
                decelerate: old_pedals.decel,
            },
            "{at}"
        );
        assert_eq!(selector.holds_handbrake(), old_pedals.hold, "{at}");

        ticks_in[position as usize] += 1;
        let pressed = (up && !up_held) || (down && !down_held);
        menu_presses += u32::from(pressed && menu_open);
        waiting += u32::from(raw_position == Gear::Reverse && position != Prnd::Reverse);
        creeping +=
            u32::from(pedals.accelerate.max(pedals.decelerate) > controls.throttle.position());
    }
    println!(
        "P, R, N, D {ticks_in:?}, waiting {waiting}, creeping {creeping}, presses in a menu {menu_presses}"
    );
    assert!(ticks_in.iter().all(|ticks| *ticks > 1000));
    assert!([waiting, creeping, menu_presses].iter().all(|n| *n > 50));
}

#[test]
fn reverse_waits_for_the_car_to_slow_down() {
    let mut selector = PrndSelector::new(PrndConfig::default());
    let mut driver = Driver::new();
    let too_fast = car_at(TOO_FAST_M_S);
    let reverse = lever_at(Gear::Reverse);
    driver.hold(&mut selector, &lever_at(Gear::Neutral), &too_fast);
    assert_eq!(
        driver.hold(&mut selector, &reverse, &too_fast),
        Prnd::Neutral
    );
    assert_eq!(
        driver.hold(&mut selector, &reverse, &car_at(0.5)),
        Prnd::Reverse
    );
}

#[test]
fn a_refused_press_cancels_the_waiting_lever_move() {
    let mut selector = PrndSelector::new(PrndConfig::default());
    let mut driver = Driver::new();
    let too_fast = car_at(TOO_FAST_M_S);
    let reverse = lever_at(Gear::Reverse);
    driver.hold(&mut selector, &lever_at(Gear::Neutral), &too_fast);
    driver.hold(&mut selector, &reverse, &too_fast);
    let paddle_down = RawControls {
        paddle_down: 1,
        ..reverse
    };
    driver.hold(&mut selector, &paddle_down, &too_fast);
    assert_eq!(
        driver.hold(&mut selector, &reverse, &car_at(0.0)),
        Prnd::Neutral
    );
}

#[test]
fn a_reading_that_comes_back_is_not_a_lever_move() {
    let mut selector = PrndSelector::new(PrndConfig::default());
    let mut driver = Driver::new();
    let car = car_at(0.0);
    let in_gear = lever_at(Gear::Forward(1));
    driver.hold(&mut selector, &lever_at(Gear::Neutral), &car);
    assert_eq!(driver.hold(&mut selector, &in_gear, &car), Prnd::Drive);
    let paddle_down = RawControls {
        paddle_down: 1,
        ..in_gear
    };
    driver.hold(&mut selector, &paddle_down, &car);
    driver.hold(&mut selector, &RawControls::default(), &car);
    assert_eq!(driver.hold(&mut selector, &in_gear, &car), Prnd::Neutral);
}

fn tracked(raw: &RawControls) -> Controls {
    let mut controls = Controls::default();
    controls.update(raw, Instant::now());
    controls
}

#[test]
fn the_handbrake_stops_the_creep() {
    let mut selector = PrndSelector::new(PrndConfig::default());
    let car = car_at(0.0);
    for position in [Prnd::Drive, Prnd::Reverse] {
        selector.restart(position);
        let released = selector.game_pedals(&Controls::default(), &car);
        assert_eq!(
            released.accelerate.max(released.decelerate),
            CREEP_THROTTLE,
            "{position:?}"
        );
        let handbrake = RawControls {
            handbrake: 1,
            ..RawControls::default()
        };
        assert_eq!(
            selector.game_pedals(&tracked(&handbrake), &car),
            GamePedals::default(),
            "{position:?}"
        );
    }
    selector.restart(Prnd::Drive);
    let both = RawControls {
        handbrake: 1,
        throttle: AxisRange::PEDAL.value_at(0.6),
        ..RawControls::default()
    };
    assert_eq!(selector.game_pedals(&tracked(&both), &car).accelerate, 0.6);
}

#[test]
fn it_starts_the_way_the_car_rolls() {
    assert_eq!(Prnd::starting_at(0.0), Prnd::Neutral);
    assert_eq!(Prnd::starting_at(1.0), Prnd::Neutral);
    assert_eq!(Prnd::starting_at(-1.0), Prnd::Neutral);
    assert_eq!(Prnd::starting_at(1.1), Prnd::Drive);
    assert_eq!(Prnd::starting_at(-1.1), Prnd::Reverse);
}
