//! The PRND selector against the old one.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox::{self as old, LeverStart};
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::control::DrivetrainConfig;
use dryverpunk_input::gearbox::input::Controls;
use dryverpunk_input::gearbox::pedals::GamePedals;
use dryverpunk_input::gearbox::prnd::{Prnd, PrndConfig, PrndSelector};
use dryverpunk_input::gearbox::shifter::{Shifter, ShifterInput};

const TICK: Duration = Duration::from_millis(16);
const CREEP_THROTTLE: f32 = 0.25;
const TOO_FAST_M_S: f32 = 10.0;

/// xorshift64
struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }

    /// Released, pressed all the way, or in between.
    fn pedal(&mut self) -> f32 {
        match self.below(4) {
            0 | 1 => 0.0,
            2 => 1.0,
            _ => self.below(101) as f32 / 100.0,
        }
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

fn car_at(speed_m_s: f32) -> Car {
    let mut car = Car::default();
    car.motion.speed_m_s = speed_m_s;
    car
}

#[test]
fn positions_and_pedals_are_the_same() {
    let config = DrivetrainConfig::default();
    let mut selector = PrndSelector::new(PrndConfig::default());
    let mut old_selector = old::PrndSelector::default();
    let mut old_lever = old::Lever::default();
    let mut old_lever_start = LeverStart::default();
    let mut car = Car::default();
    let mut controls = Controls::default();
    let mut raw_position = Gear::Neutral;
    let mut ticks_in_position = 0;
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let start = Instant::now();
    let mut ticks_in = [0; 4];
    let (mut waiting, mut creeping, mut menu_presses) = (0, 0, 0);

    for tick in 0..500_000 {
        let now = start + TICK * tick;
        ticks_in_position += 1;
        // The lever working in a menu is a new rule: it rests, and the car keeps its speed.
        if !controls.menu_open && random.below(60) == 0 {
            raw_position = match random.below(4) {
                0 => Gear::Neutral,
                1 => Gear::Reverse,
                _ => Gear::Forward(1 + random.below(6) as u8),
            };
            ticks_in_position = 0;
        }
        if !controls.menu_open && random.below(20) == 0 {
            car.motion.speed_m_s = match random.below(3) {
                0 => 0.0,
                1 => random.below(400) as f32 / 100.0 - 2.0,
                _ => random.below(300) as f32 / 10.0 - 10.0,
            };
        }
        if random.below(15) == 0 {
            controls.throttle = random.pedal();
            controls.brake = random.pedal();
        }
        if controls.menu_open {
            controls.menu_open = random.below(20) != 0;
        } else {
            controls.menu_open = ticks_in_position > 5 && random.below(200) == 0;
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

        let position = selector.update(
            &ShifterInput {
                controls: &controls,
                car: &car,
                config: &config,
            },
            now,
        );
        let pedals = selector.game_pedals(&controls, &car);

        let lever = old_lever_start.update(old_lever.update(raw_position, now));
        let old_position = if controls.menu_open {
            old_selector.hold(up, down)
        } else {
            old_selector.update(up, down, lever, speed_m_s)
        };
        let old_pedals = old::prnd_pedals(
            old_position,
            controls.throttle,
            controls.brake,
            speed_m_s,
            CREEP_THROTTLE,
        );

        let at = format!("tick {tick}, {:?}, {controls:?}", car.motion);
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
        menu_presses += u32::from(pressed && controls.menu_open);
        waiting += u32::from(raw_position == Gear::Reverse && position != Prnd::Reverse);
        creeping += u32::from(pedals.accelerate.max(pedals.decelerate) > controls.throttle);
    }
    println!(
        "P, R, N, D {ticks_in:?}, waiting {waiting}, creeping {creeping}, presses in a menu {menu_presses}"
    );
    assert!(ticks_in.iter().all(|ticks| *ticks > 1000));
    assert!([waiting, creeping, menu_presses].iter().all(|n| *n > 50));
}

/// Holds the controls for 100 ms: the position at the end.
fn hold(selector: &mut PrndSelector, controls: &Controls, car: &Car, now: &mut Instant) -> Prnd {
    let config = DrivetrainConfig::default();
    let input = ShifterInput {
        controls,
        car,
        config: &config,
    };
    selector.update(&input, *now);
    *now += Duration::from_millis(100);
    selector.update(&input, *now)
}

fn lever_at(gear: Gear) -> Controls {
    Controls {
        raw_lever_position: Some(gear),
        ..Controls::default()
    }
}

#[test]
fn reverse_waits_for_the_car_to_slow_down() {
    let mut selector = PrndSelector::new(PrndConfig::default());
    let mut now = Instant::now();
    let too_fast = car_at(TOO_FAST_M_S);
    let reverse = lever_at(Gear::Reverse);
    hold(&mut selector, &lever_at(Gear::Neutral), &too_fast, &mut now);
    assert_eq!(
        hold(&mut selector, &reverse, &too_fast, &mut now),
        Prnd::Neutral
    );
    assert_eq!(
        hold(&mut selector, &reverse, &car_at(0.5), &mut now),
        Prnd::Reverse
    );
}

#[test]
fn a_refused_press_cancels_the_waiting_lever_move() {
    let mut selector = PrndSelector::new(PrndConfig::default());
    let mut now = Instant::now();
    let too_fast = car_at(TOO_FAST_M_S);
    let reverse = lever_at(Gear::Reverse);
    hold(&mut selector, &lever_at(Gear::Neutral), &too_fast, &mut now);
    hold(&mut selector, &reverse, &too_fast, &mut now);
    let paddle_down = Controls {
        paddle_down: true,
        ..reverse
    };
    hold(&mut selector, &paddle_down, &too_fast, &mut now);
    assert_eq!(
        hold(&mut selector, &reverse, &car_at(0.0), &mut now),
        Prnd::Neutral
    );
}

#[test]
fn a_reading_that_comes_back_is_not_a_lever_move() {
    let mut selector = PrndSelector::new(PrndConfig::default());
    let mut now = Instant::now();
    let car = car_at(0.0);
    let in_gear = lever_at(Gear::Forward(1));
    hold(&mut selector, &lever_at(Gear::Neutral), &car, &mut now);
    assert_eq!(hold(&mut selector, &in_gear, &car, &mut now), Prnd::Drive);
    let paddle_down = Controls {
        paddle_down: true,
        ..in_gear
    };
    hold(&mut selector, &paddle_down, &car, &mut now);
    hold(&mut selector, &Controls::default(), &car, &mut now);
    assert_eq!(hold(&mut selector, &in_gear, &car, &mut now), Prnd::Neutral);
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
        let handbrake = Controls {
            handbrake: true,
            ..Controls::default()
        };
        assert_eq!(
            selector.game_pedals(&handbrake, &car),
            GamePedals::default(),
            "{position:?}"
        );
    }
    selector.restart(Prnd::Drive);
    let both = Controls {
        handbrake: true,
        throttle: 0.6,
        ..Controls::default()
    };
    assert_eq!(selector.game_pedals(&both, &car).accelerate, 0.6);
}

#[test]
fn it_starts_the_way_the_car_rolls() {
    assert_eq!(Prnd::starting_at(0.0), Prnd::Neutral);
    assert_eq!(Prnd::starting_at(1.0), Prnd::Neutral);
    assert_eq!(Prnd::starting_at(-1.0), Prnd::Neutral);
    assert_eq!(Prnd::starting_at(1.1), Prnd::Drive);
    assert_eq!(Prnd::starting_at(-1.1), Prnd::Reverse);
}
