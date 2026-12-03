//! The device trace (debug tools on): the last [`TRACE_SECONDS`] of device ticks are kept in
//! memory, and when the rim turns faster than [`TRACE_TRIGGER`] deg/s with the gate open, the
//! trace is saved [`TRACE_AFTER`] later to `device-trace-<unix time>.csv` in the CET mod folder
//! (at most once per [`TRACE_GAP`]). The telemetry CSV only samples once per game frame; this
//! shows every force the thread sent.

use std::collections::VecDeque;
use std::io::Write;
use std::thread;
use std::time::{Duration, Instant};

use dryverpunk_core::ffb::{Gate, Shaped};
use red4ext_rs::PluginOps;
use red4ext_rs::log::{error, info};

use super::Frame;
use crate::Dryverpunk;

/// How much is kept, the rim speed that saves it (deg/s), how long after that it's saved, and
/// the least time between two saves.
const TRACE_SECONDS: u32 = 8;
const TRACE_TRIGGER: f32 = 500.0;
const TRACE_AFTER: Duration = Duration::from_secs(2);
const TRACE_GAP: Duration = Duration::from_secs(30);

/// One device tick, for the trace.
struct Sample {
    t: f32,
    rim: f32,
    rim_speed: f32,
    force: f32,
    requested: f32,
    centering: f32,
    speed_damper: f32,
    align_fade: f32,
    spring: f32,
    damper: f32,
    friction: f32,
    vibration: f32,
    gate: Gate,
    focused: bool,
    frame_age_ms: f32,
}

/// Save `samples` (oldest first) as a CSV, on its own thread so the device ticks go on.
fn save(samples: Vec<Sample>, trigger: f32) {
    thread::spawn(move || {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let path = crate::paths::out_dir().join(format!("device-trace-{stamp}.csv"));
        let write = || -> std::io::Result<()> {
            let mut f = std::io::BufWriter::new(std::fs::File::create(&path)?);
            writeln!(
                f,
                "t,rim deg,rim speed,force,requested,centering,speed damper,align fade,spring,damper,friction,vibration,gate,focused,frame age ms"
            )?;
            for s in &samples {
                writeln!(
                    f,
                    "{:.4},{:.3},{:.1},{:.4},{:.4},{:.4},{:.4},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},{:.1}",
                    s.t,
                    s.rim,
                    s.rim_speed,
                    s.force,
                    s.requested,
                    s.centering,
                    s.speed_damper,
                    s.align_fade,
                    s.spring,
                    s.damper,
                    s.friction,
                    s.vibration,
                    s.gate as i32,
                    u8::from(s.focused),
                    s.frame_age_ms
                )?;
            }
            f.flush()
        };
        let env = Dryverpunk::env();
        match write() {
            Ok(()) => info!(
                env,
                "device trace saved ({} ticks, rim at {trigger:.0} deg/s): {}",
                samples.len(),
                path.display()
            ),
            Err(e) => error!(env, "device trace not saved: {e}"),
        }
    });
}

/// The device ticks kept, and when to save them.
pub struct Trace {
    samples: VecDeque<Sample>,
    started: Instant,
    /// A pending save: when, and the rim speed that triggered it.
    save_at: Option<(Instant, f32)>,
    last_save: Option<Instant>,
}

impl Trace {
    pub fn new() -> Self {
        Trace {
            samples: VecDeque::new(),
            started: Instant::now(),
            save_at: None,
            last_save: None,
        }
    }

    /// Keep this device tick, with the debug tools on (`f.debug`; off, the trace is dropped),
    /// and plan a save if the rim turns fast with the gate open. `hz` is the device rate.
    pub fn record(
        &mut self,
        now: Instant,
        f: &Frame,
        position: Option<f32>,
        shaped: &Shaped,
        focused: bool,
        hz: u32,
    ) {
        if !f.debug {
            self.samples.clear();
            return;
        }
        self.samples.push_back(Sample {
            t: now.duration_since(self.started).as_secs_f32(),
            rim: position.map_or(f32::NAN, |p| p * f.target.rotation_deg / 2.0),
            rim_speed: shaped.rim_speed,
            force: shaped.force,
            requested: f.target.requested,
            centering: shaped.centering,
            speed_damper: shaped.speed_damper,
            align_fade: shaped.align_fade,
            spring: shaped.spring,
            damper: shaped.damper,
            friction: shaped.friction,
            vibration: shaped.vibration,
            gate: shaped.gate,
            focused,
            frame_age_ms: now.saturating_duration_since(f.target.at).as_secs_f32() * 1000.0,
        });
        while self.samples.len() > (TRACE_SECONDS * hz) as usize {
            self.samples.pop_front();
        }
        let quiet = self.last_save.is_none_or(|t| now - t >= TRACE_GAP);
        if self.save_at.is_none()
            && quiet
            && shaped.gate == Gate::Open
            && shaped.rim_speed.abs() > TRACE_TRIGGER
        {
            self.save_at = Some((now + TRACE_AFTER, shaped.rim_speed));
        }
    }

    /// Save the trace if a planned save is due.
    pub fn save_if_due(&mut self, now: Instant) {
        if let Some((at, trigger)) = self.save_at
            && now >= at
        {
            save(self.samples.drain(..).collect(), trigger);
            (self.save_at, self.last_save) = (None, Some(now));
        }
    }
}
