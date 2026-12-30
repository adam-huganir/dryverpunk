//! Standalone handbrake levers, by USB IDs: the axis and the travel the handbrake comes on at,
//! used while the Handbrake lever bind (`handbrake.lever`) is unset and one is attached.

/// A handbrake lever's profile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeverProfile {
    pub name: &'static str,
    pub vid: u16,
    pub pid: u16,
    /// Index in `State::axes` (X, Y, Z, Rx, Ry, Rz, slider 0, slider 1).
    pub axis: usize,
    /// The axis rises as the lever is pulled.
    pub positive: bool,
    /// Travel (0..1) past which the handbrake is on, in place of `handbrake.on_at`.
    pub on_at: f32,
}

/// PXN handbrake (`11FF:A701`): Z, from -32768 at rest to 32767 pulled all the way (measured
/// 2026-12-19). On a little under half way, where the owner wants it.
pub const PXN_HB: LeverProfile = LeverProfile {
    name: "PXN handbrake",
    vid: 0x11FF,
    pid: 0xA701,
    axis: 2,
    positive: true,
    on_at: 0.45,
};

/// The known levers.
pub const LEVERS: &[LeverProfile] = &[PXN_HB];

/// The profile of the first known lever among the attached devices' USB IDs.
pub fn lever_for(mut ids: impl Iterator<Item = (u16, u16)>) -> Option<&'static LeverProfile> {
    ids.find_map(|(vid, pid)| LEVERS.iter().find(|l| l.vid == vid && l.pid == pid))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pxn_lever_is_found_among_the_devices() {
        let devices = [(0x3434, 0xD030), (0x046D, 0xC26E), (0x11FF, 0xA701)];
        assert_eq!(lever_for(devices.into_iter()), Some(&PXN_HB));
        assert_eq!(lever_for([(0x046D, 0xC26E)].into_iter()), None);
    }
}
