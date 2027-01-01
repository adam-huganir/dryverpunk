//! The pedals as the game's inputs.

use dryverpunk_input::gearbox::pedals::GamePedals;

#[test]
fn the_pedals_swap_with_the_gear_and_the_way_the_car_rolls() {
    // In reverse, speed, throttle, brake: accelerate, decelerate.
    for (in_reverse, speed_m_s, throttle, brake, expected) in [
        (false, 5.0, 0.5, 0.3, (0.5, 0.3)),
        (true, -5.0, 0.6, 0.2, (0.2, 0.6)),
        // Rolling the other way, the brake still slows the car.
        (false, -1.0, 0.0, 0.8, (0.8, 0.0)),
        (true, 1.0, 0.0, 0.8, (0.0, 0.8)),
        // Both on the same input: the stronger one.
        (false, -1.0, 0.5, 0.8, (0.8, 0.0)),
        (true, 1.0, 0.6, 0.2, (0.0, 0.6)),
        // Stopped, the brake would drive it off.
        (false, 0.048, 0.0, 0.9, (0.0, 0.0)),
        (true, -0.048, 0.0, 0.9, (0.0, 0.0)),
        (false, 0.0, 0.7, 0.9, (0.7, 0.0)),
        (true, 0.0, 0.7, 0.9, (0.0, 0.7)),
        (false, 0.052, 0.0, 0.9, (0.0, 0.9)),
        (true, -0.052, 0.0, 0.9, (0.9, 0.0)),
        // Suspension rebound against the gear must not flip the brake into throttle.
        (false, -0.052, 0.0, 0.9, (0.0, 0.0)),
        (false, -0.2, 0.0, 1.0, (0.0, 0.0)),
        (false, -0.39, 0.0, 0.9, (0.0, 0.0)),
        (false, -0.41, 0.0, 0.9, (0.9, 0.0)),
        (true, 0.052, 0.0, 0.9, (0.0, 0.0)),
        (true, 0.2, 0.0, 1.0, (0.0, 0.0)),
        (true, 0.39, 0.0, 0.9, (0.0, 0.0)),
        (true, 0.41, 0.0, 0.9, (0.0, 0.9)),
    ] {
        let pedals = GamePedals::from_pedals(throttle, brake, in_reverse, speed_m_s);
        assert_eq!(
            (pedals.accelerate, pedals.decelerate),
            expected,
            "in reverse {in_reverse}, {speed_m_s} m/s, throttle {throttle}, brake {brake}"
        );
    }
}

#[test]
fn the_game_brakes_on_the_throttle_rolling_against_a_gear_that_is_out() {
    for (gear_not_engaged, in_reverse, speed_m_s, brakes) in [
        (true, false, -3.5, true),
        (true, true, 3.5, true),
        // Held on a slope, barely moving.
        (true, false, -0.02, true),
        (true, false, 3.5, false),
        (true, true, -3.5, false),
        (true, false, 0.0, false),
        (true, true, 0.0, false),
        (false, false, -3.5, false),
        (false, true, 3.5, false),
    ] {
        assert_eq!(
            GamePedals::game_brakes_on_throttle(gear_not_engaged, in_reverse, speed_m_s),
            brakes,
            "gear out {gear_not_engaged}, in reverse {in_reverse}, {speed_m_s} m/s"
        );
    }
}
