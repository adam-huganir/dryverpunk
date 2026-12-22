//! How the overlay groups the force parts and the vibration cues, and their colours. Viewers learn
//! four force colours and five vibration colours; the model has more parts than that.

use crate::recording::{Cue, Forces, Frame};

pub struct ForceGroup {
    pub name: &'static str,
    pub color: &'static str,
    pub sum: fn(&Forces) -> f32,
}

pub const FORCE_GROUPS: [ForceGroup; 4] = [
    ForceGroup {
        name: "Tires",
        color: "#4cc3ff",
        sum: |f| f.aligning + f.counter_steer + f.pull + f.wobble + f.heave + f.torque_steer,
    },
    ForceGroup {
        name: "Centering",
        color: "#c9d1e0",
        sum: |f| f.centering + f.speed_damper,
    },
    ForceGroup {
        name: "Soft lock",
        color: "#ff4d5e",
        sum: |f| f.soft_lock,
    },
    ForceGroup {
        name: "Impact",
        color: "#ff9f1c",
        sum: |f| f.impact,
    },
];

pub struct VibGroup {
    pub name: &'static str,
    pub color: &'static str,
    pub cues: &'static [Cue],
}

pub const VIB_GROUPS: [VibGroup; 5] = [
    VibGroup {
        name: "Road",
        color: "#3ddc97",
        cues: &[Cue::Road],
    },
    VibGroup {
        name: "Slip",
        color: "#ff5ccd",
        cues: &[
            Cue::FrontSlip,
            Cue::RearSlide,
            Cue::Wheelspin,
            Cue::Brake,
            Cue::Lockup,
        ],
    },
    VibGroup {
        name: "Thump",
        color: "#ffb86b",
        cues: &[Cue::Thump, Cue::Grind],
    },
    VibGroup {
        name: "Engine",
        color: "#a48bff",
        cues: &[Cue::Engine, Cue::Limiter, Cue::Stall, Cue::Crank],
    },
    VibGroup {
        name: "Shift",
        color: "#ffe14d",
        cues: &[Cue::Shift],
    },
];

/// A vibration group at one frame: summed strengths, and the frequency of its strongest cue.
#[derive(Clone, Copy)]
pub struct VibLevel {
    pub requested: f32,
    pub played: f32,
    pub hz: f32,
}

/// A group is drawn as playing above this strength.
pub const PLAYING: f32 = 0.02;

impl VibGroup {
    pub fn level(&self, f: &Frame) -> VibLevel {
        let mut out = VibLevel {
            requested: 0.0,
            played: 0.0,
            hz: 0.0,
        };
        let mut strongest = -1.0;
        for &cue in self.cues {
            let v = f.vibrations.get(cue);
            out.requested += v.requested;
            out.played += v.played;
            let strength = v.played.max(v.requested * 0.01);
            if strength > strongest {
                strongest = strength;
                out.hz = v.hz;
            }
        }
        out
    }
}
