//! Taking over from the game's autodrive.

use std::time::{Duration, Instant};

use dryverpunk_input::autodrive::{Autodrive, AutodriveAction};
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};

const TICK: Duration = Duration::from_millis(16);

struct Drive {
    autodrive: Autodrive,
    controls: Controls,
    raw: RawControls,
    speed_m_s: f32,
    paused: bool,
    now: Instant,
}

impl Drive {
    fn with_pedals(raw: RawControls) -> Self {
        let mut drive = Self {
            autodrive: Autodrive::default(),
            controls: Controls::default(),
            raw,
            speed_m_s: 15.0,
            paused: false,
            now: Instant::now(),
        };
        assert_eq!(drive.tick(false, false), None);
        drive
    }

    /// On, with nothing pressed.
    fn on() -> Self {
        let mut drive = Self::with_pedals(RawControls::default());
        assert_eq!(drive.tick(true, false), None);
        drive
    }

    /// Off, while the game brakes the car.
    fn stopping() -> Self {
        let mut drive = Self::on();
        assert_eq!(drive.tick(false, true), None);
        assert!(drive.autodrive.drives());
        drive
    }

    fn tick(&mut self, on: bool, starts_stopping: bool) -> Option<AutodriveAction> {
        self.now += TICK;
        self.controls.update(&self.raw, self.now);
        self.autodrive.observe(on, starts_stopping);
        self.autodrive
            .update(&self.controls, self.speed_m_s, self.paused)
    }
}

fn pedal(position: f32) -> i32 {
    AxisRange::PEDAL.value_at(position)
}

fn throttle(position: f32) -> RawControls {
    RawControls {
        throttle: pedal(position),
        ..RawControls::default()
    }
}

#[test]
fn the_pedals_and_the_handbrake_take_over() {
    let brake = RawControls {
        brake: pedal(0.12),
        ..RawControls::default()
    };
    let handbrake = RawControls {
        handbrake: 1,
        ..RawControls::default()
    };
    let clutch = RawControls {
        clutch: pedal(1.0),
        ..RawControls::default()
    };
    for (raw, action) in [
        (throttle(0.12), Some(AutodriveAction::TakeOver)),
        (brake, Some(AutodriveAction::TakeOver)),
        (handbrake, Some(AutodriveAction::TakeOver)),
        (throttle(0.08), None),
        (clutch, None),
    ] {
        let mut drive = Drive::on();
        drive.raw = raw;
        assert_eq!(drive.tick(true, false), action, "{raw:?}");
        assert_eq!(drive.tick(true, false), None, "once per press");
    }
}

#[test]
fn a_pedal_held_since_before_must_be_let_go_first() {
    let mut drive = Drive::with_pedals(throttle(0.5));
    for _ in 0..100 {
        assert_eq!(drive.tick(true, false), None);
    }
    drive.raw = RawControls::default();
    assert_eq!(drive.tick(true, false), None);
    drive.raw = throttle(0.5);
    assert_eq!(drive.tick(true, false), Some(AutodriveAction::TakeOver));
}

#[test]
fn nothing_takes_over_in_a_menu() {
    let mut drive = Drive::on();
    drive.paused = true;
    drive.raw = throttle(1.0);
    assert_eq!(drive.tick(true, false), None);
}

#[test]
fn it_parks_once_the_car_has_stopped() {
    let mut drive = Drive::stopping();
    drive.speed_m_s = 0.6;
    assert_eq!(drive.tick(false, false), None);
    drive.speed_m_s = 0.4;
    assert_eq!(drive.tick(false, false), Some(AutodriveAction::Park));
    assert!(!drive.autodrive.drives());
    assert_eq!(drive.tick(false, false), None);
}

#[test]
fn it_only_parks_where_the_game_stops_the_car() {
    let mut drive = Drive::on();
    drive.speed_m_s = 0.0; // at a red light
    assert_eq!(drive.tick(true, false), None);
    assert_eq!(drive.tick(false, false), None);
    assert!(!drive.autodrive.drives());
}

#[test]
fn the_driver_can_go_on_while_the_game_brakes() {
    let mut drive = Drive::stopping();
    drive.raw = throttle(0.5);
    assert_eq!(
        drive.tick(false, false),
        Some(AutodriveAction::CancelBraking)
    );
    assert!(!drive.autodrive.drives());
    drive.speed_m_s = 0.0;
    assert_eq!(drive.tick(false, false), None, "and then it doesn't park");
}

#[test]
fn switched_on_again_it_drives_on() {
    let mut drive = Drive::stopping();
    assert_eq!(drive.tick(true, false), None);
    drive.speed_m_s = 0.0;
    assert_eq!(drive.tick(true, false), None);
}
