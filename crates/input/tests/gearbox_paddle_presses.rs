//! One step per paddle press.

use std::time::Instant;

use dryverpunk_input::gearbox::input::{Controls, RawControls};
use dryverpunk_input::gearbox::shifter::Step;

const NONE: (bool, bool) = (false, false);
const UP: (bool, bool) = (true, false);
const DOWN: (bool, bool) = (false, true);
const BOTH: (bool, bool) = (true, true);

/// The step on each tick, from the paddles held and whether a menu is open.
fn steps<const N: usize>(ticks: [((bool, bool), bool); N]) -> [Option<Step>; N] {
    let mut controls = Controls::default();
    let now = Instant::now();
    ticks.map(|((paddle_up, paddle_down), menu_open)| {
        let raw = RawControls {
            paddle_up: i32::from(paddle_up),
            paddle_down: i32::from(paddle_down),
            ..RawControls::default()
        };
        controls.update(&raw, now);
        controls.shift_step(menu_open)
    })
}

fn driving<const N: usize>(paddles: [(bool, bool); N]) -> [Option<Step>; N] {
    steps(paddles.map(|held| (held, false)))
}

#[test]
fn a_held_paddle_steps_once() {
    assert_eq!(
        driving([UP, UP, UP, NONE, UP]),
        [Some(Step::Up), None, None, None, Some(Step::Up)]
    );
    assert_eq!(
        driving([DOWN, DOWN, NONE, DOWN]),
        [Some(Step::Down), None, None, Some(Step::Down)]
    );
}

#[test]
fn one_paddle_steps_while_the_other_is_held() {
    assert_eq!(
        driving([UP, BOTH, UP, BOTH]),
        [Some(Step::Up), Some(Step::Down), None, Some(Step::Down)]
    );
    assert_eq!(
        driving([DOWN, BOTH, DOWN]),
        [Some(Step::Down), Some(Step::Up), None]
    );
}

#[test]
fn up_wins_when_both_are_pressed_at_once() {
    assert_eq!(
        driving([BOTH, BOTH, DOWN, NONE]),
        [Some(Step::Up), None, None, None]
    );
}

#[test]
fn a_press_in_a_menu_doesnt_step_after_it_closes() {
    assert_eq!(
        steps([
            (UP, true),
            (UP, true),
            (UP, false),
            (NONE, false),
            (UP, false)
        ]),
        [None, None, None, None, Some(Step::Up)]
    );
}

#[test]
fn a_paddle_let_go_in_a_menu_steps_again_after_it() {
    assert_eq!(
        steps([(DOWN, false), (NONE, true), (DOWN, false)]),
        [Some(Step::Down), None, Some(Step::Down)]
    );
}
