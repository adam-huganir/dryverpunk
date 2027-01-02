use std::time::Duration;

use crate::force::Force;
use crate::signal::Signal;
use crate::track::Track;
use crate::voice::Voice;

/// A meter's peak falls to 37% in this time.
const PEAK_FALL_TIME: Duration = Duration::from_millis(600);
/// A quieter mixer makes room as if it were this loud.
const QUIETEST: f32 = 0.01;
/// Another track takes the lead once it is this much stronger, so two don't keep swapping.
const STRONGER_TO_LEAD: f32 = 1.25;
/// A track gets 63% of the way to leading or stepping back in this time.
const STEP_TIME: Duration = Duration::from_millis(50);

/// Given out by [`Mixer::add`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackId(usize);

/// A track's strip on the board.
#[derive(Clone, Debug)]
pub struct Channel {
    pub track: Track,
    pub muted: bool,
    /// While any channel is solo, only those play.
    pub solo: bool,
    level: Level,
    leads: bool,
    /// Of its volume, while it leads or steps back. `None` while it is silent.
    share: Option<f32>,
}

/// Which of the tracks that step back ([`Track::steps_back`]) play in full.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leads {
    /// The strongest ones.
    pub count: usize,
    /// The share of their volume the others keep.
    pub rest: f32,
}

/// What a channel's meter shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub force: Force,
    /// How strongly it plays, wherever its waves are.
    pub strength: f32,
    /// The strongest lately, falling back slowly.
    pub peak: f32,
    /// The share kept after making room for newer forces, 0 to 1.
    pub kept: f32,
}

#[derive(Debug)]
pub struct Mixer {
    /// Of the sum, before it's held to what the motor has.
    pub volume: f32,
    pub leads: Leads,
    channels: Vec<Channel>,
    /// In the order they make room: held ones by track, then hits, oldest first.
    voices: Vec<Voice>,
    master: Level,
}

impl Mixer {
    pub fn add(&mut self, track: Track) -> TrackId {
        self.channels.push(Channel {
            track,
            muted: false,
            solo: false,
            level: Level::default(),
            leads: false,
            share: None,
        });
        TrackId(self.channels.len() - 1)
    }

    /// Start a force that plays out by itself.
    pub fn hit(&mut self, track: TrackId, force: Force) {
        if force != Force::ZERO && force.0.is_finite() {
            let envelope = &self.channels[track.0].track.envelope;
            self.voices.push(Voice::hit(track, force, envelope));
        }
    }

    /// Play `force` until told otherwise. Zero releases it.
    pub fn hold(&mut self, track: TrackId, force: Force) {
        let force = if force.0.is_finite() {
            force
        } else {
            Force::ZERO
        };
        let held = self
            .voices
            .iter_mut()
            .find(|voice| voice.track == track && voice.is_held());
        match held {
            Some(voice) => voice.go_to(force),
            None if force != Force::ZERO => self.voices.push(Voice::held(track, force)),
            None => {}
        }
    }

    /// Change a wave's pitch without starting it over.
    pub fn set_hz(&mut self, track: TrackId, new_hz: f32) {
        if let Signal::Wave { hz, .. } = &mut self.channels[track.0].track.signal {
            *hz = new_hz;
        }
    }

    /// What is left of a track's hits, or still rising, before its volume.
    pub fn hits_left(&self, track: TrackId) -> Force {
        self.voices
            .iter()
            .filter(|voice| voice.track == track && voice.is_hit())
            .map(Voice::still_to_come)
            .sum()
    }

    /// Silence at once, without decaying.
    pub fn stop(&mut self) {
        self.voices.clear();
    }

    pub fn is_silent(&self) -> bool {
        self.voices.is_empty()
    }

    /// The force for the motor, never past full.
    pub fn tick(&mut self, dt: Duration) -> Force {
        for voice in &mut self.voices {
            voice.follow(&self.channels[voice.track.0].track.envelope, dt);
        }
        self.voices.retain(|voice| !voice.is_over());
        self.choose_leads(dt);
        self.make_room();

        let mut forces = vec![Force::ZERO; self.channels.len()];
        for voice in &mut self.voices {
            let channel = &self.channels[voice.track.0];
            forces[voice.track.0] +=
                voice.play(&channel.track.signal, dt) * (channel.volume() * voice.kept);
        }
        let any_solo = self.any_solo();
        for (channel, force) in self.channels.iter_mut().zip(&mut forces) {
            if !channel.is_heard(any_solo) || !force.0.is_finite() {
                *force = Force::ZERO;
            }
            channel.level.show(*force, dt);
        }
        let sum = forces.into_iter().sum::<Force>() * self.volume;
        let force = if sum.0.is_finite() {
            Force(sum.0.clamp(-1.0, 1.0))
        } else {
            Force::ZERO
        };
        self.master.show(force, dt);
        force
    }

    pub fn channels(&self) -> &[Channel] {
        &self.channels
    }

    pub fn channel_mut(&mut self, track: TrackId) -> &mut Channel {
        &mut self.channels[track.0]
    }

    pub fn master(&self) -> Level {
        self.master
    }

    fn any_solo(&self) -> bool {
        self.channels.iter().any(|channel| channel.solo)
    }

    fn choose_leads(&mut self, dt: Duration) {
        let any_solo = self.any_solo();
        let mut strength = vec![0.0; self.channels.len()];
        for voice in &self.voices {
            let channel = &self.channels[voice.track.0];
            if channel.track.steps_back && channel.is_heard(any_solo) {
                strength[voice.track.0] += voice.strength().strength() * channel.track.volume.abs();
            }
        }
        let rank = |track: usize| match self.channels[track].leads {
            true => strength[track] * STRONGER_TO_LEAD,
            false => strength[track],
        };
        let mut strongest: Vec<usize> = (0..strength.len())
            .filter(|&track| strength[track] > 0.0)
            .collect();
        strongest.sort_by(|&a, &b| rank(b).total_cmp(&rank(a)));
        strongest.truncate(self.leads.count);

        let step = 1.0 - (-dt.as_secs_f32() / STEP_TIME.as_secs_f32()).exp();
        for (track, channel) in self.channels.iter_mut().enumerate() {
            channel.leads = strongest.contains(&track);
            channel.share = (strength[track] > 0.0).then(|| {
                let goal = if channel.leads { 1.0 } else { self.leads.rest };
                let now = channel.share.unwrap_or(goal);
                now + (goal - now) * step
            });
        }
    }

    /// Turns voices down so that together they fit the motor, down to their track's guaranteed
    /// share. Held ones make room first, then the oldest hits.
    fn make_room(&mut self) {
        self.voices.sort_by_key(|voice| match voice.is_hit() {
            true => (true, 0),
            false => (false, voice.track.0),
        });
        // Before the mixer's volume.
        let motor = 1.0 / self.volume.max(QUIETEST);
        let any_solo = self.any_solo();
        let wanted_by = |voice: &Voice| {
            let channel = &self.channels[voice.track.0];
            let heard = channel.is_heard(any_solo) && channel.track.volume.is_finite();
            if heard {
                voice.strength().strength() * channel.volume().abs()
            } else {
                0.0
            }
        };
        let mut wanted = vec![0.0; self.channels.len()];
        for voice in &self.voices {
            wanted[voice.track.0] += wanted_by(voice);
        }
        let mut reserved: Vec<f32> = self
            .channels
            .iter()
            .zip(&wanted)
            .map(|(channel, wanted)| {
                (channel.track.guaranteed.clamp(0.0, 1.0) * motor).min(*wanted)
            })
            .collect();
        let promised: f32 = reserved.iter().sum();
        if promised > motor {
            for share in &mut reserved {
                *share *= motor / promised;
            }
        }
        let mut free = (motor - reserved.iter().sum::<f32>()).max(0.0);

        let mut given = vec![0.0; self.channels.len()];
        for voice in self.voices.iter_mut().rev() {
            let wants = wanted_by(voice);
            let own = wants.min(reserved[voice.track.0]);
            let shared = (wants - own).min(free);
            reserved[voice.track.0] -= own;
            free -= shared;
            given[voice.track.0] += own + shared;
            voice.kept = if wants > 0.0 {
                (own + shared) / wants
            } else {
                1.0
            };
        }
        for (channel, (given, wanted)) in self.channels.iter_mut().zip(given.iter().zip(&wanted)) {
            channel.level.strength = *given;
            channel.level.kept = if *wanted > 0.0 { given / wanted } else { 1.0 };
        }
    }
}

impl Default for Mixer {
    fn default() -> Self {
        Self {
            volume: 1.0,
            leads: Leads::ALL,
            channels: Vec::new(),
            voices: Vec::new(),
            master: Level::default(),
        }
    }
}

impl Leads {
    pub const ALL: Self = Self {
        count: usize::MAX,
        rest: 1.0,
    };
}

impl Channel {
    pub fn level(&self) -> Level {
        self.level
    }

    fn volume(&self) -> f32 {
        self.track.volume * self.share.unwrap_or(1.0)
    }

    fn is_heard(&self, any_solo: bool) -> bool {
        !self.muted && (self.solo || !any_solo)
    }
}

impl Level {
    fn show(&mut self, force: Force, dt: Duration) {
        let fallen = self.peak * (-dt.as_secs_f32() / PEAK_FALL_TIME.as_secs_f32()).exp();
        self.force = force;
        self.peak = fallen.max(force.strength());
    }
}

impl Default for Level {
    fn default() -> Self {
        Self {
            force: Force::ZERO,
            strength: 0.0,
            peak: 0.0,
            kept: 1.0,
        }
    }
}
