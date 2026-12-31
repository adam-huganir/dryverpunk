//! The paddles' gears.

use std::time::Instant;

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::control::DrivetrainConfig;
use dryverpunk_input::gearbox::input::RawControls;
use dryverpunk_input::gearbox::paddles::{Paddles, PaddlesConfig};
use dryverpunk_input::gearbox::shifter::{Selection, Shifter, ShifterInput, Source, Step};

mod common;
use common::avenger::car;
use common::{Driver, controls_with, pedal};

const NEUTRAL: Gear = Gear::Neutral;
const REVERSE: Gear = Gear::Reverse;
const FIRST: Gear = Gear::Forward(1);
const SECOND: Gear = Gear::Forward(2);
const THIRD: Gear = Gear::Forward(3);

/// One tick from `gear`.
#[derive(Clone, Copy)]
struct Tick {
    gear: Gear,
    speed_m_s: f32,
    press: Option<Step>,
    clutch_pressed: bool,
    throttle: f32,
    over_rev_guard: bool,
    strict_clutch: bool,
}

impl Tick {
    fn new(gear: Gear, speed_m_s: f32, press: Option<Step>) -> Self {
        Self {
            gear,
            speed_m_s,
            press,
            clutch_pressed: false,
            throttle: 0.0,
            over_rev_guard: false,
            strict_clutch: false,
        }
    }

    fn gear_after(&self) -> Gear {
        let mut paddles = Paddles::new(PaddlesConfig::default(), None);
        paddles.restart(Selection {
            gear: self.gear,
            source: Source::Paddles,
        });
        let mut car = car();
        car.motion.speed_m_s = self.speed_m_s;
        car.drivetrain.clutch.disengaged_by_pedal = self.clutch_pressed;
        let mut config = DrivetrainConfig::default();
        config.refusal.over_rev_guard = self.over_rev_guard;
        config.strict_clutch = self.strict_clutch;
        let controls = controls_with(&RawControls {
            paddle_up: i32::from(self.press == Some(Step::Up)),
            paddle_down: i32::from(self.press == Some(Step::Down)),
            throttle: pedal(self.throttle),
            ..RawControls::default()
        });
        let input = ShifterInput {
            controls: &controls,
            car: &car,
            config: &config,
            menu_open: false,
        };
        paddles.update(&input, Instant::now()).gear
    }
}

#[test]
fn a_press_moves_one_gear_if_the_speed_allows_it() {
    for (gear, speed_m_s, press, gear_after) in [
        (FIRST, 10.0, Step::Up, SECOND),
        (SECOND, 20.0, Step::Up, THIRD),
        (THIRD, 20.0, Step::Down, SECOND),
        (Gear::Forward(6), 40.0, Step::Up, Gear::Forward(7)),
        (Gear::Forward(7), 40.0, Step::Up, Gear::Forward(7)),
        // Out of 1st only near a stop.
        (FIRST, 3.9, Step::Down, NEUTRAL),
        (FIRST, 4.1, Step::Down, FIRST),
        (FIRST, -4.1, Step::Down, FIRST),
        // Not against the way the car rolls.
        (NEUTRAL, 20.0, Step::Up, FIRST),
        (NEUTRAL, -0.9, Step::Up, FIRST),
        (NEUTRAL, -1.1, Step::Up, NEUTRAL),
        (NEUTRAL, 0.9, Step::Down, REVERSE),
        (NEUTRAL, 1.1, Step::Down, NEUTRAL),
        (NEUTRAL, -8.0, Step::Down, REVERSE),
        (REVERSE, -8.0, Step::Up, NEUTRAL),
        (REVERSE, 0.0, Step::Down, REVERSE),
        // 2nd over-revs from 31 m/s.
        (THIRD, 30.9, Step::Down, SECOND),
        (THIRD, 31.2, Step::Down, THIRD),
    ] {
        assert_eq!(
            Tick::new(gear, speed_m_s, Some(press)).gear_after(),
            gear_after,
            "{press:?} from {gear:?} at {speed_m_s} m/s"
        );
    }
}

#[test]
fn the_clutch_allows_neutral_at_any_speed() {
    let tick = Tick {
        clutch_pressed: true,
        ..Tick::new(FIRST, 18.0, Some(Step::Down))
    };
    assert_eq!(tick.gear_after(), NEUTRAL);
}

#[test]
fn the_guard_refuses_a_downshift_near_the_gears_top_speed() {
    // 2nd ends at 22 m/s.
    for (speed_m_s, gear_after) in [(21.2, SECOND), (21.5, THIRD)] {
        let tick = Tick {
            over_rev_guard: true,
            ..Tick::new(THIRD, speed_m_s, Some(Step::Down))
        };
        assert_eq!(tick.gear_after(), gear_after, "{speed_m_s} m/s");
    }
}

#[test]
fn a_gear_too_high_for_the_speed_steps_down_to_one_that_pulls() {
    for (gear, speed_m_s, throttle, gear_after) in [
        (THIRD, 7.5, 0.0, THIRD),
        (THIRD, 7.2, 0.0, SECOND),
        // The throttle keeps it in longer.
        (THIRD, 7.2, 1.0, THIRD),
        (THIRD, 5.9, 1.0, SECOND),
        (SECOND, 2.6, 0.0, FIRST),
        (Gear::Forward(6), 8.0, 0.0, THIRD),
        (Gear::Forward(6), 0.0, 0.0, FIRST),
        (FIRST, 0.0, 0.0, FIRST),
        (REVERSE, 0.0, 0.0, REVERSE),
    ] {
        let tick = Tick {
            throttle,
            ..Tick::new(gear, speed_m_s, None)
        };
        for strict_clutch in [false, true] {
            let tick = Tick {
                strict_clutch,
                ..tick
            };
            assert_eq!(
                tick.gear_after(),
                gear_after,
                "{gear:?} at {speed_m_s} m/s, throttle {throttle}, strict clutch {strict_clutch}"
            );
        }
    }
    let upshift = Tick::new(SECOND, 5.0, Some(Step::Up));
    assert_eq!(upshift.gear_after(), SECOND, "3rd stalls there");
}

#[test]
fn a_refused_downshift_needs_another_pull() {
    let mut paddles = Paddles::new(PaddlesConfig::default(), None);
    paddles.restart(Selection {
        gear: THIRD,
        source: Source::Paddles,
    });
    let mut car = car();
    let mut driver = Driver::new();
    let gears = [(44.0, 1), (20.0, 1), (20.0, 0), (20.0, 1)].map(|(speed_m_s, paddle_down)| {
        car.motion.speed_m_s = speed_m_s;
        let raw = RawControls {
            paddle_down,
            ..RawControls::default()
        };
        driver.hold(&mut paddles, &raw, &car).gear
    });
    assert_eq!(gears, [THIRD, THIRD, THIRD, SECOND]);
}
