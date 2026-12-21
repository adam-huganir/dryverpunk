//! The plugin's `.drvp` recording: the core [`Recorder`] (per-drive file, `frame` stream) plus
//! the streams only the plugin can fill: `phys` (the physics read from memory, a row with each
//! frame), `ffb_model` (the FFB model's inputs, with each frame), `device` (each device tick, recorded by the device thread while a file is open),
//! `cet` (the CET mod's values) and the `log`, `setting` and `marker` events (through
//! `natives::recording`).

use std::path::Path;
use std::time::Instant;

use dryverpunk_core::telemetry_export::{CarMetadata, FinishedDump, Frame, Model, Recorder};
use dryverpunk_record::drvp::Handle;

use crate::settings::Settings;
use crate::{device, game, natives};

/// The open file's plugin-side streams.
struct Streams {
    file: u32,
    phys: Handle,
    model: Handle,
    /// The settings last seen while this file was open (its metadata has those at its start).
    settings: Option<Settings>,
}

#[derive(Default)]
pub struct Recording {
    recorder: Recorder,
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

    /// [`Recorder::tick`], then a `phys` and an `ffb_model` row with each recorded frame
    /// (`model` builds the latter).
    #[allow(clippy::too_many_arguments)]
    pub fn tick<M, F>(
        &mut self,
        enabled: bool,
        vehicle: usize,
        rate_hz: u16,
        frame: &Frame,
        metadata_ready: bool,
        out_dir: &Path,
        now: Instant,
        model: M,
        build_metadata: F,
    ) -> Option<FinishedDump>
    where
        M: FnOnce() -> Model,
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
        self.sync();
        if self.recorder.frames_taken() != taken
            && let (Some(sink), Some(streams)) = (self.recorder.sink(), &self.streams)
        {
            sink.row(&streams.phys, game::wheel_phys::write);
            sink.write(&streams.model, &model());
        }
        done
    }

    /// Record each setting that changed since the last call as a `setting` event.
    pub fn settings(&mut self, settings: &Settings) {
        let Some(streams) = &mut self.streams else {
            return;
        };
        if let Some(prev) = &streams.settings
            && prev != settings
        {
            let before = prev.sanitized_entries();
            for ((key, value), (_, old)) in settings.sanitized_entries().iter().zip(&before) {
                if value != old {
                    natives::recording::setting_event(key, value);
                }
            }
        }
        if streams.settings.as_ref() != Some(settings) {
            streams.settings = Some(settings.clone());
        }
    }

    /// When the open file changed (opened, closed or replaced): register the plugin's streams
    /// in the new one, and point the device thread and the CET natives at it (or at nothing).
    fn sync(&mut self) {
        let file = self.recorder.file_id();
        if file == self.streams.as_ref().map(|s| s.file) {
            return;
        }
        let sink = self.recorder.sink();
        self.streams = file.zip(sink).map(|(file, sink)| Streams {
            file,
            phys: sink.register(&game::wheel_phys::schema()),
            model: sink.register_stream::<Model>(),
            settings: None,
        });
        device::record::attach(sink);
        natives::recording::set_open(file.zip(sink));
    }
}
