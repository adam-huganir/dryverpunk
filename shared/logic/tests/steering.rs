use dryverpunk_logic::steering::{CENTER_EPSILON, CabinWheel, DirectSteering};

fn curve(range: f32, curve: f32) -> DirectSteering {
    DirectSteering {
        range,
        curve,
        match_cabin: false,
    }
}

fn cabin(range: f32) -> DirectSteering {
    DirectSteering {
        range,
        curve: 1.9,
        match_cabin: true,
    }
}

#[test]
fn curve_pinned_values() {
    assert_eq!(curve(0.6, 1.4).steer_input(-0.9), -1.0);
    assert_eq!(curve(0.6, 1.4).steer_input(0.6), 1.0);
    assert!((curve(0.6, 1.0).steer_input(0.3) - 0.5).abs() < 1e-3);
    assert!((curve(0.6, 1.4).steer_input(0.3) - 0.6095).abs() < 1e-3);
    assert!((curve(0.6, 1.4).steer_input(-0.3) + 0.6095).abs() < 1e-3);
}

#[test]
fn curve_leaves_the_center_band_without_a_step() {
    let steering = curve(0.6, 1.9);
    let out = steering.steer_input((CENTER_EPSILON + 1e-4) * 0.6);
    assert!(out > CENTER_EPSILON && out < 0.01, "{out}");
    assert_eq!(steering.steer_input(CENTER_EPSILON * 0.6), 0.0);
}

#[test]
fn cabin_match_turns_the_cabin_wheel_with_the_rim() {
    let steering = cabin(CabinWheel::LOCK_DEG / 900.0);
    let one_deg = 1.0 / 450.0;
    let angle = CabinWheel::angle_deg(steering.steer_input(one_deg));
    assert!((angle - 1.0).abs() < 1e-3, "1° -> {angle}°");
}

#[test]
fn rim_follows_the_road_wheel_linearly() {
    let (steering, max) = (curve(0.6, 1.0), 35.0_f32);
    for fraction in [-1.0_f32, -0.5, -0.25, 0.0, 0.25, 0.5, 1.0] {
        let rim = steering.rim_for((fraction * max).to_radians(), max);
        assert!((rim - fraction * 0.6).abs() < 1e-4, "{fraction} -> {rim}");
    }
    assert!((steering.rim_for((2.0 * max).to_radians(), max) - 0.6).abs() < 1e-4);
}

#[test]
fn rim_follow_inverts_the_cabin_match() {
    let (steering, max) = (cabin(325.0 / 900.0), 35.0_f32);
    for n in [-1.0_f32, -0.6, -0.2, 0.0, 0.3, 0.5, 0.9] {
        let rim = steering.rim_for((n * max).to_radians(), max);
        let back = steering.steer_input(rim);
        assert!((back - n).abs() < 1e-3, "{n} -> rim {rim} -> {back}");
    }
}
