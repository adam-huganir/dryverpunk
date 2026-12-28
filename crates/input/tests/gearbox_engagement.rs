//! How far the clutch pedal engages the clutch, against the old gearbox.

use std::time::Instant;

use dryverpunk_core::gearbox as old;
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
fn engages_as_before() {
    let pedal = AxisRange::PEDAL;
    for press_point in (5..=95).map(|percent| percent as f32 / 100.0) {
        for value in (pedal.min..=pedal.max).step_by(97) {
            let (position, engagement) = engagement_at(pedal, press_point, value);
            let old_engagement = old::clutch_share(position, press_point);
            assert!(
                (engagement - old_engagement).abs() < 1e-5,
                "{engagement}, was {old_engagement}, at {position}, press point {press_point}"
            );
        }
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
