//! Checks on the oracle itself: with the clock passed in, the old FFB model and shaper are
//! deterministic, so a difference between old and new is the rewrite's and never noise. If
//! this fails, the old crate reads time or state from somewhere the harness doesn't control.

use std::time::{Duration, Instant};

use equiv::compare::assert_same;
use old::ffb::{Category, Conditions, Ffb, Output, Shaper};
use proptest::prelude::*;

/// One game frame's inputs, the ones the property varies.
#[derive(Clone, Debug)]
struct Frame {
    dt_ms: u64,
    speed: f32,
    throttle: f32,
    gear: Option<i32>,
    rpm_fraction: Option<f32>,
    stalled: bool,
    crank: bool,
    flat_tires: u8,
    position: Option<f32>,
}

fn frame() -> impl Strategy<Value = Frame> {
    (
        1u64..50,
        0.0f32..60.0,
        0.0f32..=1.0,
        prop::option::of(-1i32..=8),
        prop::option::of(0.0f32..=1.0),
        any::<bool>(),
        any::<bool>(),
        0u8..4,
        prop::option::of(-1.0f32..=1.0),
    )
        .prop_map(
            |(dt_ms, speed, throttle, gear, rpm_fraction, stalled, crank, flat_tires, position)| {
                Frame {
                    dt_ms,
                    speed,
                    throttle,
                    gear,
                    rpm_fraction,
                    stalled,
                    crank,
                    flat_tires,
                    position,
                }
            },
        )
}

fn conditions(f: &Frame, tick: u32) -> Conditions {
    Conditions {
        enabled: Category::ALL_ON,
        gain: 0.8,
        min_force: 0.04,
        rotation_deg: 900.0,
        driving: true,
        paused: false,
        // The counter changes each frame, so the watchdog stays open.
        player_updates: tick + 1,
        speed: f.speed,
        lock: None,
        motion: None,
        throttle: f.throttle,
        road_wheel: None,
        chassis: None,
        flat_tires: f.flat_tires,
        follow: None,
        surfaces: [String::new(), String::new()],
        stalled: f.stalled,
        stall_shudder: f.stalled,
        crank: f.crank,
        gear: f.gear,
        rpm_fraction: f.rpm_fraction,
        engine_buzz: 1.0,
        shift_kick: 1.0,
        centering: 1.0,
        centering_damper: 1.0,
        tire_window: (12.0, 22.0),
        mass_weight: 1.0,
        parking_weight: 1.0,
        soft_lock: 1.0,
        soft_lock_ramp_deg: 20.0,
    }
}

/// Run the old frame stage and shaper over `frames` from `start`, one device tick per frame.
fn run(start: Instant, frames: &[Frame]) -> Vec<Output> {
    let mut ffb = Ffb::new_at(start);
    let mut shaper = Shaper::new_at(start);
    let mut now = start;
    let mut out = Vec::with_capacity(frames.len());
    for (tick, f) in frames.iter().enumerate() {
        now += Duration::from_millis(f.dt_ms);
        let c = conditions(f, tick as u32);
        let (mut o, target) = ffb.effects_at(0.0, &c, now);
        let shaped = shaper.shape(&target, f.position, true, true, now);
        o.apply(&shaped);
        out.push(o);
    }
    out
}

proptest! {
    #[test]
    fn old_ffb_is_deterministic_with_the_clock_passed_in(
        frames in prop::collection::vec(frame(), 1..200),
    ) {
        let start = Instant::now();
        let a = run(start, &frames);
        // A different wall-clock start: only the time between frames may matter.
        let b = run(start + Duration::from_secs(3600), &frames);
        for (i, (x, y)) in a.iter().zip(&b).enumerate() {
            assert_same(x, y, (i, &frames[i]));
        }
    }
}
