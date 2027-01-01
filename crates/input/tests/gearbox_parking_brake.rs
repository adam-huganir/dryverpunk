//! The parking brake.

use std::time::{Duration, Instant};

use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::input::{Controls, RawControls};
use dryverpunk_input::gearbox::parking_brake::{ParkingBrake, ParkingBrakeChange};

mod common;
use common::{car_at, pedal};

const LATCHED: Option<ParkingBrakeChange> = Some(ParkingBrakeChange::Latched);
const LET_GO: Option<ParkingBrakeChange> = Some(ParkingBrakeChange::LetGo);
const PULLED_AWAY: Option<ParkingBrakeChange> = Some(ParkingBrakeChange::PulledAway);

struct Parked {
    brake: ParkingBrake,
    car: Car,
    raw: RawControls,
    other_throttle: f32,
    in_gear: bool,
    controls: Controls,
    start: Instant,
}

impl Parked {
    /// Stopped in gear, with the button pressed at 0 ms.
    fn pressing() -> Self {
        let mut parked = Self {
            brake: ParkingBrake::default(),
            car: car_at(0.0),
            raw: RawControls {
                handbrake_button: 1,
                ..RawControls::default()
            },
            other_throttle: 0.0,
            in_gear: true,
            controls: Controls::default(),
            start: Instant::now(),
        };
        assert_eq!(parked.at(0), None);
        parked
    }

    /// Latched at 1,000 ms and the button let go.
    fn latched() -> Self {
        let mut parked = Self::pressing();
        assert_eq!(parked.at(1000), LATCHED);
        parked.raw.handbrake_button = 0;
        assert_eq!(parked.at(1100), None);
        assert!(parked.brake.latched());
        parked
    }

    fn at(&mut self, ms: u64) -> Option<ParkingBrakeChange> {
        let now = self.start + Duration::from_millis(ms);
        self.controls.update(&self.raw, now);
        self.brake.update(
            &self.controls,
            self.other_throttle,
            &self.car,
            self.in_gear,
            now,
        )
    }
}

#[test]
fn holding_the_button_for_a_second_latches_it() {
    let mut parked = Parked::pressing();
    assert_eq!(parked.at(990), None);
    assert_eq!(parked.at(1000), LATCHED);
    assert_eq!(parked.at(5000), None, "the same press doesn't let it go");
    assert!(parked.brake.latched());
}

#[test]
fn a_shorter_press_does_not() {
    let mut parked = Parked::pressing();
    parked.raw.handbrake_button = 0;
    parked.at(900);
    parked.raw.handbrake_button = 1;
    assert_eq!(parked.at(1000), None);
    assert_eq!(parked.at(1900), None);
}

#[test]
fn it_only_latches_a_car_that_stands_still_for_the_whole_press() {
    for (speed_m_s, latches) in [
        (0.48, true),
        (-0.48, true),
        (0.52, false),
        (-0.52, false),
        (f32::NAN, false),
    ] {
        let mut parked = Parked::pressing();
        parked.car.motion.speed_m_s = speed_m_s;
        parked.at(500);
        parked.car.motion.speed_m_s = 0.0;
        assert_eq!(parked.at(1000) == LATCHED, latches, "{speed_m_s} m/s");
        assert_eq!(parked.at(5000), None, "{speed_m_s} m/s");
    }
}

#[test]
fn another_press_lets_it_go_at_once() {
    let mut parked = Parked::latched();
    parked.raw.handbrake_button = 1;
    assert_eq!(parked.at(1200), LET_GO);
    // The same press doesn't latch it again.
    assert_eq!(parked.at(9000), None);
    assert!(!parked.brake.latched());
}

#[test]
fn pulling_away_lets_it_go() {
    let mut parked = Parked::latched();
    parked.raw.throttle = pedal(0.14);
    assert_eq!(parked.at(1200), None);
    parked.raw.throttle = pedal(0.16);
    assert_eq!(parked.at(1300), PULLED_AWAY);
}

#[test]
fn so_does_pulling_away_with_a_pad() {
    let mut parked = Parked::latched();
    parked.other_throttle = 1.0;
    parked.in_gear = false;
    assert_eq!(parked.at(1200), None);
    parked.in_gear = true;
    assert_eq!(parked.at(1300), PULLED_AWAY);
}

#[test]
fn latched_without_the_button_it_is_let_go_the_same_way() {
    let mut parked = Parked::pressing();
    parked.raw.handbrake_button = 0;
    parked.at(100);
    parked.brake.latch();
    assert_eq!(parked.at(5000), None);
    parked.raw.handbrake_button = 1;
    assert_eq!(parked.at(5100), LET_GO);
}

#[test]
fn the_throttle_alone_does_not_pull_away() {
    for change in [
        |parked: &mut Parked| parked.in_gear = false,
        |parked: &mut Parked| parked.raw.clutch = pedal(1.0),
        |parked: &mut Parked| parked.car.engine.simulated.switch_off(parked.start),
    ] {
        let mut parked = Parked::latched();
        parked.raw.throttle = pedal(1.0);
        change(&mut parked);
        assert_eq!(parked.at(1200), None);
        assert!(parked.brake.latched());
    }
}

#[test]
fn a_press_that_ends_while_pulling_away_is_used_up() {
    let mut parked = Parked::pressing();
    parked.raw.throttle = pedal(1.0);
    assert_eq!(parked.at(1000), None);
    parked.raw.throttle = 0;
    assert_eq!(parked.at(3000), None);
}
