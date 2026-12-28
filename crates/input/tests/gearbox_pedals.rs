//! The pedals against the old gearbox's routing.

use dryverpunk_core::gearbox as old;
use dryverpunk_input::gearbox::pedals::GamePedals;

const PEDALS: [f32; 5] = [0.0, 0.08, 0.3, 0.6, 1.0];
/// Both sides of a stop, and of the speed that counts as one.
const SPEEDS: [f32; 13] = [
    -20.0, -1.0, -0.06, -0.05, -0.04, -0.001, 0.0, 0.001, 0.04, 0.05, 0.06, 1.0, 20.0,
];

#[test]
fn matches_the_old_routing() {
    for in_reverse in [false, true] {
        for speed in SPEEDS {
            for throttle in PEDALS {
                for brake in PEDALS {
                    let new = GamePedals::from_pedals(throttle, brake, in_reverse, speed);
                    assert_eq!(
                        (new.accelerate, new.decelerate),
                        old::route_pedals(throttle, brake, in_reverse, speed),
                        "throttle {throttle}, brake {brake}, reverse {in_reverse}, {speed} m/s"
                    );
                }
            }
        }
    }
}

#[test]
fn the_throttle_brakes_as_in_the_old_gearbox() {
    for gear_not_engaged in [false, true] {
        for in_reverse in [false, true] {
            for speed in SPEEDS {
                assert_eq!(
                    GamePedals::game_brakes_on_throttle(gear_not_engaged, in_reverse, speed),
                    old::throttle_brakes(gear_not_engaged, in_reverse, speed),
                    "gear not engaged {gear_not_engaged}, reverse {in_reverse}, {speed} m/s"
                );
            }
        }
    }
}
