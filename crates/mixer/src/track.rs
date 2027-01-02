use crate::envelope::Envelope;
use crate::signal::Signal;

/// One sound, and everything there is to tune about it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Track {
    pub name: String,
    pub signal: Signal,
    pub envelope: Envelope,
    pub volume: f32,
    /// The share of the motor no other track can take.
    pub guaranteed: f32,
    /// Turned down while a stronger one of these leads ([`Leads`](crate::Leads)).
    #[cfg_attr(feature = "serde", serde(default))]
    pub steps_back: bool,
}
