//! What the bench saves: the tracks, the pads and how the rim feels.

use std::path::PathBuf;
use std::time::Duration;
use std::{fs, io};

use dryverpunk::ffb::Sound;
use dryverpunk_mixer::{Envelope, Signal, Track, seconds};
use serde::{Deserialize, Serialize};

const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/boards");
/// The board as it was when the window closed.
pub const LAST: &str = "last";
/// The mod's default master gain.
const DEFAULT_GAIN: f32 = 0.8;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Board {
    pub volume: f32,
    pub strips: Vec<Strip>,
    pub pads: Vec<Pad>,
    pub rim: Rim,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Strip {
    pub track: Track,
    pub muted: bool,
    pub solo: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pad {
    pub name: String,
    pub mode: PadMode,
    pub steps: Vec<Step>,
    /// Hits only: how often the steps play, and how long after each other.
    pub times: u32,
    #[serde(with = "seconds")]
    pub every: Duration,
    /// Again and again, until the pad is pressed again.
    pub looping: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PadMode {
    /// Plays out by itself.
    Hit,
    /// Plays while the pad is down.
    Hold,
    /// On with one press, off with the next.
    Switch,
}

/// One track, `at` after the pad is pressed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub track: usize,
    #[serde(with = "seconds")]
    pub at: Duration,
    /// Of the track's volume. Negative first pulls left.
    pub strength: f32,
}

/// The wheel's own effects, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rim {
    pub spring: f32,
    pub damper: f32,
    pub friction: f32,
}

#[derive(Debug, thiserror::Error)]
pub enum BoardError {
    #[error("{0}")]
    File(#[from] io::Error),
    #[error("not a board: {0}")]
    Format(#[from] serde_json::Error),
    #[error("a pad plays a track that isn't there")]
    MissingTrack,
    #[error("a name can only have letters, digits, spaces, - and _")]
    Name,
}

impl Board {
    /// # Errors
    /// The file is missing, unreadable or not a board.
    pub fn load(name: &str) -> Result<Self, BoardError> {
        let board: Self = serde_json::from_str(&fs::read_to_string(path(name)?)?)?;
        let mut steps = board.pads.iter().flat_map(|pad| &pad.steps);
        if steps.any(|step| step.track >= board.strips.len()) {
            return Err(BoardError::MissingTrack);
        }
        Ok(board)
    }

    /// # Errors
    /// The name can't be a file's, or writing failed.
    pub fn save(&self, name: &str) -> Result<(), BoardError> {
        let path = path(name)?;
        fs::create_dir_all(FOLDER)?;
        fs::write(path, serde_json::to_string_pretty(self)? + "\n")?;
        Ok(())
    }

    /// Takes the track out of the pads too.
    pub fn remove_strip(&mut self, removed: usize) {
        self.strips.remove(removed);
        for pad in &mut self.pads {
            pad.steps.retain(|step| step.track != removed);
            for step in &mut pad.steps {
                if step.track > removed {
                    step.track -= 1;
                }
            }
        }
    }
}

/// The saved boards, by name.
pub fn saved() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(FOLDER)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ending| ending == "json"))
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .filter(|name| name != LAST)
        .collect();
    names.sort();
    names
}

fn path(name: &str) -> Result<PathBuf, BoardError> {
    let allowed = |letter: char| letter.is_alphanumeric() || " -_".contains(letter);
    if name.trim().is_empty() || !name.chars().all(allowed) {
        return Err(BoardError::Name);
    }
    Ok(PathBuf::from(FOLDER).join(format!("{name}.json")))
}

impl Strip {
    pub fn new(name: &str, signal: Signal, decay_ms: u64, volume: f32) -> Self {
        Self {
            track: Track {
                name: name.to_owned(),
                signal,
                envelope: Envelope {
                    decay: Duration::from_millis(decay_ms),
                    ..Envelope::default()
                },
                volume,
                guaranteed: 0.0,
                steps_back: false,
            },
            muted: false,
            solo: false,
        }
    }
}

impl Pad {
    pub fn new(name: &str, mode: PadMode, steps: Vec<Step>) -> Self {
        Self {
            name: name.to_owned(),
            mode,
            steps,
            times: 1,
            every: Duration::from_millis(250),
            looping: false,
        }
    }
}

impl Step {
    pub fn new(track: usize, at_ms: u64, strength: f32) -> Self {
        Self {
            track,
            at: Duration::from_millis(at_ms),
            strength,
        }
    }
}

/// The mod's own tracks at its default gain. Pads play them as hard as they get.
impl Default for Board {
    fn default() -> Self {
        let mut strips: Vec<Strip> = Sound::ALL
            .into_iter()
            .map(|sound| Strip {
                track: sound.track(),
                muted: false,
                solo: false,
            })
            .collect();
        // Held by a pad, not by the tires.
        let steering = &mut strips[Sound::Steering as usize].track;
        steering.envelope.decay = Duration::from_millis(100);

        let step = |sound: Sound, at_ms, strength| Step::new(sound as usize, at_ms, strength);
        let crash = vec![
            step(Sound::Jolt, 0, 1.0),
            step(Sound::Rattle, 0, 1.0),
            step(Sound::CrashThump, 0, 1.0),
        ];
        let twice = Pad {
            times: 2,
            ..Pad::new("Crash twice", PadMode::Hit, crash.clone())
        };
        let one = |sound| vec![step(sound, 0, 1.0)];
        let curb = vec![
            step(Sound::BumpThump, 0, 0.5),
            step(Sound::BumpThump, 200, 0.5),
        ];
        Self {
            volume: DEFAULT_GAIN,
            strips,
            pads: vec![
                Pad::new("Crash", PadMode::Hit, crash),
                twice,
                Pad::new("Landing", PadMode::Hit, one(Sound::LandingThump)),
                Pad::new("Curb, two axles", PadMode::Hit, curb),
                Pad::new("Gear shift", PadMode::Hit, one(Sound::ShiftKick)),
                Pad::new(
                    "Steer right",
                    PadMode::Hold,
                    vec![step(Sound::Steering, 0, 0.4)],
                ),
                Pad::new("Road", PadMode::Switch, one(Sound::Road)),
                Pad::new("Rear slide", PadMode::Switch, one(Sound::RearRumble)),
                Pad::new("Engine", PadMode::Switch, one(Sound::Engine)),
            ],
            rim: Rim {
                spring: 0.2,
                damper: 0.2,
                friction: 0.0,
            },
        }
    }
}
