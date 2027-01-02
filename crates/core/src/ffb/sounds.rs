//! Everything the mixer plays, and how each one feels.

use std::time::Duration;

use dryverpunk_mixer::{Envelope, Leads, Signal, Track, WaveShape};

use super::types::{Category, Cue};

/// The motor's share that hits and vibrations can't take from the steering.
const STEERING_GUARANTEED: f32 = 0.4;
/// The wall at the end of the range doesn't give way to anything.
const SOFT_LOCK_GUARANTEED: f32 = 1.0;
/// Until the first frame says otherwise.
const START_ROAD_HZ: f32 = 30.0;
const START_ENGINE_HZ: f32 = 25.0;
/// How long a held vibration takes to follow a weaker strength.
const HELD_DECAY_MS: u64 = 100;
/// A tire slips on and off: this carries the vibration over the short gaps.
const SLIP_DECAY_MS: u64 = 250;
/// The strongest vibrations play in full.
pub const LEADS: Leads = Leads {
    count: 3,
    rest: 0.3,
};

/// Each is a track on the mixer. A strength of 1 is its full volume.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// The whole steering force, without the soft lock.
    Steering,
    SoftLock,
    Jolt,
    Rattle,
    CrashThump,
    LandingThump,
    BumpThump,
    ShiftKick,
    FrontBuzz,
    RearRumble,
    Wheelspin,
    Brake,
    Road,
    Engine,
    Stall,
    Crank,
}

impl Sound {
    /// In track order.
    pub const ALL: [Self; 16] = [
        Self::Steering,
        Self::SoftLock,
        Self::Jolt,
        Self::Rattle,
        Self::CrashThump,
        Self::LandingThump,
        Self::BumpThump,
        Self::ShiftKick,
        Self::FrontBuzz,
        Self::RearRumble,
        Self::Wheelspin,
        Self::Brake,
        Self::Road,
        Self::Engine,
        Self::Stall,
        Self::Crank,
    ];

    pub fn track(self) -> Track {
        use Signal::Steady;
        use WaveShape::{Saw, Sine, Square};
        let wave = |shape, hz| Signal::Wave { shape, hz };
        let (held, slip) = (HELD_DECAY_MS, SLIP_DECAY_MS);
        let (name, signal, decay_ms, volume) = match self {
            Self::Steering => ("Steering", Steady, 0, 1.0),
            Self::SoftLock => ("Soft lock", Steady, 0, 1.0),
            Self::Jolt => ("Jolt", Steady, 240, 1.0),
            Self::Rattle => ("Rattle", wave(Square, 34.0), 780, 0.68),
            Self::CrashThump => ("Crash thump", wave(Sine, 6.0), 1050, 0.34),
            Self::LandingThump => ("Landing thump", wave(Sine, 6.0), 360, 1.0),
            Self::BumpThump => ("Bump thump", wave(Sine, 6.0), 200, 0.5),
            Self::ShiftKick => ("Shift kick", wave(Sine, 12.0), 180, 0.26),
            Self::FrontBuzz => ("Front slip", wave(Saw, 55.0), slip, 0.25),
            Self::RearRumble => ("Rear slide", wave(Saw, 35.0), slip, 0.31),
            Self::Wheelspin => ("Wheelspin", wave(Square, 60.0), slip, 0.31),
            Self::Brake => ("Brake", wave(Sine, 22.0), held, 0.25),
            Self::Road => ("Road", wave(Square, START_ROAD_HZ), held, 0.38),
            Self::Engine => ("Engine", wave(Square, START_ENGINE_HZ), held, 0.1),
            Self::Stall => ("Stall", wave(Saw, 14.0), held, 0.51),
            Self::Crank => ("Starter", wave(Saw, 11.0), held, 0.25),
        };
        Track {
            name: name.to_owned(),
            signal,
            envelope: Envelope {
                decay: Duration::from_millis(decay_ms),
                ..Envelope::default()
            },
            volume,
            guaranteed: match self {
                Self::Steering => STEERING_GUARANTEED,
                Self::SoftLock => SOFT_LOCK_GUARANTEED,
                _ => 0.0,
            },
            steps_back: self.steps_back(),
        }
    }

    /// The vibrations that play on. Hits and the steering always play in full.
    pub fn steps_back(self) -> bool {
        match self {
            Self::FrontBuzz
            | Self::RearRumble
            | Self::Wheelspin
            | Self::Brake
            | Self::Road
            | Self::Engine
            | Self::Stall
            | Self::Crank => true,
            Self::Steering
            | Self::SoftLock
            | Self::Jolt
            | Self::Rattle
            | Self::CrashThump
            | Self::LandingThump
            | Self::BumpThump
            | Self::ShiftKick => false,
        }
    }

    /// Its pitch, `None` if it has none or the car sets it.
    pub fn fixed_hz(self) -> Option<f32> {
        match (self, self.track().signal) {
            (Self::Road | Self::Engine, _) | (_, Signal::Steady | Signal::Clip(_)) => None,
            (_, Signal::Wave { hz, .. }) => Some(hz),
        }
    }

    /// Its wave, `None` for a steady force.
    pub fn shape(self) -> Option<WaveShape> {
        match self.track().signal {
            Signal::Wave { shape, .. } => Some(shape),
            Signal::Steady | Signal::Clip(_) => None,
        }
    }

    /// Its `ffb.fx.*` switch. The steering's parts have their own.
    pub fn switch(self) -> Option<Category> {
        match self {
            Self::Steering => None,
            Self::SoftLock => Some(Category::SoftLock),
            Self::Jolt => Some(Category::Impact),
            Self::Rattle | Self::CrashThump | Self::LandingThump | Self::BumpThump => {
                Some(Category::Thump)
            }
            Self::ShiftKick => Some(Category::Shift),
            Self::FrontBuzz => Some(Category::FrontBuzz),
            Self::RearRumble => Some(Category::RearRumble),
            Self::Wheelspin => Some(Category::Wheelspin),
            Self::Brake => Some(Category::Brake),
            Self::Road => Some(Category::Road),
            Self::Engine => Some(Category::Engine),
            Self::Stall | Self::Crank => Some(Category::Stall),
        }
    }

    /// What the HUD and the recordings count it as, `None` for a force that doesn't vibrate.
    pub fn cue(self) -> Option<Cue> {
        match self {
            Self::Steering | Self::SoftLock | Self::Jolt => None,
            Self::Rattle | Self::CrashThump | Self::LandingThump | Self::BumpThump => {
                Some(Cue::Thump)
            }
            Self::ShiftKick => Some(Cue::Shift),
            Self::FrontBuzz => Some(Cue::FrontBuzz),
            Self::RearRumble => Some(Cue::RearRumble),
            Self::Wheelspin => Some(Cue::Wheelspin),
            Self::Brake => Some(Cue::Brake),
            Self::Road => Some(Cue::Road),
            Self::Engine => Some(Cue::Engine),
            Self::Stall => Some(Cue::Stall),
            Self::Crank => Some(Cue::Crank),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_in_track_order() {
        for (track, sound) in Sound::ALL.into_iter().enumerate() {
            assert_eq!(sound as usize, track);
        }
    }

    #[test]
    fn no_wave_is_near_the_wheels_resonance() {
        for sound in Sound::ALL {
            if let Signal::Wave { hz, .. } = sound.track().signal {
                assert!(hz <= 60.0, "{sound:?}");
            }
        }
    }
}
