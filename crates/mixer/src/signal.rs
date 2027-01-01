use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::Duration;

/// The pattern a track plays, -1 to 1.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Signal {
    /// A constant push.
    Steady,
    Wave {
        shape: WaveShape,
        hz: f32,
    },
    #[cfg_attr(feature = "serde", serde(skip))]
    Clip(Clip),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum WaveShape {
    Sine,
    Saw,
    Square,
}

/// A recorded pattern.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub samples: Arc<[f32]>,
    pub sample_time: Duration,
}

impl WaveShape {
    /// `phase` is how far through the wave it is, 0 to 1. Each first goes up.
    pub(crate) fn at(self, phase: f32) -> f32 {
        match self {
            Self::Sine => (TAU * phase).sin(),
            Self::Saw => 2.0 * (phase + 0.5).fract() - 1.0,
            Self::Square if phase < 0.5 => 1.0,
            Self::Square => -1.0,
        }
    }
}

impl Clip {
    /// `None` once it is over.
    pub(crate) fn at(&self, elapsed: Duration) -> Option<f32> {
        let sample = elapsed.as_secs_f32() / self.sample_time.as_secs_f32();
        self.samples.get(sample as usize).copied()
    }
}
