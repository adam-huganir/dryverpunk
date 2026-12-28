//! The H-shifter's gates as an axis group, against the old gearbox's settled lever.

use std::time::{Duration, Instant};

use dryverpunk_core::gearbox as old;
use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::input::{AxisGroup, Controls, MAX_SHIFTER_GATES};
use dryverpunk_input::gearbox::lever::gear_in;

mod common;
use common::{Random, gates_in};

fn moved(shifter: &AxisGroup<MAX_SHIFTER_GATES>) -> Option<Gear> {
    shifter.changed().then(|| gear_in(shifter.pressed()))
}

/// The moves over these readings, each at its time in ms.
fn moves(readings: &[(u64, Gear)]) -> Vec<(u64, Gear)> {
    let start = Instant::now();
    let mut shifter = Controls::default().shifter;
    readings
        .iter()
        .filter_map(|&(ms, gear)| {
            shifter.update(gates_in(gear), start + Duration::from_millis(ms));
            Some((ms, moved(&shifter)?))
        })
        .collect()
}

#[test]
fn matches_the_old_lever() {
    let mut random = Random::new();
    let mut now = Instant::now();
    let mut shifter = Controls::default().shifter;
    let (mut old_lever, mut old_start) = (old::Lever::default(), old::LeverStart::default());
    let mut last_position = None;
    let mut raw_position = Some(Gear::Neutral);
    let mut move_count = 0;

    for tick in 0..500_000 {
        now += Duration::from_millis(1 + random.below(20));
        if random.below(4) == 0 {
            raw_position = match random.below(10) {
                0 => None,
                1..=3 => Some(Gear::Neutral),
                4 => Some(Gear::Reverse),
                n => Some(Gear::Forward(n as u8 - 4)),
            };
        }

        let position = raw_position
            .map(|gear| old_lever.update(gear, now))
            .and_then(|gear| old_start.update(gear));
        let expected = position.filter(|_| position != last_position);
        last_position = position.or(last_position);

        shifter.update(raw_position.and_then(gates_in), now);
        assert_eq!(
            moved(&shifter),
            expected,
            "tick {tick}, lever at {raw_position:?}"
        );
        move_count += u32::from(expected.is_some());
    }
    assert!(move_count > 10_000, "{move_count} moves");
}

#[test]
fn the_resting_position_is_not_a_move() {
    let third = Gear::Forward(3);
    assert_eq!(moves(&[(0, third), (50, third), (100, third)]), []);
}

#[test]
fn a_gear_counts_once_after_its_time() {
    let second = Gear::Forward(2);
    assert_eq!(
        moves(&[
            (0, Gear::Neutral),
            (10, second),
            (49, second),
            (50, second),
            (60, second)
        ]),
        [(50, second)]
    );
}

#[test]
fn neutral_counts_once_and_at_once() {
    assert_eq!(
        moves(&[
            (0, Gear::Forward(3)),
            (10, Gear::Neutral),
            (20, Gear::Neutral)
        ]),
        [(10, Gear::Neutral)]
    );
}

#[test]
fn brushing_a_gear_twice_is_not_a_move() {
    let (third, fourth) = (Gear::Forward(3), Gear::Forward(4));
    assert_eq!(
        moves(&[
            (0, third),
            (10, fourth),
            (30, third),
            (55, fourth),
            (60, third)
        ]),
        []
    );
}

#[test]
fn the_first_gate_wins() {
    let mut shifter = Controls::default().shifter;
    let mut gates = [0; MAX_SHIFTER_GATES];
    (gates[0], gates[3]) = (1, 1);
    shifter.update(Some(gates), Instant::now());
    assert_eq!(gear_in(shifter.pressed()), Gear::Reverse);
}
