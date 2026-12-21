//! The plugin's `.drvp` recording: a [`Recording`] per drive, filled with the core's `frame`
//! stream and the streams only the plugin can fill: `phys` (the physics read from memory, a
//! row with each frame), `ffb_model` (the FFB model's inputs, with each frame), `device` (each
//! device tick, recorded by the device thread while a file is open), `cet` (the CET mod's
//! values) and the `log`, `setting` and `marker` events (through `natives::recording`).

use std::time::Instant;

use dryverpunk_core::telemetry_export::{CarMetadata, Frame, Model};
use dryverpunk_record::drvp::{Handle, Sink};
use dryverpunk_record::recording::{Finished, Recording, Tick};

use crate::settings::Settings;
use crate::{device, game, natives, paths};

/// The open file's streams.
struct Streams {
    frame: Handle,
    phys: Handle,
    model: Handle,
    /// The settings last seen while this file was open (its metadata has those at its start).
    settings: Option<Settings>,
}

impl Streams {
    fn register(sink: &Sink) -> Self {
        Streams {
            frame: sink.register_stream::<Frame>(),
            phys: sink.register(&game::wheel_phys::schema()),
            model: sink.register_stream::<Model>(),
            settings: None,
        }
    }
}

pub struct Recorder {
    recording: Recording,
    streams: Option<Streams>,
}

impl Default for Recorder {
    fn default() -> Self {
        Self {
            recording: Recording::new(paths::out_dir(), "telemetry"),
            streams: None,
        }
    }
}

impl Recorder {
    pub fn frames_taken(&self) -> u64 {
        self.recording.rows_taken()
    }

    pub fn status_line(&self) -> Option<String> {
        self.recording.status_line()
    }

    pub fn stop(&mut self) -> Option<Finished> {
        let done = self.recording.stop();
        if done.is_some() {
            attach(&mut self.streams, None);
        }
        done
    }

    /// One tick of the drive's recording: a `frame`, `phys` and `ffb_model` row when one is due
    /// (`model` builds the last), and the metadata once (`build_metadata` gets the start time).
    #[allow(clippy::too_many_arguments)]
    pub fn tick<M, F>(
        &mut self,
        enabled: bool,
        vehicle: usize,
        rate_hz: u16,
        frame: &Frame,
        metadata_ready: bool,
        now: Instant,
        model: M,
        build_metadata: F,
    ) -> Option<Finished>
    where
        M: FnOnce() -> Model,
        F: FnOnce(u64) -> CarMetadata,
    {
        let rate_hz = rate_hz.clamp(1, 240);
        let step = self.recording.tick(Tick {
            enabled,
            drive: vehicle,
            rate_hz,
            active: frame.active,
            meta_ready: metadata_ready,
            now,
        });
        let (closed, opened, row, meta) = (step.closed, step.opened, step.row, step.meta);
        if opened.is_some() || closed.is_some() {
            attach(&mut self.streams, opened);
        }
        if let (Some(sink), Some(streams)) = (row, &self.streams) {
            sink.write(&streams.frame, frame);
            sink.row(&streams.phys, game::wheel_phys::write);
            sink.write(&streams.model, &model());
        }
        if let Some(sink) = meta {
            let unix = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            sink.meta(&CarMetadata {
                rate_hz,
                ..build_metadata(unix)
            });
        }
        closed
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
}

/// Point the streams, the device thread and the CET natives at `sink`'s file, or at none.
fn attach(streams: &mut Option<Streams>, sink: Option<&Sink>) {
    *streams = sink.map(Streams::register);
    device::record::attach(sink);
    natives::recording::set_open(sink);
}
