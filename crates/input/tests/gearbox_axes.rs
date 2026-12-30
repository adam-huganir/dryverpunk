//! Axes that know what changed this tick: buttons, pedals, hand levers and wheels.

use std::time::{Duration, Instant};

use dryverpunk_input::gearbox::input::{Axis, AxisConfig, AxisRange, Controls, RawControls};

/// Pressed, just pressed and just released on each tick.
fn ticks<const N: usize>(mut axis: Axis, values: [i32; N]) -> [(bool, bool, bool); N] {
    let now = Instant::now();
    values.map(|value| {
        axis.update(value, now);
        // Asking doesn't use the change up.
        assert_eq!(axis.just_pressed(), axis.just_pressed());
        (axis.pressed(), axis.just_pressed(), axis.just_released())
    })
}

#[test]
fn a_press_and_a_release_last_one_tick() {
    assert_eq!(
        ticks(Axis::default(), [0, 1, 1, 0, 0]),
        [
            (false, false, false),
            (true, true, false),
            (true, false, false),
            (false, false, true),
            (false, false, false),
        ]
    );
}

#[test]
fn pressed_on_the_first_tick_is_a_press() {
    assert_eq!(
        ticks(Axis::default(), [1, 1]),
        [(true, true, false), (true, false, false)]
    );
}

#[test]
fn a_pedal_is_pressed_over_a_tenth_of_its_travel() {
    let pedal = Controls::default().throttle;
    assert_eq!(
        ticks(
            pedal,
            [0.0, 0.1, 0.11, 1.0, 0.1].map(|at| AxisRange::PEDAL.value_at(at))
        )
        .map(|(pressed, ..)| pressed),
        [false, false, true, true, false]
    );
}

#[test]
fn the_release_margin_keeps_it_pressed() {
    let axis = Axis::new(AxisConfig {
        range: AxisRange { min: 0, max: 100 },
        press_point: 0.5,
        release_margin: 0.1,
    });
    assert_eq!(
        ticks(axis, [45, 55, 45, 35, 45]).map(|(pressed, ..)| pressed),
        [false, true, true, false, false]
    );
}

#[test]
fn the_position_is_a_share_of_the_travel() {
    let now = Instant::now();
    let position = |min, max, value| {
        let mut axis = Axis::new(AxisConfig {
            range: AxisRange { min, max },
            ..AxisConfig::default()
        });
        axis.update(value, now);
        (axis.position(), axis.pressed())
    };
    // A pedal.
    assert_eq!(position(0, 200, 0), (0.0, false));
    assert_eq!(position(0, 200, 100), (0.5, false));
    assert_eq!(position(0, 200, 101), (0.505, true));
    assert_eq!(position(0, 200, 250), (1.0, true));
    assert_eq!(position(0, 200, -5), (0.0, false));
    // A wheel, whose ends differ as DirectInput's do.
    assert_eq!(position(-500, 400, 80), (0.2, false));
    assert_eq!(position(-500, 400, -400), (-0.8, true));
    assert_eq!(position(-500, 400, -600), (-1.0, true));
}

#[test]
fn every_reading_has_its_own_position() {
    let pedal = AxisRange::PEDAL;
    let positions: Vec<f32> = (pedal.min..=pedal.max)
        .map(|value| pedal.position_of(value))
        .collect();
    assert_eq!(positions.len(), 65536);
    assert!(positions.is_sorted_by(|a, b| a < b));
    assert_eq!((positions[0], positions[65535]), (0.0, 1.0));
}

#[test]
fn the_handbrake_is_a_button_or_a_lever() {
    let braking = |range: AxisRange, handbrake| {
        let mut controls = Controls::default();
        controls.handbrake.config.range = range;
        let raw = RawControls {
            handbrake,
            ..RawControls::default()
        };
        controls.update(&raw, Instant::now());
        controls.braking()
    };
    assert_eq!(
        [0, 1].map(|value| braking(AxisRange::BUTTON, value)),
        [false, true]
    );
    let lever = AxisRange::PEDAL;
    assert_eq!(
        [0.0, 0.29, 0.31, 1.0].map(|position| braking(lever, lever.value_at(position))),
        [false, false, true, true]
    );
}

#[test]
fn a_low_press_point_can_still_be_released() {
    let axis = Axis::new(AxisConfig {
        range: AxisRange { min: 0, max: 100 },
        press_point: 0.05,
        release_margin: 0.08,
    });
    assert_eq!(
        ticks(axis, [6, 4, 0]).map(|(pressed, ..)| pressed),
        [true, true, false]
    );
}

#[test]
fn a_press_counts_for_a_while_after_it() {
    let start = Instant::now();
    let after = |ms| start + Duration::from_millis(ms);
    let mut axis = Axis::default();
    let mut pressed_within_400_ms = |value, ms| {
        axis.update(value, after(ms));
        axis.pressed_within(Duration::from_millis(400), after(ms))
    };
    assert!(!pressed_within_400_ms(0, 0), "never pressed");
    assert!(pressed_within_400_ms(1, 10));
    assert!(pressed_within_400_ms(1, 1000));
    assert!(pressed_within_400_ms(0, 1400));
    assert!(!pressed_within_400_ms(0, 1401));
}

/// Whether it stays pressed as the travel falls from all the way to each position.
fn stays_pressed<const N: usize>(mut axis: Axis, positions: [f32; N]) -> [bool; N] {
    axis.config.range = AxisRange::PEDAL;
    let now = Instant::now();
    positions.map(|position| {
        axis.update(AxisRange::PEDAL.max, now);
        axis.update(AxisRange::PEDAL.value_at(position), now);
        axis.pressed()
    })
}

#[test]
fn the_clutch_and_the_handbrake_stay_pressed_a_little_below_their_press_point() {
    let controls = Controls::default();
    assert_eq!(
        stays_pressed(controls.clutch, [0.425, 0.415]),
        [true, false]
    );
    assert_eq!(
        stays_pressed(controls.handbrake, [0.205, 0.195]),
        [true, false]
    );
    // Half of a low press point at most.
    let mut clutch = controls.clutch;
    clutch.config.press_point = 0.1;
    assert_eq!(stays_pressed(clutch, [0.052, 0.048]), [true, false]);
}
