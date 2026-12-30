//! Holding a stopped car.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::control::{DrivetrainConfig, DrivetrainControl};
use dryverpunk_input::gearbox::hold::{HillStartConfig, StandstillHold};
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::paddles::{Paddles, PaddlesConfig};

mod common;
use common::{controls_with, pedal};

/// A stopped car with its driver.
struct Stop {
    hold: StandstillHold,
    car: Car,
    raw: RawControls,
    config: HillStartConfig,
    start: Instant,
}

impl Stop {
    /// Braked in 1st with the clutch pedal down, uphill.
    fn on_a_hill(hill_start: bool) -> Self {
        let mut car = Car::default();
        car.motion.pitch_rad = Some(0.08);
        car.drivetrain.gearbox.current_gear = Gear::Forward(1);
        car.drivetrain.clutch.disengaged_by_pedal = true;
        Self {
            hold: StandstillHold::default(),
            car,
            raw: RawControls {
                brake: pedal(0.5),
                ..RawControls::default()
            },
            config: HillStartConfig {
                enabled: hill_start,
                ..HillStartConfig::default()
            },
            start: Instant::now(),
        }
    }

    fn held_at(&mut self, ms: u64) -> bool {
        self.held_with(None, ms)
    }

    fn held_with(&mut self, game_gear: Option<Gear>, ms: u64) -> bool {
        let controls = controls_with(&self.raw);
        let now = self.start + Duration::from_millis(ms);
        self.hold
            .update(game_gear, &controls, &self.car, &self.config, now)
    }

    /// Hill start needs the car held already.
    fn stopped_on_the_brake(hill_start: bool, change: impl Fn(&mut Self)) -> Self {
        let mut stop = Self::on_a_hill(hill_start);
        change(&mut stop);
        assert!(stop.held_at(0) && stop.held_at(0));
        stop
    }

    fn release_brake(&mut self) {
        self.raw.brake = 0;
    }
}

#[test]
fn a_brake_holds_from_a_standstill_until_the_car_moves() {
    let mut stop = Stop::on_a_hill(false);
    // Only under 0.3 m/s it starts, and under 1 m/s it goes on.
    for (speed_m_s, held) in [
        (0.32, false),
        (0.28, true),
        (-0.95, true),
        (1.05, false),
        (0.95, false),
    ] {
        stop.car.motion.speed_m_s = speed_m_s;
        assert_eq!(stop.held_at(0), held, "{speed_m_s} m/s");
    }
}

#[test]
fn it_ends_with_the_brakes_released_or_the_gear_driving() {
    let mut stop = Stop::on_a_hill(false);
    assert!(stop.held_at(0));
    assert!(!stop.held_with(Some(Gear::Forward(1)), 10));
    assert!(stop.held_at(20));
    stop.release_brake();
    assert!(!stop.held_at(30));
    stop.raw.handbrake = 1;
    assert!(stop.held_at(40));
}

#[test]
fn a_dead_engine_holds_the_car_in_gear() {
    let mut stop = Stop::on_a_hill(false);
    stop.release_brake();
    stop.car.drivetrain.clutch.disengaged_by_pedal = false;
    assert!(!stop.held_at(0), "a running one doesn't");
    stop.car.engine.simulated.switch_off(stop.start);
    assert!(stop.held_at(10));

    stop.car.drivetrain.clutch.disengaged_by_pedal = true;
    assert!(!stop.held_at(20), "with the clutch pressed");
    stop.car.drivetrain.clutch.disengaged_by_pedal = false;
    assert!(stop.held_at(30));
    stop.car.drivetrain.gearbox.current_gear = Gear::Neutral;
    assert!(!stop.held_at(40), "in neutral");
}

#[test]
fn hill_start_holds_for_two_seconds_after_the_brake() {
    let mut stop = Stop::stopped_on_the_brake(true, |_| {});
    assert!(stop.held_at(1000));
    stop.release_brake();
    assert!(stop.held_at(2990));
    assert!(!stop.held_at(3000));

    let mut stop = Stop::stopped_on_the_brake(false, |_| {});
    stop.release_brake();
    assert!(!stop.held_at(10), "switched off");
}

#[test]
fn hill_start_lets_go_when_the_clutch_bites() {
    let mut stop = Stop::stopped_on_the_brake(true, |_| {});
    stop.release_brake();
    for (engagement, held) in [(0.0, true), (0.095, true), (0.105, false), (0.0, false)] {
        stop.car.drivetrain.clutch.engagement = Some(engagement);
        assert_eq!(stop.held_at(10), held, "engagement {engagement}");
    }
}

#[test]
fn hill_start_only_uphill_in_gear_with_the_clutch_pressed() {
    let held = |change: fn(&mut Stop)| {
        let mut stop = Stop::stopped_on_the_brake(true, change);
        stop.release_brake();
        stop.held_at(10)
    };
    assert!(held(|_| {}));
    assert!(!held(|stop| stop.car.motion.pitch_rad = Some(0.029)));
    assert!(held(|stop| stop.car.motion.pitch_rad = Some(0.031)));
    assert!(!held(|stop| stop.car.motion.pitch_rad = Some(-0.08)));
    assert!(!held(|stop| stop.car.motion.pitch_rad = None));
    assert!(!held(|stop| {
        stop.car.drivetrain.gearbox.current_gear = Gear::Neutral;
    }));
    assert!(!held(|stop| {
        stop.car.drivetrain.gearbox.current_gear = Gear::Reverse;
    }));
    assert!(held(|stop| {
        stop.car.drivetrain.gearbox.current_gear = Gear::Reverse;
        stop.car.motion.pitch_rad = Some(-0.08);
    }));
    assert!(!held(|stop| {
        stop.car.drivetrain.clutch.disengaged_by_pedal = false;
    }));
}

#[test]
fn the_handbrake_takes_over_from_hill_start() {
    let mut stop = Stop::stopped_on_the_brake(true, |_| {});
    stop.raw.handbrake = 1;
    assert!(stop.held_at(10));
    stop.release_brake();
    stop.raw.handbrake = 0;
    assert!(!stop.held_at(20));
}

#[test]
fn a_braked_stop_is_held_through_the_control() {
    let mut control = DrivetrainControl::new(
        DrivetrainConfig::default(),
        Box::new(Paddles::new(PaddlesConfig::default(), None)),
    );
    let mut car = Car::default();
    let mut controls = Controls::default();
    let mut raw = RawControls {
        brake: AxisRange::PEDAL.value_at(0.5),
        ..RawControls::default()
    };
    let now = Instant::now();
    controls.update(&raw, now);
    assert!(control.update(&controls, &mut car, false, now).holding);

    raw.brake = AxisRange::PEDAL.value_at(0.0);
    controls.update(&raw, now);
    assert!(!control.update(&controls, &mut car, false, now).holding);
}
