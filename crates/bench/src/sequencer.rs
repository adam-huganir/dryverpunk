//! Plays the pads' steps on the mixer.

use std::collections::VecDeque;
use std::time::Duration;

use dryverpunk::ffb::LEADS;
use dryverpunk_mixer::{Force, Level, Mixer, TrackId};

use crate::board::{Board, Pad, PadMode, Step};

/// Ticks the graph can look back.
pub const HISTORY: usize = 2500;
/// The shortest time between two rounds of a pad.
const SHORTEST_ROUND: Duration = Duration::from_millis(10);

pub struct Sequencer {
    board: Board,
    mixer: Mixer,
    tracks: Vec<TrackId>,
    runs: Vec<Run>,
    history: History,
}

/// The forces of the last ticks, oldest first.
#[derive(Clone, Debug, Default)]
pub struct History {
    pub tracks: Vec<VecDeque<f32>>,
    pub total: VecDeque<f32>,
}

/// A pad that is playing.
struct Run {
    pad: usize,
    /// This round's, earliest first.
    steps: Vec<Step>,
    next_step: usize,
    round: u32,
    /// Since this round began.
    elapsed: Duration,
}

impl Sequencer {
    pub fn new(board: Board) -> Self {
        let mut mixer = Mixer::default();
        let tracks = board
            .strips
            .iter()
            .map(|strip| mixer.add(strip.track.clone()))
            .collect();
        let history = History {
            tracks: vec![VecDeque::new(); board.strips.len()],
            total: VecDeque::new(),
        };
        let mut sequencer = Self {
            board,
            mixer,
            tracks,
            runs: Vec::new(),
            history,
        };
        sequencer.send_board();
        sequencer
    }

    /// Changes apply to what is playing. Adding or removing a track or pad stops it all.
    pub fn set_board(&mut self, board: Board) {
        let same_rows = board.strips.len() == self.board.strips.len()
            && board.pads.len() == self.board.pads.len();
        if !same_rows {
            *self = Self::new(board);
            return;
        }
        let held_before = self.held_tracks();
        self.board = board;
        self.send_board();
        // A step or mode changed under a pad that is down.
        let held_now = self.held_tracks();
        for (track, _) in held_before {
            if held_now.iter().all(|(now, _)| *now != track) {
                self.mixer.hold(self.tracks[track], Force::ZERO);
            }
        }
        for (track, force) in held_now {
            self.mixer.hold(self.tracks[track], force);
        }
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn press(&mut self, pad: usize) {
        let Some(pressed) = self.board.pads.get(pad) else {
            return;
        };
        let stops = match pressed.mode {
            PadMode::Hit => pressed.looping,
            PadMode::Hold | PadMode::Switch => true,
        };
        if stops && self.is_playing(pad) {
            self.end(pad);
        } else {
            self.runs.push(Run::new(pad, pressed));
        }
    }

    pub fn release(&mut self, pad: usize) {
        let held = self.board.pads.get(pad).map(|pad| pad.mode) == Some(PadMode::Hold);
        if held {
            self.end(pad);
        }
    }

    pub fn is_playing(&self, pad: usize) -> bool {
        self.runs.iter().any(|run| run.pad == pad)
    }

    /// One track by itself, at its full volume.
    pub fn hit_track(&mut self, track: usize) {
        if let Some(track) = self.tracks.get(track) {
            self.mixer.hit(*track, Force(1.0));
        }
    }

    /// Silence at once.
    pub fn stop(&mut self) {
        self.runs.clear();
        self.mixer.stop();
    }

    pub fn is_silent(&self) -> bool {
        self.mixer.is_silent()
    }

    pub fn tick(&mut self, dt: Duration) -> Force {
        for run in &mut self.runs {
            let pad = &self.board.pads[run.pad];
            for step in run.due(pad) {
                let (track, force) = (self.tracks[step.track], Force(step.strength));
                match pad.mode {
                    PadMode::Hit => self.mixer.hit(track, force),
                    PadMode::Hold | PadMode::Switch => self.mixer.hold(track, force),
                }
            }
            run.elapsed += dt;
        }
        self.runs
            .retain(|run| !run.is_over(&self.board.pads[run.pad]));
        let force = self.mixer.tick(dt);
        self.history.add(&self.mixer, force);
        force
    }

    pub fn levels(&self) -> Vec<Level> {
        self.mixer.channels().iter().map(|c| c.level()).collect()
    }

    pub fn master(&self) -> Level {
        self.mixer.master()
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    fn send_board(&mut self) {
        self.mixer.volume = self.board.volume;
        self.mixer.leads = LEADS;
        for (id, strip) in self.tracks.iter().zip(&self.board.strips) {
            let channel = self.mixer.channel_mut(*id);
            channel.track.clone_from(&strip.track);
            (channel.muted, channel.solo) = (strip.muted, strip.solo);
        }
    }

    fn end(&mut self, pad: usize) {
        for step in &self.board.pads[pad].steps {
            self.mixer.hold(self.tracks[step.track], Force::ZERO);
        }
        self.runs.retain(|run| run.pad != pad);
        // Another pad may still hold the same track.
        for (track, force) in self.held_tracks() {
            self.mixer.hold(self.tracks[track], force);
        }
    }

    /// The tracks that pads hold now, with the force of each.
    fn held_tracks(&self) -> Vec<(usize, Force)> {
        self.runs
            .iter()
            .map(|run| (run, &self.board.pads[run.pad]))
            .filter(|(_, pad)| pad.mode != PadMode::Hit)
            .flat_map(|(run, pad)| pad.steps.iter().filter(|step| step.at < run.elapsed))
            .map(|step| (step.track, Force(step.strength)))
            .collect()
    }
}

impl Run {
    fn new(pad: usize, pressed: &Pad) -> Self {
        Self {
            pad,
            steps: in_order(pressed),
            next_step: 0,
            round: 0,
            elapsed: Duration::ZERO,
        }
    }

    /// The steps to play now.
    fn due(&mut self, pad: &Pad) -> Vec<Step> {
        let another = pad.mode == PadMode::Hit && (pad.looping || self.round + 1 < pad.times);
        let every = pad.every.max(SHORTEST_ROUND);
        let mut due = self.take_due();
        if self.next_step == self.steps.len() && another && self.elapsed >= every {
            *self = Self {
                round: self.round.saturating_add(1),
                elapsed: self.elapsed - every,
                ..Self::new(self.pad, pad)
            };
            due.extend(self.take_due());
        }
        due
    }

    fn take_due(&mut self) -> Vec<Step> {
        let due: Vec<Step> = self.steps[self.next_step..]
            .iter()
            .take_while(|step| step.at <= self.elapsed)
            .copied()
            .collect();
        self.next_step += due.len();
        due
    }

    fn is_over(&self, pad: &Pad) -> bool {
        pad.mode == PadMode::Hit
            && self.next_step == self.steps.len()
            && !pad.looping
            && self.round + 1 >= pad.times
    }
}

fn in_order(pad: &Pad) -> Vec<Step> {
    let mut steps = pad.steps.clone();
    steps.sort_by_key(|step| step.at);
    steps
}

impl History {
    fn add(&mut self, mixer: &Mixer, total: Force) {
        let add = |line: &mut VecDeque<f32>, force: Force| {
            if line.len() == HISTORY {
                line.pop_front();
            }
            line.push_back(force.0);
        };
        for (line, channel) in self.tracks.iter_mut().zip(mixer.channels()) {
            add(line, channel.level().force);
        }
        add(&mut self.total, total);
    }
}
