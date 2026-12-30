//! The H-shifter, alone and with the paddles.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::control::DrivetrainConfig;
use dryverpunk_input::gearbox::input::RawControls;
use dryverpunk_input::gearbox::lever::{HShifter, LeverConfig};
use dryverpunk_input::gearbox::paddles::{Paddles, PaddlesConfig};
use dryverpunk_input::gearbox::shifter::{Selection, Shifter, ShifterInput, Source};
use dryverpunk_logic::car::GearSpec;

mod common;
use common::{Driver, car_with, controls_with_instant_lever, gear_spec, lever_at};

// The Type-66 Avenger, and an 8th gear.
const GEARS: [GearSpec; 8] = [
    gear_spec((0.0, 14.0), (4488.0, 6600.0)),
    gear_spec((12.0, 22.0), (4620.0, 6600.0)),
    gear_spec((21.0, 28.0), (4824.0, 6700.0)),
    gear_spec((27.0, 33.0), (5168.0, 6800.0)),
    gear_spec((32.0, 37.0), (5382.0, 6900.0)),
    gear_spec((36.0, 40.0), (5600.0, 7000.0)),
    gear_spec((39.0, 44.5), (5832.0, 7500.0)),
    gear_spec((43.0, 55.0), (5900.0, 8100.0)),
];
const RANGE: (f32, f32) = (800.0, 8100.0);
const LEVER_GEARS: u8 = 6;

fn car() -> Car {
    car_with(&GEARS, RANGE)
}

/// The lever alone, in the 8-speed car. It has settled in 6th.
struct Lever {
    shifter: HShifter,
    driver: Driver,
    car: Car,
}

impl Lever {
    fn from_sixth() -> Self {
        let mut lever = Self {
            shifter: HShifter::new(LeverConfig::default(), LEVER_GEARS),
            driver: Driver::new(),
            car: car(),
        };
        lever.hold(Gear::Neutral, 39.0, 100);
        assert_eq!(lever.hold(Gear::Forward(6), 39.0, 600), Gear::Forward(6));
        lever
    }

    /// The gear after this long.
    fn hold(&mut self, position: Gear, speed_m_s: f32, ms: u32) -> Gear {
        self.car.motion.speed_m_s = speed_m_s;
        let mut gear = Gear::Neutral;
        for _ in 0..ms / 100 {
            let raw = lever_at(position);
            gear = self.driver.hold(&mut self.shifter, &raw, &self.car).gear;
            if let Some(gear) = gear.forward() {
                self.car.drivetrain.gearbox.last_forward_gear = Some(gear);
            }
        }
        gear
    }
}

#[test]
fn after_6th_the_lever_goes_on_from_1st() {
    let mut lever = Lever::from_sixth();
    assert_eq!(lever.hold(Gear::Neutral, 40.0, 100), Gear::Neutral);
    assert_eq!(lever.hold(Gear::Forward(1), 40.0, 600), Gear::Forward(7));
    // As long as it stays there, however slow.
    assert_eq!(lever.hold(Gear::Forward(1), 10.0, 600), Gear::Forward(7));
    assert_eq!(lever.hold(Gear::Forward(2), 44.0, 600), Gear::Forward(8));
    assert_eq!(lever.hold(Gear::Forward(1), 44.0, 600), Gear::Forward(7));
    assert_eq!(lever.hold(Gear::Forward(6), 39.0, 600), Gear::Forward(6));
}

#[test]
fn a_high_gear_only_follows_the_one_next_to_it() {
    let mut lever = Lever::from_sixth();
    assert_eq!(lever.hold(Gear::Forward(2), 40.0, 100), Gear::Forward(2));

    let mut lever = Lever::from_sixth();
    lever.hold(Gear::Forward(5), 36.0, 600);
    assert_eq!(lever.hold(Gear::Forward(1), 40.0, 100), Gear::Forward(1));
}

#[test]
fn a_gear_only_brushed_past_is_not_the_last_one() {
    let mut lever = Lever::from_sixth();
    lever.hold(Gear::Forward(4), 40.0, 200);
    assert_eq!(lever.hold(Gear::Forward(1), 40.0, 100), Gear::Forward(7));
}

#[test]
fn a_gear_counts_as_the_last_one_after_400_ms() {
    for (ms, gear) in [(390, 1), (410, 7)] {
        let mut shifter = HShifter::new(LeverConfig::default(), LEVER_GEARS);
        let mut car = car();
        car.motion.speed_m_s = 40.0;
        let config = DrivetrainConfig::default();
        let mut controls = controls_with_instant_lever();
        let start = Instant::now();
        let mut shift = |position, car: &Car, ms| {
            let now = start + Duration::from_millis(ms);
            controls.update(&lever_at(position), now);
            let input = ShifterInput {
                controls: &controls,
                car,
                config: &config,
                menu_open: false,
            };
            shifter.update(&input, now).gear
        };
        shift(Gear::Forward(6), &car, 0);
        car.drivetrain.gearbox.last_forward_gear = Some(6);
        shift(Gear::Forward(6), &car, 1000);
        let after = shift(Gear::Forward(1), &car, 1000 + ms);
        assert_eq!(after, Gear::Forward(gear), "{ms} ms");
    }
}

#[test]
fn the_gear_on_the_lever_comes_first_if_it_fits_the_speed() {
    let mut lever = Lever::from_sixth();
    assert_eq!(lever.hold(Gear::Forward(1), 13.9, 100), Gear::Forward(1));

    // Neither fits: 7th stalls here.
    let mut lever = Lever::from_sixth();
    assert_eq!(lever.hold(Gear::Forward(1), 15.0, 100), Gear::Forward(1));
}

#[test]
fn a_car_without_the_high_gear_gets_the_levers() {
    let mut lever = Lever::from_sixth();
    lever.car.drivetrain.gearbox.gears.truncate(6);
    assert_eq!(lever.hold(Gear::Forward(1), 40.0, 100), Gear::Forward(1));
}

#[test]
fn the_lever_is_ignored_until_it_moves() {
    let mut shifter = HShifter::new(LeverConfig::default(), LEVER_GEARS);
    let mut driver = Driver::new();
    let car = car();
    let mut gear = |position| driver.hold(&mut shifter, &lever_at(position), &car).gear;
    assert_eq!(gear(Gear::Forward(1)), Gear::Neutral);
    assert_eq!(gear(Gear::Forward(1)), Gear::Neutral);
    assert_eq!(gear(Gear::Reverse), Gear::Reverse);
    assert_eq!(gear(Gear::Forward(1)), Gear::Forward(1));
}

#[test]
fn a_paddle_goes_on_from_the_levers_gear() {
    let mut paddles = both();
    let mut car = car();
    car.motion.speed_m_s = 25.0;
    let mut driver = Driver::new();
    driver.hold(&mut paddles, &lever_at(Gear::Neutral), &car);
    let mut raw = lever_at(Gear::Forward(3));
    let mut hold = |raw: &RawControls| driver.hold(&mut paddles, raw, &car);
    assert_eq!(hold(&raw), selection(3, Source::Lever));
    raw.paddle_up = 1;
    assert_eq!(hold(&raw), selection(4, Source::Paddles));
    // The lever at rest changes nothing.
    raw.paddle_up = 0;
    assert_eq!(hold(&raw), selection(4, Source::Paddles));
    assert_eq!(
        hold(&lever_at(Gear::Forward(2))),
        selection(2, Source::Lever)
    );
}

#[test]
fn only_a_paddle_gear_steps_down_when_too_slow() {
    for (source, gear) in [(Source::Lever, 3), (Source::Paddles, 2)] {
        let mut paddles = both();
        let mut car = car();
        car.motion.speed_m_s = 5.0;
        paddles.restart(selection(3, source));
        let raw = lever_at(Gear::Neutral);
        assert_eq!(
            Driver::new().hold(&mut paddles, &raw, &car),
            selection(gear, source)
        );
    }
}

/// The paddles with an H-shifter.
fn both() -> Paddles {
    let h_shifter = HShifter::new(LeverConfig::default(), LEVER_GEARS);
    Paddles::new(PaddlesConfig::default(), Some(h_shifter))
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
    let mut driver = Driver::new();
    driver.hold(&mut paddles, &lever_at(Gear::Neutral), &car);
    let mut raw = lever_at(Gear::Forward(4));
    let fourth_from_the_lever = selection(4, Source::Lever);
    assert_eq!(driver.hold(&mut paddles, &raw, &car), fourth_from_the_lever);

    raw.paddle_down = 1;
    assert_eq!(driver.hold(&mut paddles, &raw, &car), fourth_from_the_lever);
}

#[test]
fn a_lever_move_into_the_paddles_gear_makes_it_the_levers() {
    let mut paddles = both();
    let mut car = car();
    car.motion.speed_m_s = 25.0;
    let mut driver = Driver::new();
    driver.hold(&mut paddles, &lever_at(Gear::Forward(4)), &car);
    paddles.restart(selection(3, Source::Paddles));

    // Resting where it was left: ignored.
    let resting = driver.hold(&mut paddles, &lever_at(Gear::Forward(4)), &car);
    assert_eq!(resting, selection(3, Source::Paddles));
    let moved = driver.hold(&mut paddles, &lever_at(Gear::Forward(3)), &car);
    assert_eq!(moved, selection(3, Source::Lever));
}

#[test]
fn a_seven_gear_shifter_has_its_own_7th() {
    let mut h_shifter = HShifter::new(LeverConfig::default(), 7);
    let mut car = car();
    car.motion.speed_m_s = 44.0;
    car.drivetrain.gearbox.last_forward_gear = Some(7);
    let mut driver = Driver::new();
    for _ in 0..5 {
        driver.hold(&mut h_shifter, &lever_at(Gear::Neutral), &car);
    }
    let seventh = driver.hold(&mut h_shifter, &lever_at(Gear::Forward(7)), &car);
    assert_eq!(seventh, selection(7, Source::Lever));
    let eighth = driver.hold(&mut h_shifter, &lever_at(Gear::Forward(1)), &car);
    assert_eq!(eighth, selection(8, Source::Lever));
}
