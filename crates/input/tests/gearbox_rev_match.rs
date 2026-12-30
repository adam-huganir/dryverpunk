//! Rev matching as a whole.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::car::Car;
use dryverpunk_input::gearbox::clutch::{ClutchMode, SlipState};
use dryverpunk_input::gearbox::control::{DrivetrainConfig, DrivetrainControl};
use dryverpunk_input::gearbox::input::{AxisRange, Controls, RawControls};
use dryverpunk_input::gearbox::rev_match::{RevMatch, RevMatchConfig, RevMatchInput, RevMatched};
use dryverpunk_input::gearbox::shifter::{Selection, Source};
use dryverpunk_input::gearbox::stall::StallCause;

mod common;
use common::avenger::{RANGE, car};
use common::{LeverOrPaddle, TICK, controls_with_instant_lever, lever_at, pedal};

const THIRD: Gear = Gear::Forward(3);
const FOURTH: Gear = Gear::Forward(4);
/// What 3rd needs at 24 m/s.
const THIRD_RPM: f32 = 5628.0;

/// At 24 m/s with everything released.
struct Shift {
    rev_match: RevMatch,
    config: RevMatchConfig,
    clutch_mode: ClutchMode,
    car: Car,
    raw: RawControls,
    controls: Controls,
    now: Instant,
}

impl Shift {
    fn in_gear(clutch_mode: ClutchMode, gear: Gear, rpm: f32) -> Self {
        let mut car = car();
        car.motion.speed_m_s = 24.0;
        car.engine.rpm = Some(rpm);
        car.drivetrain.gearbox.current_gear = gear;
        let mut shift = Self {
            rev_match: RevMatch::default(),
            config: RevMatchConfig::default(),
            clutch_mode,
            car,
            raw: RawControls::default(),
            controls: Controls::default(),
            now: Instant::now(),
        };
        shift.hold(2000);
        shift
    }

    fn from_neutral(rpm: f32) -> Self {
        Self::in_gear(ClutchMode::Assisted, Gear::Neutral, rpm)
    }

    /// In 3rd with the clutch pressed on this tick.
    fn with_the_clutch(clutch_mode: ClutchMode, rpm: f32, throttle: f32) -> Self {
        let mut shift = Self::in_gear(clutch_mode, THIRD, rpm);
        shift.raw.clutch = pedal(1.0);
        shift.raw.throttle = pedal(throttle);
        shift
    }

    fn shift_into(&mut self, gear: Gear) -> RevMatched {
        self.car.drivetrain.gearbox.current_gear = gear;
        self.tick()
    }

    fn tick(&mut self) -> RevMatched {
        self.now += Duration::from_millis(10);
        self.controls.update(&self.raw, self.now);
        self.car.drivetrain.clutch.disengaged_by_pedal = self.controls.clutch.pressed();
        let gear = self.car.drivetrain.gearbox.current_gear;
        let drives = gear != Gear::Neutral
            && self.car.engine.simulated.running()
            && !self.car.clutch().disengaged();
        self.rev_match.update(
            &RevMatchInput {
                selection: Selection {
                    gear,
                    source: Source::Lever,
                },
                game_gear: drives.then_some(gear),
                clutch_mode: self.clutch_mode,
                controls: &self.controls,
                car: &self.car,
            },
            &self.config,
            self.now,
        )
    }

    fn hold(&mut self, ms: u64) -> RevMatched {
        (0..ms / 10)
            .map(|_| self.tick())
            .last()
            .expect("at least a tick")
    }
}

fn is_third_rpm(rpm: Option<f32>) -> bool {
    rpm.is_some_and(|rpm| (rpm - THIRD_RPM).abs() < 1.0)
}

#[test]
fn a_gear_from_neutral_waits_while_the_engine_revs_up() {
    let mut shift = Shift::from_neutral(RANGE.0);
    let matched = shift.shift_into(THIRD);
    assert!(matched.gear_waits);
    assert_eq!(matched.throttle, 1.0);
    assert!(is_third_rpm(matched.shift_rpm));
    assert_eq!(matched.engine_rpm, None);

    assert!(shift.hold(240).gear_waits);
    let matched = shift.tick();
    assert!(!matched.gear_waits, "it waits no longer than 250 ms");
    assert_eq!(matched.throttle, 0.0);
}

#[test]
fn an_engine_near_the_gears_speed_does_not_hold_it_up() {
    let mut shift = Shift::from_neutral(THIRD_RPM - 200.0);
    let matched = shift.shift_into(THIRD);
    assert!(!matched.gear_waits);
    assert_eq!(matched.throttle, 0.0);
}

#[test]
fn an_engine_on_its_way_up_goes_in_sooner() {
    const RPM: f32 = 4300.0;
    let matched = Shift::from_neutral(RPM).shift_into(THIRD);
    assert!(matched.gear_waits && matched.throttle > 0.0);

    // Twice its range a second.
    let mut rising = Shift::from_neutral(RANGE.0);
    for ticks_left in (0..20).rev() {
        rising.car.engine.rpm = Some(RPM - 150.0 * ticks_left as f32);
        if ticks_left > 0 {
            rising.tick();
        }
    }
    let matched = rising.shift_into(THIRD);
    assert!(!matched.gear_waits);
    assert_eq!(matched.throttle, 0.0);
}

#[test]
fn a_downshift_waits_and_an_upshift_does_not() {
    let mut downshift = Shift::in_gear(ClutchMode::DualClutch, FOURTH, 4352.0);
    let matched = downshift.shift_into(THIRD);
    assert!(matched.gear_waits && matched.throttle > 0.0);

    let mut upshift = Shift::in_gear(ClutchMode::DualClutch, THIRD, THIRD_RPM);
    assert!(!upshift.shift_into(FOURTH).gear_waits);
}

#[test]
fn a_gear_from_the_clutch_pedal_goes_in_at_once() {
    let mut shift = Shift::with_the_clutch(ClutchMode::Assisted, RANGE.0, 0.0);
    shift.hold(300);
    shift.raw.clutch = 0;
    assert!(!shift.tick().gear_waits);
}

#[test]
fn the_games_gear_change_gets_the_gears_engine_speed_for_a_moment() {
    let mut shift = Shift::from_neutral(THIRD_RPM);
    assert!(is_third_rpm(shift.shift_into(THIRD).shift_rpm));
    assert!(is_third_rpm(shift.hold(290).shift_rpm));
    assert_eq!(shift.tick().shift_rpm, None);
}

#[test]
fn the_clutch_pulls_a_slow_engine_up_for_up_to_a_second() {
    let engaging = |change: fn(&mut Shift)| {
        let mut shift = Shift::with_the_clutch(ClutchMode::Assisted, RANGE.0, 0.0);
        change(&mut shift);
        shift.hold(300);
        shift.raw.clutch = 0;
        shift
    };
    let mut shift = engaging(|_| {});
    assert!(shift.tick().engine_rpm.is_some());
    assert!(shift.hold(990).engine_rpm.is_some());
    assert_eq!(shift.tick().engine_rpm, None);

    let mut switched_off = engaging(|shift| shift.config.clutch_pull = false);
    assert_eq!(switched_off.tick().engine_rpm, None);
    let mut own_clutch = engaging(|shift| {
        shift.car.drivetrain.clutch.slip_state = Some(SlipState::default());
    });
    assert_eq!(own_clutch.tick().engine_rpm, None);
}

#[test]
fn a_shift_at_walking_pace_is_not_matched() {
    let mut shift = Shift::from_neutral(RANGE.0);
    shift.car.motion.speed_m_s = 2.9;
    shift.raw.throttle = pedal(0.5);
    let matched = shift.shift_into(THIRD);
    assert_eq!(
        matched,
        RevMatched {
            gear_waits: false,
            shift_rpm: None,
            engine_rpm: None,
            throttle: shift.controls.throttle.position(),
        }
    );
    // Nor once the car is faster.
    shift.car.motion.speed_m_s = 24.0;
    assert_eq!(shift.tick().shift_rpm, None);
}

#[test]
fn a_dead_engine_is_not_matched() {
    let mut shift = Shift::from_neutral(RANGE.0);
    shift.car.engine.simulated.switch_off(shift.now);
    let matched = shift.shift_into(THIRD);
    assert!(!matched.gear_waits);
    assert_eq!((matched.shift_rpm, matched.engine_rpm), (None, None));
}

#[test]
fn a_fast_engine_loses_the_throttle_while_the_clutch_is_pressed() {
    let mut shift = Shift::with_the_clutch(ClutchMode::Assisted, 7000.0, 1.0);
    assert_eq!(shift.tick().throttle, 0.0);
    assert_eq!(shift.hold(590).throttle, 0.0);
    // Then the driver is holding it down. It comes back over 100 ms.
    let halfway = shift.hold(50).throttle;
    assert!((halfway - 0.5).abs() < 0.01, "{halfway}");
    assert_eq!(shift.hold(50).throttle, 1.0);

    let mut near = Shift::with_the_clutch(ClutchMode::Assisted, THIRD_RPM + 300.0, 1.0);
    assert_eq!(near.tick().throttle, 1.0);
}

#[test]
fn an_upshift_cuts_the_throttle_for_a_moment() {
    let mut shift = Shift::in_gear(ClutchMode::DualClutch, THIRD, 7236.0);
    shift.car.motion.speed_m_s = 30.0;
    shift.raw.throttle = pedal(1.0);
    shift.hold(100);
    assert_eq!(shift.shift_into(FOURTH).throttle, 0.0);
    assert_eq!(shift.hold(140).throttle, 0.0);
    assert!(shift.tick().throttle > 0.0);
    assert_eq!(shift.hold(100).throttle, 1.0);
}

#[test]
fn an_automatically_opened_clutch_cuts_it_as_long_as_it_is_open() {
    let mut shift = Shift::in_gear(ClutchMode::Assisted, THIRD, 7000.0);
    shift.raw.throttle = pedal(1.0);
    shift.car.drivetrain.clutch.disengaged_automatically = true;
    assert_eq!(shift.hold(2000).throttle, 0.0);
}

#[test]
fn a_slipping_clutch_takes_the_throttle_until_it_drags_the_engine_down() {
    for (engine_near_stall, throttle) in [(false, 1.0), (true, 0.0)] {
        let mut shift = Shift::in_gear(ClutchMode::DualClutch, THIRD, 7236.0);
        shift.car.motion.speed_m_s = 30.0;
        shift.raw.throttle = pedal(1.0);
        shift.hold(100);
        shift.car.drivetrain.clutch.slip_state = Some(SlipState {
            slipping: true,
            engine_near_stall,
            stalled_engine: false,
        });
        assert_eq!(shift.shift_into(FOURTH).throttle, throttle);
    }
}

#[test]
fn neutral_between_two_gears_cuts_the_throttle() {
    for (clutch_mode, throttle) in [(ClutchMode::Assisted, 0.0), (ClutchMode::Strict, 1.0)] {
        let mut shift = Shift::in_gear(clutch_mode, THIRD, THIRD_RPM);
        shift.raw.throttle = pedal(1.0);
        shift.tick();
        assert_eq!(shift.shift_into(Gear::Neutral).throttle, throttle);
    }
}

#[test]
fn strict_clutch_leaves_the_throttle_and_the_gears_to_the_driver() {
    let mut shift = Shift::in_gear(ClutchMode::Strict, Gear::Neutral, RANGE.0);
    let matched = shift.shift_into(THIRD);
    assert!(!matched.gear_waits);
    assert_eq!(matched.throttle, 0.0);
    // The game still needs its engine speeds.
    assert!(is_third_rpm(matched.shift_rpm));
    assert!(matched.engine_rpm.is_some());

    let mut shift = Shift::with_the_clutch(ClutchMode::Strict, 7000.0, 1.0);
    assert_eq!(shift.tick().throttle, 1.0);
}

#[test]
fn the_engine_revs_freely_with_the_clutch_pressed_if_switched_on() {
    let free_revs = |change: fn(&mut Shift)| {
        let mut shift = Shift::with_the_clutch(ClutchMode::Assisted, 7000.0, 1.0);
        shift.config.free_rev = true;
        change(&mut shift);
        let first = shift.tick();
        let rising = shift.tick().shift_rpm > first.shift_rpm;
        // Its throttle isn't cut.
        assert_eq!(rising, first.throttle == 1.0);
        rising
    };
    assert!(free_revs(|_| {}));
    assert!(!free_revs(|shift| shift.config.free_rev = false));
    let mut slow = Shift::with_the_clutch(ClutchMode::Assisted, 7000.0, 1.0);
    slow.config.free_rev = true;
    slow.car.motion.speed_m_s = 2.9;
    assert_eq!(slow.tick().shift_rpm, None);
    let mut in_neutral = Shift::from_neutral(7000.0);
    in_neutral.config.free_rev = true;
    in_neutral.raw.clutch = pedal(1.0);
    assert_eq!(in_neutral.tick().shift_rpm, None);
}

#[test]
fn switched_off_it_changes_nothing() {
    let mut shift = Shift::from_neutral(RANGE.0);
    shift.config.enabled = false;
    let matched = shift.shift_into(THIRD);
    assert!(!matched.gear_waits);
    assert_eq!((matched.shift_rpm, matched.engine_rpm), (None, None));
    assert_eq!(matched.throttle, 0.0);
}

/// The lever goes into 3rd from neutral, with the engine idling at 24 m/s.
fn into_third(config: DrivetrainConfig, car: &mut Car) -> [Option<Gear>; 40] {
    let mut control = DrivetrainControl::new(config, Box::new(LeverOrPaddle));
    let mut controls = controls_with_instant_lever();
    let mut now = Instant::now();
    car.motion.speed_m_s = 24.0;
    car.engine.rpm = Some(RANGE.0);
    controls.update(&lever_at(Gear::Neutral), now);
    control.update(&controls, car, false, now);
    [(); 40].map(|()| {
        now += TICK;
        controls.update(&lever_at(Gear::Forward(3)), now);
        let decision = control.update(&controls, car, false, now);
        let waits = decision.game_gear.is_none();
        assert_eq!(decision.throttle > 0.0, waits, "it revs up meanwhile");
        decision.game_gear
    })
}

#[test]
fn a_gear_waits_for_the_engine_and_then_goes_in() {
    let gears = into_third(DrivetrainConfig::default(), &mut car());
    assert_eq!(gears.first(), Some(&None));
    assert_eq!(gears.last(), Some(&Some(Gear::Forward(3))));
}

#[test]
fn a_gear_goes_in_at_once_with_rev_matching_off() {
    let mut config = DrivetrainConfig::default();
    config.rev_match.enabled = false;
    let gears = into_third(config, &mut car());
    assert_eq!(gears, [Some(Gear::Forward(3)); 40]);
}

#[test]
fn a_stalled_engine_gets_no_throttle() {
    let mut control = DrivetrainControl::new(DrivetrainConfig::default(), Box::new(LeverOrPaddle));
    let mut controls = Controls::default();
    let mut car = car();
    let now = Instant::now();
    let raw = RawControls {
        throttle: AxisRange::PEDAL.value_at(1.0),
        ..RawControls::default()
    };
    controls.update(&raw, now);
    assert_eq!(
        control.update(&controls, &mut car, false, now).throttle,
        1.0
    );

    let stall = Some(StallCause::StoppedInGear);
    let engine = &mut car.engine.simulated;
    engine.update(stall, false, &controls, false, ClutchMode::Assisted, now);
    let still_stalling = now + TICK;
    let long_after = now + Duration::from_secs(5);
    engine.update(
        stall,
        false,
        &controls,
        false,
        ClutchMode::Assisted,
        long_after,
    );
    let decision = control.update(&controls, &mut car, false, still_stalling);
    assert_eq!(decision.throttle, 0.0);
}
