use std::time::Duration;

use dryverpunk_bench::board::{Board, Pad, PadMode, Step, Strip};
use dryverpunk_bench::sequencer::Sequencer;
use dryverpunk_mixer::Signal;

const DT: Duration = Duration::from_millis(1);

/// Two steady tracks that stop at once, and these pads.
fn board(pads: Vec<Pad>) -> Board {
    Board {
        strips: vec![
            Strip::new("first", Signal::Steady, 0, 0.5),
            Strip::new("second", Signal::Steady, 0, 0.25),
        ],
        pads,
        volume: 1.0,
        ..Board::default()
    }
}

/// When there was a force, in ticks.
fn played(sequencer: &mut Sequencer, ms: usize) -> Vec<(usize, f32)> {
    (0..ms)
        .map(|tick| (tick, sequencer.tick(DT).0))
        .filter(|(_, force)| *force != 0.0)
        .collect()
}

#[test]
fn steps_play_at_their_time_whatever_their_order() {
    let steps = vec![Step::new(1, 30, -1.0), Step::new(0, 0, 1.0)];
    let mut sequencer = Sequencer::new(board(vec![Pad::new("", PadMode::Hit, steps)]));
    sequencer.press(0);
    assert_eq!(played(&mut sequencer, 100), [(0, 0.5), (30, -0.25)]);
    assert!(!sequencer.is_playing(0));
}

#[test]
fn a_pad_repeats_and_a_loop_ends_with_the_next_press() {
    let mut pad = Pad {
        times: 3,
        every: Duration::from_millis(20),
        ..Pad::new("", PadMode::Hit, vec![Step::new(0, 0, 1.0)])
    };
    let ticks = |played: Vec<(usize, f32)>| played.into_iter().map(|(t, _)| t).collect::<Vec<_>>();
    let mut sequencer = Sequencer::new(board(vec![pad.clone()]));
    sequencer.press(0);
    assert_eq!(ticks(played(&mut sequencer, 100)), [0, 20, 40]);
    pad.looping = true;
    sequencer.set_board(board(vec![pad]));
    sequencer.press(0);
    assert_eq!(played(&mut sequencer, 200).len(), 10);
    sequencer.press(0);
    assert!(played(&mut sequencer, 100).is_empty());
}

#[test]
fn hold_ends_on_release_and_switch_on_the_next_press() {
    let pad = |mode| Pad::new("", mode, vec![Step::new(0, 0, 1.0)]);
    let pads = vec![pad(PadMode::Hold), pad(PadMode::Switch)];
    let mut sequencer = Sequencer::new(board(pads));
    sequencer.press(0);
    assert_eq!(played(&mut sequencer, 50).len(), 50);
    sequencer.press(1);
    sequencer.release(0);
    assert_eq!(played(&mut sequencer, 50).len(), 50);
    sequencer.release(1);
    assert_eq!(played(&mut sequencer, 50).len(), 50);
    sequencer.press(1);
    assert!(played(&mut sequencer, 50).is_empty());
}

#[test]
fn changes_apply_to_what_is_held() {
    let pad = |strength| {
        let steps = vec![Step::new(0, 0, strength)];
        board(vec![Pad::new("", PadMode::Switch, steps)])
    };
    let mut sequencer = Sequencer::new(pad(1.0));
    sequencer.press(0);
    sequencer.tick(DT);
    sequencer.set_board(pad(-0.5));
    assert_eq!(sequencer.tick(DT).0, -0.25);
    let mut without_steps = pad(1.0);
    without_steps.pads[0].steps.clear();
    sequencer.set_board(without_steps);
    assert!(played(&mut sequencer, 20).is_empty());
}

#[test]
fn a_pad_without_steps_ends() {
    let pad = Pad {
        looping: true,
        ..Pad::new("", PadMode::Hit, Vec::new())
    };
    let mut sequencer = Sequencer::new(board(vec![pad]));
    sequencer.press(0);
    assert!(played(&mut sequencer, 50).is_empty());
}

#[test]
fn removing_a_track_takes_its_steps_along() {
    let steps = vec![Step::new(0, 0, 1.0), Step::new(1, 0, 1.0)];
    let mut board = board(vec![Pad::new("", PadMode::Hit, steps)]);
    board.remove_strip(0);
    assert_eq!(board.pads[0].steps, [Step::new(0, 0, 1.0)]);
}

#[test]
fn the_default_board_survives_a_file() {
    let board = Board::default();
    let text = serde_json::to_string(&board).unwrap();
    assert_eq!(serde_json::from_str::<Board>(&text).unwrap(), board);
}
