//! How far the clutch pedal engages the clutch.

use std::time::Instant;

use dryverpunk_input::gearbox::clutch::{ClutchConfig, engagement};
use dryverpunk_input::gearbox::input::{Axis, AxisConfig, AxisRange};

fn engagement_at(range: AxisRange, press_point: f32, value: i32) -> (f32, f32) {
    let mut pedal = Axis::new(AxisConfig {
        range,
        press_point,
        ..AxisConfig::default()
    });
    pedal.update(value, Instant::now());
    (
        pedal.position(),
        engagement(&pedal, &ClutchConfig::default()),
    )
}

#[test]
fn it_slips_around_the_press_point() {
    for (press_point, pedal, expected) in [
        (0.5, 0.71, 0.0),
        (0.5, 0.6, 0.25),
        (0.5, 0.5, 0.5),
        (0.5, 0.4, 0.75),
        (0.5, 0.29, 1.0),
        // Less travel near an end.
        (0.1, 0.2, 0.0),
        (0.1, 0.145, 0.25),
        (0.1, 0.1, 0.5),
        (0.1, 0.009, 1.0),
        (0.005, 0.01, 0.25),
        (0.9, 0.9, 0.5),
        (0.9, 0.8, 1.0),
    ] {
        let value = AxisRange::PEDAL.value_at(pedal);
        let (_, engagement) = engagement_at(AxisRange::PEDAL, press_point, value);
        assert!(
            (engagement - expected).abs() < 1e-3,
            "{engagement} at {pedal}, press point {press_point}"
        );
    }
}

#[test]
fn the_ends_open_and_close_it_all_the_way() {
    for range in [AxisRange::PEDAL, AxisRange::BUTTON] {
        for press_point in [0.05, 0.1, 0.5, 0.9, 0.95] {
            let released = engagement_at(range, press_point, 0).1;
            let pressed = engagement_at(range, press_point, range.max).1;
            assert_eq!((released, pressed), (1.0, 0.0), "press point {press_point}");
        }
    }
}
