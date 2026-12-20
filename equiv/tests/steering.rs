//! Step 1 of the rewrite (docs/tasks/16-core-rewrite/01-signal-steering-drag-car.md): the old
//! `steering` module against the new `vehicle::steering`.
//!
//! The adapter (`new_api`) is the only place that knows the new API. Functions the new crate
//! doesn't have yet are `unimplemented!()`, and their tests are `#[ignore]`d until they are.

use equiv::compare::assert_same;
use old::steering as old_api;
use proptest::prelude::*;

/// The new crate's steering, in the old functions' shape.
mod new_api {
    use new::vehicle::steering::SteeringParams;

    const P: SteeringParams = SteeringParams::DEFAULT;

    pub const CENTER_EPSILON: f32 = P.epsilon;
    pub const CABIN_LOCK_DEG: f32 = P.cabin_lock_deg;
    pub const CABIN_LINEAR_DEG: f32 = P.cabin_linear_deg;
    pub const CABIN_CUBIC_DEG: f32 = P.cabin_cubic_deg;
    pub const CABIN_HALF_LOCK_DEG: f32 = P.cabin_half_lock_deg();

    pub fn cabin_deg(n: f32) -> f32 {
        P.cabin_deg(n)
    }

    pub fn cabin_input_for_angle(degrees: f32) -> f32 {
        P.cabin_input_for_angle(degrees)
    }

    pub fn direct_steer(_wheel: f32, _range: f32, _curve: f32) -> f32 {
        unimplemented!("direct_steer isn't in core/ yet")
    }

    pub fn steer_command(_wheel: f32, _range: f32, _curve: f32, _cabin_lock: bool) -> f32 {
        unimplemented!("steer_command isn't in core/ yet")
    }

    pub fn follow_position(
        _road_wheel: f32,
        _max_turn_deg: f32,
        _steer_range: f32,
        _cabin_lock: bool,
    ) -> f32 {
        unimplemented!("follow_position isn't in core/ yet")
    }
}

/// The old crate's cabin curve. It's private there, so this is its expression, copied, on the
/// old crate's public constants.
fn old_cabin_deg(n: f32) -> f32 {
    old_api::CABIN_LINEAR_DEG * n + old_api::CABIN_CUBIC_DEG * n * n * n
}

// ---------------------------------------------------------------------------------------------
// Inputs
// ---------------------------------------------------------------------------------------------

/// Any f32 at all: proptest's `any` covers normal, subnormal, zero, infinite and NaN values.
fn any_f32() -> impl Strategy<Value = f32> {
    any::<f32>()
}

/// A cabin wheel angle, degrees: around full lock and past it, plus the edges.
fn angle() -> impl Strategy<Value = f32> {
    prop_oneof![
        6 => -400.0f32..400.0,
        2 => -2.0f32..2.0,
        1 => prop_oneof![
            Just(0.0),
            Just(-0.0),
            Just(162.5),
            Just(-162.5),
            Just(f32::from_bits(162.5f32.to_bits() + 1)),
            Just(f32::from_bits(162.5f32.to_bits() - 1)),
            Just(f32::MIN_POSITIVE),
            Just(-f32::MIN_POSITIVE),
            Just(f32::from_bits(1)),
            Just(f32::NAN),
            Just(-f32::NAN),
            Just(f32::INFINITY),
            Just(f32::NEG_INFINITY),
            Just(f32::MAX),
        ],
        1 => any_f32(),
    ]
}

/// A turn input `n`: mostly -1..1, sometimes past it or not finite.
fn turn_input() -> impl Strategy<Value = f32> {
    prop_oneof![
        6 => -1.0f32..=1.0,
        1 => -3.0f32..3.0,
        1 => prop_oneof![Just(0.0), Just(-0.0), Just(1.0), Just(-1.0), Just(f32::NAN)],
        1 => any_f32(),
    ]
}

/// A steering range (the mapping's `steer_range`, a fraction of the wheel): the usual 0.1..1,
/// plus 0, negative and tiny, which divide badly.
fn range() -> impl Strategy<Value = f32> {
    prop_oneof![
        6 => 0.1f32..=1.0,
        1 => prop_oneof![
            Just(0.0),
            Just(-0.0),
            Just(-0.6),
            Just(1e-30),
            Just(325.0 / 900.0),
            Just(f32::NAN),
        ],
    ]
}

/// A response curve (`steer.curve`): the setting's 0.5..3, plus 0, 1 exactly and odd values.
fn curve() -> impl Strategy<Value = f32> {
    prop_oneof![
        6 => 0.5f32..3.0,
        1 => prop_oneof![Just(1.0), Just(0.0), Just(-1.0), Just(f32::NAN), Just(f32::INFINITY)],
    ]
}

/// A wheel position for `range`: mostly within ±1.5 range, and the center band's edge and
/// its neighbors often, where the output jumps from 0 to `CENTER_EPSILON`.
fn wheel_for(range: f32) -> impl Strategy<Value = f32> {
    let edge = old_api::CENTER_EPSILON * range;
    prop_oneof![
        6 => (-1.5f32..1.5).prop_map(move |x| x * range),
        2 => prop_oneof![
            Just(edge),
            Just(-edge),
            Just(f32::from_bits(edge.to_bits().wrapping_add(1))),
            Just(f32::from_bits(edge.to_bits().wrapping_sub(1))),
            Just(range),
            Just(-range),
            Just(0.0),
            Just(-0.0),
        ],
        1 => -2.0f32..2.0,
        1 => any_f32(),
    ]
}

// ---------------------------------------------------------------------------------------------
// Constants and the cabin curve
// ---------------------------------------------------------------------------------------------

#[test]
fn constants_match() {
    assert_same(
        &old_api::CENTER_EPSILON,
        &new_api::CENTER_EPSILON,
        "CENTER_EPSILON",
    );
    assert_same(
        &old_api::CABIN_LOCK_DEG,
        &new_api::CABIN_LOCK_DEG,
        "CABIN_LOCK_DEG",
    );
    assert_same(
        &old_api::CABIN_LINEAR_DEG,
        &new_api::CABIN_LINEAR_DEG,
        "CABIN_LINEAR_DEG",
    );
    assert_same(
        &old_api::CABIN_CUBIC_DEG,
        &new_api::CABIN_CUBIC_DEG,
        "CABIN_CUBIC_DEG",
    );
    assert_same(
        &old_api::CABIN_HALF_LOCK_DEG,
        &new_api::CABIN_HALF_LOCK_DEG,
        "CABIN_HALF_LOCK_DEG",
    );
}

proptest! {
    #[test]
    fn cabin_deg_matches(n in turn_input()) {
        assert_same(&old_cabin_deg(n), &new_api::cabin_deg(n), n);
    }

    #[test]
    fn cabin_input_for_angle_matches(degrees in angle()) {
        assert_same(
            &old_api::cabin_input_for_angle(degrees),
            &new_api::cabin_input_for_angle(degrees),
            degrees,
        );
    }
}

/// Every f32 from 0 to 200 degrees and their negatives, one by one: about 2.2 billion inputs,
/// too slow for every run. `cargo test -p equiv --release --test steering -- --ignored
/// cabin_input_exhaustive` (a few minutes).
#[test]
#[ignore = "exhaustive: run by hand with --release"]
fn cabin_input_exhaustive() {
    let end = 200.0f32.to_bits();
    for bits in 0..=end {
        for degrees in [f32::from_bits(bits), -f32::from_bits(bits)] {
            let (a, b) = (
                old_api::cabin_input_for_angle(degrees),
                new_api::cabin_input_for_angle(degrees),
            );
            if a.to_bits() != b.to_bits() {
                panic!("cabin_input_for_angle({degrees:e}): old {a:e}, new {b:e}");
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// direct_steer, steer_command, follow_position
// ---------------------------------------------------------------------------------------------

/// A range and a wheel position for it.
fn range_and_wheel() -> impl Strategy<Value = (f32, f32)> {
    range().prop_flat_map(|r| (Just(r), wheel_for(r)))
}

proptest! {
    #[test]
    #[ignore = "direct_steer isn't in core/ yet"]
    fn direct_steer_matches((range, wheel) in range_and_wheel(), curve in curve()) {
        assert_same(
            &old_api::direct_steer(wheel, range, curve),
            &new_api::direct_steer(wheel, range, curve),
            (wheel, range, curve),
        );
    }

    #[test]
    #[ignore = "steer_command isn't in core/ yet"]
    fn steer_command_matches(
        (range, wheel) in range_and_wheel(),
        curve in curve(),
        cabin_lock in any::<bool>(),
    ) {
        assert_same(
            &old_api::steer_command(wheel, range, curve, cabin_lock),
            &new_api::steer_command(wheel, range, curve, cabin_lock),
            (wheel, range, curve, cabin_lock),
        );
    }

    #[test]
    #[ignore = "follow_position isn't in core/ yet"]
    fn follow_position_matches(
        road_wheel in prop_oneof![
            6 => -1.2f32..1.2,
            1 => prop_oneof![Just(0.0), Just(-0.0), Just(f32::NAN)],
            1 => any_f32(),
        ],
        max_turn_deg in prop_oneof![
            6 => 10.0f32..70.0,
            1 => prop_oneof![Just(0.0), Just(-35.0), Just(f32::NAN)],
        ],
        steer_range in range(),
        cabin_lock in any::<bool>(),
    ) {
        assert_same(
            &old_api::follow_position(road_wheel, max_turn_deg, steer_range, cabin_lock),
            &new_api::follow_position(road_wheel, max_turn_deg, steer_range, cabin_lock),
            (road_wheel, max_turn_deg, steer_range, cabin_lock),
        );
    }
}

// ---------------------------------------------------------------------------------------------
// The old tests' scenarios
// ---------------------------------------------------------------------------------------------

/// The old test `cabin_input_inverts_vr_cubic_smoothly`'s angles.
#[test]
fn cabin_input_old_scenario() {
    for degrees in [
        0.0f32,
        f32::NAN,
        -162.5,
        -90.0,
        -45.0,
        -15.0,
        -5.0,
        -1.0,
        -0.5,
        0.5,
        1.0,
        5.0,
        15.0,
        45.0,
        90.0,
        162.5,
        220.0,
        -220.0,
    ] {
        assert_same(
            &old_api::cabin_input_for_angle(degrees),
            &new_api::cabin_input_for_angle(degrees),
            degrees,
        );
    }
}

/// The old tests `direct_steer_pinned_values` and `cabin_lock_matches_the_rim_one_to_one`.
#[test]
#[ignore = "direct_steer and steer_command aren't in core/ yet"]
fn steer_old_scenarios() {
    let range = 0.6;
    let eps = old_api::CENTER_EPSILON;
    for (wheel, curve) in [
        (-0.9, 1.4),
        (0.6, 1.4),
        (0.3, 1.0),
        (0.3, 1.4),
        (-0.3, 1.4),
        ((eps + 1e-4) * range, 1.9),
        (eps * range, 1.9),
    ] {
        assert_same(
            &old_api::direct_steer(wheel, range, curve),
            &new_api::direct_steer(wheel, range, curve),
            (wheel, range, curve),
        );
    }
    let (wheel, range) = (1.0 / 450.0, old_api::CABIN_LOCK_DEG / 900.0);
    assert_same(
        &old_api::steer_command(wheel, range, 1.9, true),
        &new_api::steer_command(wheel, range, 1.9, true),
        (wheel, range),
    );
}

/// The old tests `follow_position_maps_road_wheel_linearly` and
/// `follow_position_inverts_direct_steer_with_cabin_lock`.
#[test]
#[ignore = "follow_position and steer_command aren't in core/ yet"]
fn follow_old_scenarios() {
    let (range, max) = (0.6, 35.0f32);
    for fraction in [-1.0f32, -0.5, -0.25, 0.0, 0.25, 0.5, 1.0, 2.0] {
        let road_wheel = (fraction * max).to_radians();
        assert_same(
            &old_api::follow_position(road_wheel, max, range, false),
            &new_api::follow_position(road_wheel, max, range, false),
            (road_wheel, max, range, false),
        );
    }
    let range = 325.0 / 900.0;
    for n in [-1.0f32, -0.6, -0.2, 0.0, 0.3, 0.5, 0.9] {
        let road_wheel = (n * max).to_radians();
        let old_rim = old_api::follow_position(road_wheel, max, range, true);
        let new_rim = new_api::follow_position(road_wheel, max, range, true);
        assert_same(&old_rim, &new_rim, (road_wheel, max, range, true));
        assert_same(
            &old_api::steer_command(old_rim, range, 1.0, true),
            &new_api::steer_command(new_rim, range, 1.0, true),
            (old_rim, range),
        );
    }
}
