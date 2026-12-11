//! The plugin's `.drvp` recording: the core [`Recorder`] (per-drive file, `frame` stream) plus
//! the streams only the plugin can fill: `phys` (the physics read from memory, a row with each
//! frame) and `device` (each device tick, recorded by the device thread while a file is
//! open).

use std::path::Path;
use std::time::Instant;

use dryverpunk_core::drvp::Handle;
use dryverpunk_core::telemetry_export::{CarMetadata, FinishedDump, Frame, Recorder};

use crate::{device, game};

/// A file's plugin-side streams.
struct Streams {
    phys: Handle,
}

#[derive(Default)]
pub struct Recording {
    recorder: Recorder,
    /// The open file's streams; `None` while no file is open.
    streams: Option<Streams>,
}

impl Recording {
    pub fn frames_taken(&self) -> u64 {
        self.recorder.frames_taken()
    }

    pub fn status_line(&self) -> Option<String> {
        self.recorder.status_line()
    }

    pub fn stop(&mut self) -> Option<FinishedDump> {
        let done = self.recorder.stop();
        self.sync();
        done
    }

    /// [`Recorder::tick`], then a `phys` row with each recorded frame.
    #[allow(clippy::too_many_arguments)]
    pub fn tick<F>(
        &mut self,
        enabled: bool,
        vehicle: usize,
        rate_hz: u16,
        frame: &Frame,
        metadata_ready: bool,
        out_dir: &Path,
        now: Instant,
        build_metadata: F,
    ) -> Option<FinishedDump>
    where
        F: FnOnce(u64) -> CarMetadata,
    {
        let taken = self.recorder.frames_taken();
        let done = self.recorder.tick(
            enabled,
            vehicle,
            rate_hz,
            frame,
            metadata_ready,
            out_dir,
            now,
            build_metadata,
        );
        if done.is_some() {
            self.streams = None;
        }
        self.sync();
        if self.recorder.frames_taken() != taken
            && let (Some(sink), Some(streams)) = (self.recorder.sink(), &self.streams)
        {
            sink.row(&streams.phys, game::wheel_phys::write);
        }
        done
    }

    /// Register the plugin's streams in a newly opened file, and attach or detach the device
    /// thread.
    fn sync(&mut self) {
        match (self.recorder.sink(), self.streams.is_some()) {
            (Some(sink), false) => {
                self.streams = Some(Streams {
                    phys: sink.register(&game::wheel_phys::schema()),
                });
                device::record::attach(Some(sink));
            }
            (None, true) => {
                self.streams = None;
                device::record::attach(None);
            }
            _ => {}
        }
    }
}
