//! Step 1 of the rewrite (docs/tasks/16-core-rewrite/01-signal-steering-drag-car.md): the leaf
//! modules, old against new. For now `signal` (`Rate`, `Since`); `steering`, `drag` and `car`
//! join as they're written.

use std::time::{Duration, Instant};

use equiv::compare::assert_same;
use proptest::prelude::*;

/// Where the new crate keeps what the old one has in `signal`.
use new::util::time as new_signal;
use old::signal as old_signal;

// ---------------------------------------------------------------------------------------------
// Rate
// ---------------------------------------------------------------------------------------------

/// A reading: mostly finite, sometimes none or not finite (each resets the tracker).
fn reading() -> impl Strategy<Value = Option<f32>> {
    prop_oneof![
        8 => (-1e4f32..1e4).prop_map(Some),
        1 => Just(None),
        1 => prop_oneof![
            Just(Some(f32::NAN)),
            Just(Some(f32::INFINITY)),
            Just(Some(f32::NEG_INFINITY)),
        ],
    ]
}

/// A tick's `dt`: mostly inside the window `0.0005..0.25`, plus its edges, values just past
/// them, zero, negative and NaN.
fn dt() -> impl Strategy<Value = f32> {
    prop_oneof![
        6 => 0.0f32..0.5,
        1 => prop_oneof![
            Just(0.0005),
            Just(f32::from_bits(0.0005f32.to_bits() - 1)),
            Just(0.25),
            Just(f32::from_bits(0.25f32.to_bits() - 1)),
            Just(0.0),
            Just(-0.01),
            Just(f32::NAN),
            Just(f32::INFINITY),
        ],
    ]
}

/// The smoothing time constant: usually small and positive, sometimes zero, negative or NaN.
fn tau() -> impl Strategy<Value = f32> {
    prop_oneof![
        6 => 0.0f32..0.2,
        1 => prop_oneof![Just(0.0), Just(-0.05), Just(f32::NAN), Just(f32::INFINITY)],
    ]
}

type RateStep = (Option<f32>, f32, f32);

/// Run both `Rate`s over `steps`, comparing what `update` returns and then `get`, every step.
fn check_rate(steps: &[RateStep]) {
    let mut old = old_signal::Rate::default();
    let mut new = new_signal::Rate::default();
    for (i, &(value, dt, tau)) in steps.iter().enumerate() {
        let a = old.update(value, dt, tau);
        let b = new.update(value, dt, tau);
        assert_same(&a, &b, ("update", i, &steps[..=i]));
        assert_same(&old.get(), &new.get(), ("get", i, &steps[..=i]));
    }
}

proptest! {
    #[test]
    fn rate_matches(steps in prop::collection::vec((reading(), dt(), tau()), 1..300)) {
        check_rate(&steps);
    }

    /// Long runs of finite readings at steady tick rates, the way the plugin calls it, so the
    /// smoothing has time to settle and carry rounding forward.
    #[test]
    fn rate_matches_steady_ticks(
        start in -1e3f32..1e3,
        slopes in prop::collection::vec(-50.0f32..50.0, 1..400),
        dt in prop_oneof![Just(1.0f32 / 60.0), Just(1.0 / 144.0), Just(1.0 / 500.0), 0.001f32..0.05],
        tau in 0.0f32..0.2,
    ) {
        let mut value = start;
        let steps: Vec<RateStep> = slopes
            .iter()
            .map(|slope| {
                value += slope * dt;
                (Some(value), dt, tau)
            })
            .collect();
        check_rate(&steps);
    }
}

/// The old test `rate_is_smoothed_and_survives_repeated_readings`: a reading that rises 1 per
/// second but changes only every third tick.
#[test]
fn rate_old_scenario_repeated_readings() {
    let dt = 1.0 / 180.0;
    let steps: Vec<RateStep> = (0..180u16)
        .map(|i| (Some(f32::from(i / 3) * 3.0 * dt), dt, 0.04))
        .collect();
    check_rate(&steps);
}

/// The old test `rate_starts_again_without_a_reading`.
#[test]
fn rate_old_scenario_restarts() {
    check_rate(&[
        (Some(0.0), 0.01, 0.04),
        (Some(1.0), 0.01, 0.04),
        (None, 0.01, 0.04),
        (Some(f32::NAN), 0.01, 0.04),
        (Some(5.0), 0.01, 0.04),
        (Some(9.0), 0.5, 0.04),
    ]);
}

// ---------------------------------------------------------------------------------------------
// Since
// ---------------------------------------------------------------------------------------------

/// What a test does to a `Since`, at a time in ms from a common start. Times come in any
/// order, so the clock can go backward too.
#[derive(Clone, Copy, Debug)]
enum SinceOp<T> {
    Update(T, u64),
    Elapsed(u64),
    Clear,
}

fn since_ops<T: Clone + std::fmt::Debug>(
    value: impl Strategy<Value = T> + Clone,
) -> impl Strategy<Value = Vec<SinceOp<T>>> {
    let op = prop_oneof![
        4 => (value, 0u64..10_000).prop_map(|(v, t)| SinceOp::Update(v, t)),
        4 => (0u64..10_000).prop_map(SinceOp::Elapsed),
        1 => Just(SinceOp::Clear),
    ];
    prop::collection::vec(op, 1..200)
}

/// Run both `Since`s over `ops`, comparing every result.
fn check_since<T: PartialEq + Copy + std::fmt::Debug>(ops: &[SinceOp<T>]) {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let mut old = old_signal::Since::<T>::default();
    let mut new = new_signal::Since::<T>::default();
    for (i, &op) in ops.iter().enumerate() {
        let context = (i, &ops[..=i]);
        match op {
            SinceOp::Update(v, t) => {
                assert_same(&old.update(v, at(t)), &new.update(v, at(t)), context)
            }
            SinceOp::Elapsed(t) => assert_same(&old.elapsed(at(t)), &new.elapsed(at(t)), context),
            SinceOp::Clear => {
                old.clear();
                new.clear();
            }
        }
    }
}

proptest! {
    /// A gear, as `gearbox` uses it: few values, so repeats (no restart) are common.
    #[test]
    fn since_matches_on_gears(ops in since_ops(-1i32..3)) {
        check_since(&ops);
    }

    /// A side, as `gearbox` uses it.
    #[test]
    fn since_matches_on_bools(ops in since_ops(any::<bool>())) {
        check_since(&ops);
    }
}

/// The old test `since_restarts_when_the_value_changes`.
#[test]
fn since_old_scenario() {
    use SinceOp::{Clear, Elapsed, Update};
    check_since(&[
        Elapsed(0),
        Update(3, 0),
        Update(3, 50),
        Elapsed(50),
        Update(2, 60),
        Elapsed(70),
        Clear,
        Elapsed(80),
        Update(2, 80),
    ]);
}
