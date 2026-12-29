//! Random ticks through the old engine and the new one: same state, cause and starts.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox::{self as old, StallCause};
use dryverpunk_input::gearbox::clutch::ClutchMode;
use dryverpunk_input::gearbox::engine::{EngineState, SimulatedEngine, StartedBy};
use dryverpunk_input::gearbox::input::{Controls, RawControls};

mod common;
use common::{Random, old_state};

const CAUSES: [StallCause; 5] = [
    StallCause::Speed,
    StallCause::StoppedInGear,
    StallCause::Clutch,
    StallCause::WrongWay,
    StallCause::NoClutch,
];

#[test]
fn matches_the_old_engine() {
    let mut random = Random::new();
    let (mut button, mut throttle, mut pushed, mut stopped, mut saved, mut switched_off) =
        (0, 0, 0, 0, 0, 0);
    for strict_clutch in [false, true] {
        let mut old = old::Engine::default();
        old.strict_clutch = strict_clutch;
        let mut new = SimulatedEngine::default();
        let clutch_mode = if strict_clutch {
            ClutchMode::Strict
        } else {
            ClutchMode::Assisted
        };
        let mut raw = RawControls::default();
        let mut controls = Controls::default();
        let mut now = Instant::now();
        let (mut stall, mut gear_not_engaged, mut throttle_start) = (None, false, false);
        for tick in 0..500_000 {
            now += Duration::from_millis(random.below(40));
            // Held for a while, as a driver would.
            if random.below(20) == 0 {
                stall = CAUSES.get(random.below(8) as usize).copied();
            }
            if random.below(40) == 0 {
                gear_not_engaged = !gear_not_engaged;
            }
            if random.below(40) == 0 {
                throttle_start = !throttle_start;
            }
            raw.start = i32::from(random.below(20) == 0);
            controls.update(&raw, now);
            let before = new.state();
            if random.below(200) == 0 {
                let started = new.push_start();
                assert_eq!(started, old.push_start(), "tick {tick}");
                pushed += u32::from(started);
            }
            if random.below(500) == 0 {
                new.switch_off(now);
                old.switch_off(now);
                assert_eq!(new.stall_cause(), old.cause(), "tick {tick}");
                switched_off += u32::from(new.stall_cause() == Some(StallCause::SwitchedOff));
            }
            let started = new.update(
                stall,
                gear_not_engaged,
                &controls,
                throttle_start,
                clutch_mode,
                now,
            );
            assert_eq!(
                started.map(|by| by == StartedBy::Throttle),
                old.update(
                    stall,
                    gear_not_engaged,
                    controls.start.just_pressed(),
                    throttle_start,
                    now
                ),
                "tick {tick}"
            );
            assert_eq!(old_state(new.state()), old.state(), "tick {tick}");
            assert_eq!(new.stall_cause(), old.cause(), "tick {tick}");
            match (before, new.state(), started) {
                (_, _, Some(StartedBy::Button)) => button += 1,
                (_, _, Some(StartedBy::Throttle)) => throttle += 1,
                (EngineState::Cranking { .. }, EngineState::Off { .. }, _) => stopped += 1,
                (EngineState::Stalling { .. }, EngineState::Running, _) => saved += 1,
                _ => {}
            }
        }
    }
    println!(
        "button {button}, throttle {throttle}, push {pushed}, stopped {stopped}, saved {saved}, \
         switched off {switched_off}"
    );
    assert!(
        [button, throttle, pushed, stopped, saved]
            .iter()
            .all(|n| *n > 100)
    );
}
