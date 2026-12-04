//! Stub for Dryverpunk's custom UDP telemetry format (`telemetry.protocol = custom`).
//!
//! Planned to carry Cyberpunk-specific channels that Forza Data Out does not represent
//! (steering rim degrees, road-wheel angle, flat-tire mask, FFB vibration cue, stall state,
//! motorcycle flag, vehicle mass, and custom extensions such as a SimHub `.simdef` contract).
//!
//! Until a wire format is finalized, [`encode`] returns `false` so no malformed packets are
//! emitted.

use super::Sample;

/// Proposed 4-byte packet magic for a future binary custom packet (`"DRVP"`).
pub const MAGIC: [u8; 4] = *b"DRVP";
/// Proposed protocol version for the custom packet header.
pub const VERSION: u16 = 1;

/// Encode `sample` into Dryverpunk's custom UDP packet format.
///
/// Currently stubbed: leaves `out` empty and returns `false` so [`super::Exporter`] does not
/// transmit packets until the schema is defined.
pub fn encode(_sample: &Sample, _out: &mut Vec<u8>) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stub_emits_no_packet() {
        let mut buf = Vec::new();
        assert!(!encode(&Sample::default(), &mut buf));
        assert!(buf.is_empty());
    }
}
