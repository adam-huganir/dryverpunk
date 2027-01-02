//! Mixes force feedback like sound: each track plays a signal, and the mixer adds them up into
//! one [`Force`] for the motor.

mod envelope;
mod force;
mod mixer;
#[cfg(feature = "serde")]
pub mod seconds;
mod signal;
mod track;
mod voice;

pub use envelope::Envelope;
pub use force::Force;
pub use mixer::{Channel, Leads, Level, Mixer, TrackId};
pub use signal::{Clip, Signal, WaveShape};
pub use track::Track;
