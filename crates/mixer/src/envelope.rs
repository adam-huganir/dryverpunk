use std::time::Duration;

/// How a strength gets to where it's told to go, and how long a hit stays there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Envelope {
    /// From nothing to full.
    #[cfg_attr(feature = "serde", serde(with = "crate::seconds"))]
    pub rise: Duration,
    /// How long a hit stays at full before it lets go.
    #[cfg_attr(feature = "serde", serde(with = "crate::seconds"))]
    pub hold: Duration,
    /// Until only 5% is left.
    #[cfg_attr(feature = "serde", serde(with = "crate::seconds"))]
    pub decay: Duration,
}
