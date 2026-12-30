//! The mod's own engine: stalling, starting and being switched off.

use std::time::{Duration, Instant};

use dryverpunk_input::gearbox::clutch::ClutchMode;
use dryverpunk_input::gearbox::engine::{EngineState, SimulatedEngine, StartedBy};
use dryverpunk_input::gearbox::input::{Controls, RawControls};
use dryverpunk_input::gearbox::stall::StallCause;

/// What goes on around the engine.
#[derive(Clone, Copy, Default)]
struct Around {
    stall: Option<StallCause>,
    gear_not_engaged: bool,
    start: bool,
    throttle_start: bool,
}

const CLUTCH_PRESSED: Around = Around {
    stall: None,
    gear_not_engaged: true,
    start: false,
    throttle_start: false,
};

fn stalled_by(cause: StallCause) -> Around {
    Around {
        stall: Some(cause),
        ..Around::default()
    }
}

struct TestEngine {
    engine: SimulatedEngine,
    clutch_mode: ClutchMode,
    controls: Controls,
    start: Instant,
}

impl TestEngine {
    fn running(clutch_mode: ClutchMode) -> Self {
        Self {
            engine: SimulatedEngine::default(),
            clutch_mode,
            controls: Controls::default(),
            start: Instant::now(),
        }
    }

    /// Stalled at 0 ms and off since 1,000.
    fn off(cause: StallCause) -> Self {
        let mut engine = Self::running(ClutchMode::Assisted);
        engine.at(0, stalled_by(cause));
        engine.at(1000, stalled_by(cause));
        assert_eq!(engine.state(), "off");
        engine
    }

    fn at(&mut self, ms: u64, around: Around) -> Option<StartedBy> {
        let now = self.start + Duration::from_millis(ms);
        let raw = RawControls {
            start: i32::from(around.start),
            ..RawControls::default()
        };
        self.controls.update(&raw, now);
        self.engine.update(
            around.stall,
            around.gear_not_engaged,
            &self.controls,
            around.throttle_start,
            self.clutch_mode,
            now,
        )
    }

    fn state(&self) -> &'static str {
        match self.engine.state() {
            EngineState::Running => "running",
            EngineState::Stalling { .. } => "stalling",
            EngineState::Off { .. } => "off",
            EngineState::Cranking { .. } => "cranking",
        }
    }
}

#[test]
fn a_stall_can_be_saved_for_a_second_or_half_with_strict_clutch() {
    for (clutch_mode, ms) in [
        (ClutchMode::Assisted, 1000),
        (ClutchMode::DualClutch, 1000),
        (ClutchMode::Strict, 500),
    ] {
        let stall = stalled_by(StallCause::StoppedInGear);
        let mut engine = TestEngine::running(clutch_mode);
        engine.at(0, stall);
        engine.at(ms - 1, stall);
        assert_eq!(engine.state(), "stalling", "{clutch_mode:?}");
        engine.at(ms, stall);
        assert_eq!(engine.state(), "off", "{clutch_mode:?}");
        assert_eq!(engine.engine.stall_cause(), Some(StallCause::StoppedInGear));

        let mut engine = TestEngine::running(clutch_mode);
        engine.at(0, stall);
        engine.at(ms - 1, CLUTCH_PRESSED);
        assert_eq!(engine.state(), "running", "{clutch_mode:?}");
        assert_eq!(engine.engine.stall_cause(), None);
    }
}

#[test]
fn a_lower_gear_saves_only_an_engine_that_was_too_slow() {
    for (cause, state) in [
        (StallCause::Speed, "running"),
        (StallCause::StoppedInGear, "stalling"),
        (StallCause::Clutch, "stalling"),
        (StallCause::WrongWay, "stalling"),
        (StallCause::NoClutch, "stalling"),
    ] {
        let mut engine = TestEngine::running(ClutchMode::Assisted);
        engine.at(0, stalled_by(cause));
        engine.at(100, Around::default());
        assert_eq!(engine.state(), state, "{cause:?}");
    }
}

#[test]
fn off_it_stays_off_without_a_start() {
    let mut engine = TestEngine::off(StallCause::Speed);
    engine.at(1100, CLUTCH_PRESSED);
    engine.at(9000, Around::default());
    assert_eq!(engine.state(), "off");
}

#[test]
fn the_start_input_cranks_it_for_half_a_second_with_the_gear_out() {
    let start = |gear_not_engaged| Around {
        gear_not_engaged,
        start: true,
        ..Around::default()
    };
    let mut engine = TestEngine::off(StallCause::Speed);
    engine.at(1100, start(false));
    assert_eq!(engine.state(), "off", "in gear");
    engine.at(1150, start(true));
    assert_eq!(engine.state(), "off", "held since before");
    engine.at(1180, CLUTCH_PRESSED);
    engine.at(1200, start(true));
    assert_eq!(engine.state(), "cranking");
    assert_eq!(engine.at(1699, CLUTCH_PRESSED), None);
    assert_eq!(engine.at(1700, CLUTCH_PRESSED), Some(StartedBy::Button));
    assert_eq!(engine.state(), "running");
}

#[test]
fn letting_the_clutch_up_stops_the_starter() {
    let mut engine = TestEngine::off(StallCause::WrongWay);
    let start = Around {
        start: true,
        ..CLUTCH_PRESSED
    };
    engine.at(1100, start);
    engine.at(1200, Around::default());
    assert_eq!(engine.state(), "off");
    assert_eq!(engine.engine.stall_cause(), Some(StallCause::WrongWay));
    engine.at(3000, CLUTCH_PRESSED);
    assert_eq!(engine.state(), "off", "it needs another press");
}

#[test]
fn the_throttle_starts_it_a_while_after_the_stall_and_in_gear() {
    let throttle = Around {
        throttle_start: true,
        ..Around::default()
    };
    let mut engine = TestEngine::off(StallCause::Speed);
    engine.at(1499, throttle);
    assert_eq!(engine.state(), "off");
    engine.at(1500, throttle);
    assert_eq!(engine.state(), "cranking");
    assert_eq!(engine.at(2000, throttle), Some(StartedBy::Throttle));

    let mut engine = TestEngine::off(StallCause::Speed);
    engine.at(1500, throttle);
    engine.at(1600, CLUTCH_PRESSED);
    assert_eq!(engine.state(), "off", "letting go of it stops the starter");
}

#[test]
fn a_push_start_runs_it_at_once() {
    let mut engine = TestEngine::off(StallCause::Speed);
    assert!(engine.engine.push_start());
    assert_eq!(engine.state(), "running");
    assert!(!engine.engine.push_start(), "it runs already");

    engine.at(2000, stalled_by(StallCause::Speed));
    assert!(!engine.engine.push_start(), "it only stalls yet");
    assert_eq!(engine.state(), "stalling");

    let mut engine = TestEngine::off(StallCause::Speed);
    let start = Around {
        start: true,
        ..CLUTCH_PRESSED
    };
    engine.at(1100, start);
    assert!(engine.engine.push_start(), "while the starter turns");
}

#[test]
fn switched_off_only_the_start_input_starts_it() {
    let mut engine = TestEngine::running(ClutchMode::Assisted);
    engine.engine.switch_off(engine.start);
    assert_eq!(engine.state(), "off");
    assert_eq!(engine.engine.stall_cause(), Some(StallCause::SwitchedOff));

    let throttle = Around {
        throttle_start: true,
        ..CLUTCH_PRESSED
    };
    engine.at(9000, throttle);
    assert!(!engine.engine.push_start());
    assert_eq!(engine.state(), "off");

    let start = Around {
        start: true,
        ..CLUTCH_PRESSED
    };
    engine.at(9100, start);
    assert_eq!(engine.at(9600, CLUTCH_PRESSED), Some(StartedBy::Button));
}

#[test]
fn switching_off_ends_a_stall_at_once_and_does_nothing_to_a_dead_engine() {
    let mut engine = TestEngine::running(ClutchMode::Assisted);
    engine.at(0, stalled_by(StallCause::Speed));
    engine.engine.switch_off(engine.start);
    assert_eq!(engine.state(), "off");
    assert_eq!(engine.engine.stall_cause(), Some(StallCause::SwitchedOff));

    let mut engine = TestEngine::off(StallCause::Speed);
    engine.engine.switch_off(engine.start);
    assert_eq!(engine.engine.stall_cause(), Some(StallCause::Speed));
}
