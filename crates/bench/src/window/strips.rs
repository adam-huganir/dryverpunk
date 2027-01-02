//! The mixing board: a strip per track and the master.

use std::time::Duration;

use dryverpunk_mixer::{Level, Signal, WaveShape};
use eframe::egui::{ComboBox, DragValue, Grid, ScrollArea, Slider, TextEdit, Ui};

use super::meter;
use crate::board::{Board, Pad, PadMode, Step, Strip};

const FADER_HEIGHT: f32 = 130.0;
const STRIP_WIDTH: f32 = 126.0;
const NEW_HZ: f32 = 20.0;

/// Returns the tracks to hit.
pub fn show(ui: &mut Ui, board: &mut Board, levels: &[Level], master: Level) -> Vec<usize> {
    let mut hits = Vec::new();
    let mut removed = None;
    ScrollArea::horizontal().show(ui, |ui| {
        ui.horizontal_top(|ui| {
            for (track, strip) in board.strips.iter_mut().enumerate() {
                let level = levels.get(track).copied().unwrap_or_default();
                ui.push_id(track, |ui| {
                    ui.group(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(STRIP_WIDTH);
                            show_strip(ui, strip, level);
                            ui.horizontal(|ui| {
                                if ui.button("Hit").clicked() {
                                    hits.push(track);
                                }
                                if ui.button("+ Pad").clicked() {
                                    let steps = vec![Step::new(track, 0, 1.0)];
                                    let name = &strip.track.name;
                                    board.pads.push(Pad::new(name, PadMode::Hit, steps));
                                }
                                if ui.small_button("x").on_hover_text("remove").clicked() {
                                    removed = Some(track);
                                }
                            });
                        });
                    });
                });
            }
            ui.group(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(STRIP_WIDTH / 2.0);
                    ui.strong("Master");
                    fader(ui, &mut board.volume, 2.0, master);
                    if ui.button("+ Track").clicked() {
                        let signal = Signal::Wave {
                            shape: WaveShape::Sine,
                            hz: NEW_HZ,
                        };
                        board.strips.push(Strip::new("New", signal, 500, 0.2));
                    }
                });
            });
        });
    });
    if let Some(track) = removed {
        board.remove_strip(track);
    }
    hits
}

fn show_strip(ui: &mut Ui, strip: &mut Strip, level: Level) {
    let track = &mut strip.track;
    ui.add(TextEdit::singleline(&mut track.name).desired_width(STRIP_WIDTH - 8.0));
    signal(ui, &mut track.signal);
    Grid::new("values").num_columns(2).show(ui, |ui| {
        let envelope = &mut track.envelope;
        for (name, time, tip) in [
            ("rise", &mut envelope.rise, "from nothing to full"),
            (
                "hold",
                &mut envelope.hold,
                "how long a hit stays at full (pads that hold ignore it)",
            ),
            ("decay", &mut envelope.decay, "until 5% is left"),
        ] {
            ui.label(name).on_hover_text(tip);
            milliseconds(ui, time);
            ui.end_row();
        }
        ui.label("reserve").on_hover_text(
            "the share of the motor no other track can take, even when newer ones need room",
        );
        ui.add(
            DragValue::new(&mut track.guaranteed)
                .range(0.0..=1.0)
                .speed(0.01),
        );
        ui.end_row();
    });
    fader(ui, &mut track.volume, 1.0, level);
    ui.horizontal(|ui| {
        ui.toggle_value(&mut strip.muted, "Mute");
        ui.toggle_value(&mut strip.solo, "Solo");
    });
}

fn fader(ui: &mut Ui, volume: &mut f32, most: f32, level: Level) {
    ui.horizontal(|ui| {
        meter(ui, level, FADER_HEIGHT);
        ui.spacing_mut().slider_width = FADER_HEIGHT - 8.0;
        ui.add(Slider::new(volume, 0.0..=most).vertical().fixed_decimals(2));
    });
}

fn signal(ui: &mut Ui, signal: &mut Signal) {
    let (mut shape, mut hz) = match signal {
        Signal::Wave { shape, hz } => (Some(*shape), *hz),
        Signal::Steady | Signal::Clip(_) => (None, NEW_HZ),
    };
    let before = (shape, hz);
    ui.horizontal(|ui| {
        ComboBox::from_id_salt("signal")
            .width(62.0)
            .selected_text(name_of(shape))
            .show_ui(ui, |ui| {
                for choice in [
                    None,
                    Some(WaveShape::Sine),
                    Some(WaveShape::Saw),
                    Some(WaveShape::Square),
                ] {
                    ui.selectable_value(&mut shape, choice, name_of(choice));
                }
            });
        if shape.is_some() {
            ui.add(
                DragValue::new(&mut hz)
                    .range(0.5..=150.0)
                    .speed(0.1)
                    .max_decimals(1)
                    .suffix(" Hz"),
            );
        }
    });
    if (shape, hz) != before {
        *signal = shape.map_or(Signal::Steady, |shape| Signal::Wave { shape, hz });
    }
}

fn name_of(shape: Option<WaveShape>) -> &'static str {
    match shape {
        None => "Steady",
        Some(WaveShape::Sine) => "Sine",
        Some(WaveShape::Saw) => "Saw",
        Some(WaveShape::Square) => "Square",
    }
}

pub fn milliseconds(ui: &mut Ui, time: &mut Duration) {
    let mut ms = time.as_millis() as u64;
    let field = DragValue::new(&mut ms).range(0..=10_000).speed(5.0);
    if ui.add(field.suffix(" ms")).changed() {
        *time = Duration::from_millis(ms);
    }
}
