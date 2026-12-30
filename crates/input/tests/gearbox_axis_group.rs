//! The H-shifter's gates as an axis group.

use std::time::{Duration, Instant};

use dryverpunk_core::input::Gear;
use dryverpunk_input::gearbox::input::{AxisGroup, Controls, MAX_SHIFTER_GATES};
use dryverpunk_input::gearbox::lever::gear_in;

mod common;
use common::gates_in;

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
fn a_gate_next_to_the_last_one_counts_after_its_time() {
    let (third, fourth) = (Gear::Forward(3), Gear::Forward(4));
    assert_eq!(
        moves(&[(0, third), (10, fourth), (49, fourth), (50, fourth)]),
        [(50, fourth)]
    );
}

#[test]
fn without_a_reading_it_stays_as_it_was() {
    let now = Instant::now();
    let mut shifter = Controls::default().shifter;
    shifter.update(None, now);
    assert_eq!(moved(&shifter), None);
    // The first reading isn't a move, whenever it comes.
    shifter.update(gates_in(Gear::Forward(3)), now);
    assert_eq!(moved(&shifter), None);
    shifter.update(None, now);
    assert_eq!(moved(&shifter), None);
    assert_eq!(gear_in(shifter.pressed()), Gear::Forward(3));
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
