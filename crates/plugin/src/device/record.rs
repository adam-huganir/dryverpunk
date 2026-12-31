//! The `device` stream of a `.drvp` recording: one row per device tick (250–1000 per
//! second) while a recording is open, so forces between game frames (a soft-lock hit, the
//! slew limit) show up. The game-frame tick attaches the open file ([`attach`]).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use dryverpunk_core::ffb::{Cue, CueLevels, Gate, Shaped, Waveform};
use dryverpunk_record::drvp::{Handle, Sink, Stream, Ty, enumeration, q16, qs16};

use super::Frame;

fn gate() -> Ty {
    enumeration(&Gate::NAMES)
}

fn cue() -> Ty {
    enumeration(&Cue::NAMES)
}

dryverpunk_record::drvp_stream! {
    /// One device tick: the rim and what was sent to the wheel.
    pub struct Device: "device" {
        /// Rim angle, right positive (NaN without a reading).
        rim_deg: f32 = Ty::F32, "deg";
        rim_speed: f32 = Ty::F32, "deg/s";
        /// The steering force, without the vibrations.
        force: f32 = qs16(1.0), "";
        /// The force sent: `force` and the vibrations.
        sent: f32 = qs16(1.0), "";
        /// The game frame's requested force.
        requested: f32 = qs16(1.0), "";
        /// Whether the effects passed full scale before the gain.
        clipped: bool = Ty::Bool, "";
        /// The force without its clamps to full scale.
        unclipped: f32 = Ty::F32, "";
        soft_lock: f32 = qs16(1.0), "";
        /// High-speed centering pull.
        centering: f32 = qs16(1.0), "";
        /// High-speed damper drag.
        speed_damper: f32 = qs16(1.0), "";
        /// Aligning torque fade.
        align_fade: f32 = q16(0.0, 1.0), "";
        /// Impact jolt part of the force.
        impact: f32 = qs16(1.0), "";
        spring: f32 = q16(0.0, 1.0), "";
        damper: f32 = q16(0.0, 1.0), "";
        friction: f32 = q16(0.0, 1.0), "";
        vibration: f32 = q16(0.0, 1.0), "";
        vibration_hz: f32 = Ty::F32, "Hz";
        cue: u8 = cue(), "";
        /// The wave the vibration plays.
        waveform: u8 = enumeration(&Waveform::NAMES), "";
        /// Every vibration cue's level from the game frame in use, and the same before its
        /// `ffb.fx.*` switch: each game frame's values, even those the `frame` stream skips.
        level: [f32; 11] = q16(0.0, 1.0), "", CueLevels::NAMES;
        raw: [f32; 11] = q16(0.0, 1.0), "", CueLevels::NAMES;
        fade: f32 = q16(0.0, 1.0), "";
        gate: u8 = gate(), "";
        /// The game window (or the VR session) has focus.
        focused: bool = Ty::Bool, "";
        /// Age of the game frame's target.
        frame_age_ms: f32 = Ty::F32, "ms";
        /// Time since the last device tick started (NaN on the first).
        tick_gap_ms: f32 = Ty::F32, "ms";
        /// How long reading the wheel and sending the effects took.
        poll_ms: f32 = Ty::F32, "ms";
        write_ms: f32 = Ty::F32, "ms";
        /// Reading the wheel or sending the effects failed this tick.
        failed: bool = Ty::Bool, "";
    }
}

static SINK: Mutex<Option<(Sink, Handle)>> = Mutex::new(None);

/// Record device ticks to `sink`'s file from now on, or stop (`None`).
pub fn attach(sink: Option<&Sink>) {
    let attached = sink.map(|s| (s.clone(), s.register(&Device::schema())));
    *SINK.lock().unwrap_or_else(|e| e.into_inner()) = attached;
}

/// How a device tick went.
pub struct Timing {
    /// Since the last tick started.
    pub gap: Option<Duration>,
    pub poll: Duration,
    pub write: Duration,
    /// Reading the wheel or sending the effects failed.
    pub failed: bool,
}

/// Record this device tick, if a file is attached.
pub fn record(
    now: Instant,
    f: &Frame,
    position: Option<f32>,
    shaped: &Shaped,
    focused: bool,
    timing: Timing,
) {
    let ms = |d: Duration| d.as_secs_f32() * 1000.0;
    let guard = SINK.lock().unwrap_or_else(|e| e.into_inner());
    let Some((sink, handle)) = guard.as_ref() else {
        return;
    };
    let row = Device {
        rim_deg: position.map_or(f32::NAN, |p| p * f.target.rotation_deg / 2.0),
        rim_speed: shaped.rim_speed,
        force: shaped.force,
        sent: shaped.sent,
        requested: f.target.requested,
        clipped: shaped.clipped,
        unclipped: shaped.unclipped,
        soft_lock: shaped.soft_lock,
        centering: shaped.centering,
        speed_damper: shaped.speed_damper,
        align_fade: shaped.align_fade,
        impact: shaped.impact,
        spring: shaped.spring,
        damper: shaped.damper,
        friction: shaped.friction,
        vibration: shaped.vibration,
        vibration_hz: shaped.vibration_hz,
        cue: shaped.cue as u8,
        waveform: shaped.waveform as u8,
        level: f.cue_levels.to_array(),
        raw: f.cue_raw.to_array(),
        fade: shaped.fade,
        gate: shaped.gate as u8,
        focused,
        frame_age_ms: ms(now.saturating_duration_since(f.target.at)),
        tick_gap_ms: timing.gap.map_or(f32::NAN, ms),
        poll_ms: ms(timing.poll),
        write_ms: ms(timing.write),
        failed: timing.failed,
    };
    sink.write(handle, &row);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_schema_is_compact() {
        let s = Device::schema();
        assert_eq!(s.name, "device");
        // Rows are compressed on disk, and the cue levels change only with each game frame;
        // this only catches a runaway channel.
        assert!(s.row_len() <= 128, "{} bytes", s.row_len());
    }
}
