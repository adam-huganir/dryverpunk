//! Cruise control.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;
use dryverpunk_input::cruise::{Cruise, CruiseBlock, CruiseChange, CruiseConfig};
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::input::{Controls, RawControls};
use dryverpunk_logic::units::SpeedUnit;

mod common;
use common::{TICK, car_with, gear_spec, pedal};

const SPEED_SET: Option<CruiseChange> = Some(CruiseChange::SpeedSet);

fn cancelled(block: CruiseBlock) -> Option<CruiseChange> {
    Some(CruiseChange::Cancelled(block))
}

fn refused(block: CruiseBlock) -> Option<CruiseChange> {
    Some(CruiseChange::Refused(block))
}

struct Drive {
    cruise: Cruise,
    car: Car,
    raw: RawControls,
    in_gear: bool,
    menu_open: bool,
    controls: Controls,
    now: Instant,
}

impl Drive {
    /// In 5th at 2,500 rpm.
    fn at_mph(speed: f32) -> Self {
        let mut car = car_with(&[], (900.0, 7000.0));
        car.motion.speed_m_s = SpeedUnit::Mph.to_m_s(speed);
        car.engine.rpm = Some(2500.0);
        car.drivetrain.gearbox.current_gear = Gear::Forward(5);
        Self {
            cruise: Cruise::new(CruiseConfig {
                unit: SpeedUnit::Mph,
                ..CruiseConfig::default()
            }),
            car,
            raw: RawControls::default(),
            in_gear: true,
            menu_open: false,
            controls: Controls::default(),
            now: Instant::now(),
        }
    }

    /// Holding that speed, with the button let go.
    fn cruising_at_mph(speed: f32) -> Self {
        let mut drive = Self::at_mph(speed);
        assert_eq!(drive.hold(), SPEED_SET);
        drive
    }

    fn tick(&mut self) -> Option<CruiseChange> {
        self.now += TICK;
        self.controls.update(&self.raw, self.now);
        self.cruise.update(
            &self.controls,
            &self.car,
            self.in_gear,
            self.menu_open,
            self.now,
        )
    }

    /// Every change in that time.
    fn run(&mut self, time: Duration) -> Vec<CruiseChange> {
        let end = self.now + time;
        let mut changes = Vec::new();
        while self.now < end {
            changes.extend(self.tick());
        }
        changes
    }

    fn tap(&mut self) -> Option<CruiseChange> {
        self.raw.cruise = 1;
        assert_eq!(self.tick(), None, "not before it is let go");
        self.raw.cruise = 0;
        self.tick()
    }

    /// For 600 ms.
    fn hold(&mut self) -> Option<CruiseChange> {
        self.raw.cruise = 1;
        let changes = self.run(Duration::from_millis(600));
        self.raw.cruise = 0;
        assert_eq!(self.tick(), None, "letting go isn't a tap");
        assert!(changes.len() <= 1, "{changes:?}");
        changes.first().copied()
    }

    fn set_mph(&self) -> Option<f32> {
        self.cruise
            .set_speed_m_s()
            .map(|speed_m_s| (SpeedUnit::Mph.from_m_s(speed_m_s) * 10.0).round() / 10.0)
    }
}

#[test]
fn holding_the_button_sets_the_speed_to_the_nearest_whole_one() {
    let mut drive = Drive::at_mph(50.3);
    assert_eq!(drive.set_mph(), None);
    assert_eq!(drive.cruise.throttle(), None);
    assert_eq!(drive.hold(), SPEED_SET);
    assert_eq!(drive.set_mph(), Some(50.0));
    // Again at another speed.
    drive.car.motion.speed_m_s = SpeedUnit::Mph.to_m_s(60.0);
    assert_eq!(drive.hold(), SPEED_SET);
    assert_eq!(drive.set_mph(), Some(60.0));
}

#[test]
fn it_is_set_in_km_h_unless_told_otherwise() {
    let mut drive = Drive::at_mph(0.0);
    drive.cruise = Cruise::new(CruiseConfig::default());
    drive.car.motion.speed_m_s = SpeedUnit::KmH.to_m_s(80.4);
    drive.hold();
    drive.raw.cruise_faster = 1;
    drive.tick();
    let set_km_h = SpeedUnit::KmH.from_m_s(drive.cruise.set_speed_m_s().unwrap());
    assert!((set_km_h - 81.0).abs() < 0.01, "{set_km_h}");
}

#[test]
fn a_tap_switches_it_off_and_resumes_the_set_speed() {
    let mut drive = Drive::at_mph(50.0);
    assert_eq!(drive.tap(), Some(CruiseChange::NothingToResume));
    drive.hold();
    assert_eq!(drive.tap(), Some(CruiseChange::SwitchedOff));
    assert_eq!(drive.set_mph(), None);
    assert_eq!(drive.cruise.throttle(), None);
    drive.car.motion.speed_m_s = SpeedUnit::Mph.to_m_s(40.0);
    assert_eq!(drive.tap(), SPEED_SET);
    assert_eq!(drive.set_mph(), Some(50.0));
}

#[test]
fn faster_and_slower_step_by_1_a_press_and_by_5_while_held() {
    let mut drive = Drive::cruising_at_mph(50.0);
    drive.raw.cruise_faster = 1;
    assert_eq!(drive.tick(), SPEED_SET);
    assert_eq!(drive.set_mph(), Some(51.0));
    drive.run(Duration::from_millis(1100));
    assert_eq!(drive.set_mph(), Some(61.0));

    drive.raw.cruise_slower = 1;
    assert_eq!(drive.run(Duration::from_secs(1)), [], "both do nothing");
    drive.raw.cruise_faster = 0;
    drive.raw.cruise_slower = 0;
    drive.tick();
    drive.raw.cruise_slower = 1;
    drive.tick();
    assert_eq!(drive.set_mph(), Some(60.0));
}

#[test]
fn steps_stop_at_the_slowest_speed_and_do_nothing_while_off() {
    let mut drive = Drive::cruising_at_mph(20.0);
    drive.raw.cruise_slower = 1;
    drive.run(Duration::from_secs(3));
    assert_eq!(drive.set_mph(), Some(18.6)); // 30 km/h

    let mut drive = Drive::at_mph(50.0);
    drive.raw.cruise_faster = 1;
    assert_eq!(drive.run(Duration::from_secs(1)), []);
}

#[test]
fn what_blocks_it_cancels_it_and_refuses_it() {
    type MakeIt = fn(&mut Drive);
    let blocks: [(CruiseBlock, MakeIt); 7] = [
        (CruiseBlock::Brake, |d| d.raw.brake = pedal(0.06)),
        (CruiseBlock::Clutch, |d| d.raw.clutch = pedal(1.0)),
        (CruiseBlock::Handbrake, |d| d.raw.handbrake = 1),
        (CruiseBlock::NotInGear, |d| d.in_gear = false),
        (CruiseBlock::EngineOff, |d| {
            d.car.engine.simulated.switch_off(d.now)
        }),
        (CruiseBlock::Lugging, |d| d.car.engine.rpm = Some(1050.0)),
        (CruiseBlock::TooSlow, |d| {
            d.car.motion.speed_m_s = SpeedUnit::Mph.to_m_s(15.0)
        }),
    ];
    for (block, make_it) in blocks {
        let mut drive = Drive::cruising_at_mph(18.0 + 1.0);
        // Slowly, so it isn't an impact.
        drive.now += Duration::from_millis(500);
        make_it(&mut drive);
        assert_eq!(drive.tick(), cancelled(block));
        assert_eq!(drive.cruise.throttle(), None);
        assert_eq!(drive.tap(), refused(block));
        assert_eq!(drive.hold(), refused(block));
        assert_eq!(drive.set_mph(), None);
    }
}

#[test]
fn an_impact_cancels_it_and_braking_hard_is_no_impact() {
    for (lost_m_s2, change) in [(25.0, cancelled(CruiseBlock::Impact)), (15.0, None)] {
        let mut drive = Drive::cruising_at_mph(60.0);
        drive.car.motion.speed_m_s -= lost_m_s2 * TICK.as_secs_f32();
        assert_eq!(drive.tick(), change, "{lost_m_s2} m/s²");
    }
}

#[test]
fn it_can_stay_on_a_bit_under_the_speed_it_can_start_at() {
    let mut drive = Drive::cruising_at_mph(19.0);
    drive.car.motion.speed_m_s = SpeedUnit::Mph.to_m_s(17.0);
    drive.now += Duration::from_millis(500);
    assert_eq!(drive.tick(), None);
    drive.tap();
    assert_eq!(drive.tap(), refused(CruiseBlock::TooSlow));
}

#[test]
fn the_games_automatic_does_not_lug() {
    let mut drive = Drive::cruising_at_mph(50.0);
    drive.car.drivetrain.gearbox.current_gear = Gear::Neutral;
    drive.car.engine.rpm = Some(1000.0);
    assert_eq!(drive.tick(), None);
}

#[test]
fn it_takes_over_the_throttle_without_a_jolt() {
    let mut drive = Drive::at_mph(50.0);
    drive.raw.throttle = pedal(0.25);
    drive.hold();
    drive.raw.throttle = 0;
    drive.tick();
    let throttle = drive.cruise.throttle().unwrap();
    assert!((throttle - 0.25).abs() < 0.01, "{throttle}");
}

#[test]
fn set_while_speeding_up_it_does_not_run_far_past_the_speed() {
    let mut drive = Drive::at_mph(33.0);
    drive.raw.throttle = pedal(0.93);
    drive.hold();
    drive.raw.throttle = 0;
    let (_, fastest) = simulate(&mut drive, 0.0, Duration::from_secs(30));
    assert!(fastest < 35.5, "{fastest}");

    // Again while it is on.
    drive.car.motion.speed_m_s = SpeedUnit::Mph.to_m_s(38.0);
    drive.now += Duration::from_secs(1);
    drive.raw.throttle = pedal(1.0);
    drive.hold();
    drive.raw.throttle = 0;
    let (_, fastest) = simulate(&mut drive, 0.0, Duration::from_secs(30));
    assert_eq!(drive.set_mph(), Some(38.0));
    assert!(fastest < 38.5, "{fastest}");
}

#[test]
fn faster_stops_at_the_cars_top_speed() {
    let mut drive = Drive::cruising_at_mph(50.0);
    // Listed to 65 mph at 6,500 rpm, so 70 at the engine's 7,000.
    let top_gear = gear_spec((0.0, SpeedUnit::Mph.to_m_s(65.0)), (0.0, 6500.0));
    drive.car.drivetrain.gearbox.gears = vec![top_gear; 5];
    drive.raw.cruise_faster = 1;
    drive.run(Duration::from_secs(20));
    assert_eq!(drive.set_mph(), Some(70.0));

    drive.raw.cruise_faster = 0;
    drive.raw.cruise_slower = 1;
    drive.tick();
    assert_eq!(drive.set_mph(), Some(69.0));
}

#[test]
fn faster_never_lowers_a_speed_set_above_the_top_speed() {
    let mut drive = Drive::cruising_at_mph(80.0);
    let top_gear = gear_spec((0.0, SpeedUnit::Mph.to_m_s(70.0)), (0.0, 7000.0));
    drive.car.drivetrain.gearbox.gears = vec![top_gear; 5];
    drive.raw.cruise_faster = 1;
    drive.run(Duration::from_secs(2));
    assert_eq!(drive.set_mph(), Some(80.0));
}

#[test]
fn the_driver_can_go_faster_while_pressing_the_throttle() {
    let mut drive = Drive::cruising_at_mph(50.0);
    drive.raw.throttle = pedal(0.8);
    drive.tick();
    assert!((drive.cruise.throttle().unwrap() - 0.8).abs() < 0.01);
    drive.car.motion.speed_m_s = SpeedUnit::Mph.to_m_s(55.0);
    drive.now += Duration::from_secs(5);
    drive.run(Duration::from_secs(5));
    drive.raw.throttle = 0;
    drive.tick();
    assert_eq!(drive.cruise.throttle(), Some(0.0), "rolls back down");
    assert_eq!(drive.set_mph(), Some(50.0));
}

#[test]
fn a_menu_pauses_it() {
    let mut drive = Drive::cruising_at_mph(50.0);
    drive.menu_open = true;
    drive.raw.brake = pedal(1.0);
    drive.raw.cruise = 1;
    assert_eq!(drive.run(Duration::from_secs(1)), []);
    assert_eq!(drive.cruise.throttle(), None, "the driver's own");
    drive.menu_open = false;
    drive.raw.brake = 0;
    drive.raw.cruise = 0;
    assert_eq!(drive.tick(), None);
    assert_eq!(drive.set_mph(), Some(50.0));
}

/// Drives a simple car: full throttle gives 5 m/s², less drag and the hill.
fn simulate(drive: &mut Drive, hill_m_s2: f32, time: Duration) -> (f32, f32) {
    let end = drive.now + time;
    let (mut slowest, mut fastest) = (f32::MAX, f32::MIN);
    while drive.now < end {
        assert_eq!(drive.tick(), None);
        let speed_m_s = &mut drive.car.motion.speed_m_s;
        let drag_m_s2 = 0.2 + 0.0005 * *speed_m_s * *speed_m_s;
        let throttle = drive.cruise.throttle().unwrap();
        *speed_m_s += (5.0 * throttle - drag_m_s2 - hill_m_s2) * TICK.as_secs_f32();
        let mph = SpeedUnit::Mph.from_m_s(*speed_m_s);
        (slowest, fastest) = (slowest.min(mph), fastest.max(mph));
    }
    (slowest, fastest)
}

#[test]
fn it_holds_the_speed_on_the_flat_and_up_and_down_hills() {
    let mut drive = Drive::cruising_at_mph(50.0);
    // Flat, a 10% climb, then flat again.
    for hill_m_s2 in [0.0, 1.0, 0.0] {
        let (slowest, fastest) = simulate(&mut drive, hill_m_s2, Duration::from_secs(60));
        assert!(slowest > 48.0 && fastest < 52.0, "{slowest} to {fastest}");
        let settled = SpeedUnit::Mph.from_m_s(drive.car.motion.speed_m_s);
        assert!((settled - 50.0).abs() < 0.2, "{settled}");
    }
}

#[test]
fn a_hill_too_steep_for_the_car_does_not_make_it_overshoot_after() {
    let mut drive = Drive::cruising_at_mph(60.0);
    simulate(&mut drive, 5.2, Duration::from_secs(15));
    assert_eq!(drive.cruise.throttle(), Some(1.0));
    let (_, fastest) = simulate(&mut drive, 0.0, Duration::from_secs(60));
    assert!(fastest < 65.0, "{fastest}");
}
