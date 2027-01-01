//! The pads, and the steps of the chosen one.

use eframe::egui::{
    Button, ComboBox, DragValue, Key, ScrollArea, Slider, TextEdit, Ui, pos2, vec2,
};

use super::strips::milliseconds;
use crate::board::{Board, Pad, PadMode, Step};

const PAD_SIZE: [f32; 2] = [116.0, 54.0];
const PADS_PER_ROW: usize = 4;
const KEYS: [Key; 9] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
    Key::Num9,
];
/// The steps' picture: this wide at least, then as long as the last step.
const SHORTEST_TIMELINE_MS: f32 = 500.0;
const TIMELINE_HEIGHT: f32 = 34.0;

#[derive(Default)]
pub struct Pads {
    down: Vec<bool>,
    chosen: usize,
}

/// The pads that went down and up since the last frame.
#[derive(Default)]
pub struct Pressed {
    pub down: Vec<usize>,
    pub up: Vec<usize>,
}

impl Pads {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        board: &mut Board,
        playing: &[bool],
        keys_play: bool,
    ) -> Pressed {
        let mut pressed = Pressed::default();
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width((PAD_SIZE[0] + 8.0) * PADS_PER_ROW as f32);
                ScrollArea::vertical().id_salt("pads").show(ui, |ui| {
                    pressed = self.buttons(ui, &board.pads, playing, keys_play);
                    if ui.button("+ Pad").clicked() {
                        self.chosen = board.pads.len();
                        board
                            .pads
                            .push(Pad::new("New", PadMode::Hit, vec![Step::new(0, 0, 1.0)]));
                    }
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                ScrollArea::vertical().id_salt("steps").show(ui, |ui| {
                    let names: Vec<&str> = board
                        .strips
                        .iter()
                        .map(|strip| strip.track.name.as_str())
                        .collect();
                    let Some(pad) = board.pads.get_mut(self.chosen) else {
                        ui.label("Press a pad to change it.");
                        return;
                    };
                    if edit(ui, pad, &names) {
                        board.pads.remove(self.chosen);
                    }
                });
            });
        });
        pressed
    }

    fn buttons(&mut self, ui: &mut Ui, pads: &[Pad], playing: &[bool], keys_play: bool) -> Pressed {
        self.down.resize(pads.len(), false);
        let mut pressed = Pressed::default();
        for (row, pads) in pads.chunks(PADS_PER_ROW).enumerate() {
            ui.horizontal(|ui| {
                for (column, pad) in pads.iter().enumerate() {
                    let i = row * PADS_PER_ROW + column;
                    let key = KEYS.get(i);
                    let text = match key {
                        Some(key) => format!("{}\n[{}]", pad.name, key.name()),
                        None => pad.name.clone(),
                    };
                    let lit = playing.get(i).is_some_and(|&playing| playing);
                    let button =
                        ui.add_sized(PAD_SIZE, Button::new(text).selected(lit || self.down[i]));
                    let by_key =
                        keys_play && key.is_some_and(|&key| ui.input(|input| input.key_down(key)));
                    let down = by_key || button.is_pointer_button_down_on();
                    let was_down = self.down[i];
                    let within_this_frame = button.clicked() && !was_down;
                    if (down && !was_down) || within_this_frame {
                        self.chosen = i;
                        pressed.down.push(i);
                    }
                    if !down && (was_down || within_this_frame) {
                        pressed.up.push(i);
                    }
                    self.down[i] = down;
                }
            });
        }
        pressed
    }
}

/// Returns whether to remove the pad.
fn edit(ui: &mut Ui, pad: &mut Pad, tracks: &[&str]) -> bool {
    let mut remove_pad = false;
    ui.horizontal(|ui| {
        ui.add(TextEdit::singleline(&mut pad.name).desired_width(120.0));
        for (mode, name, tip) in [
            (PadMode::Hit, "Hit", "plays out by itself"),
            (PadMode::Hold, "Hold", "plays while the pad is down"),
            (PadMode::Switch, "Switch", "one press on, the next off"),
        ] {
            ui.selectable_value(&mut pad.mode, mode, name)
                .on_hover_text(tip);
        }
        remove_pad = ui.button("Remove pad").clicked();
    });
    if pad.mode == PadMode::Hit {
        ui.horizontal(|ui| {
            ui.add_enabled(
                !pad.looping,
                DragValue::new(&mut pad.times).range(1..=50).suffix(" x"),
            );
            ui.label("every");
            milliseconds(ui, &mut pad.every);
            ui.checkbox(&mut pad.looping, "loop until pressed again");
        });
    }
    timeline(ui, pad);
    let mut removed = None;
    for (i, step) in pad.steps.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                ui.label("at");
                milliseconds(ui, &mut step.at);
                ComboBox::from_id_salt("track")
                    .width(120.0)
                    .selected_text(tracks.get(step.track).copied().unwrap_or_default())
                    .show_ui(ui, |ui| {
                        for (track, name) in tracks.iter().enumerate() {
                            ui.selectable_value(&mut step.track, track, *name);
                        }
                    });
                ui.add(Slider::new(&mut step.strength, -1.0..=1.0).fixed_decimals(2))
                    .on_hover_text("of the track's volume; below 0 first pulls left");
                if ui.small_button("x").clicked() {
                    removed = Some(i);
                }
            });
        });
    }
    if let Some(step) = removed {
        pad.steps.remove(step);
    }
    if !tracks.is_empty() && ui.button("+ Step").clicked() {
        let last = pad.steps.last().copied();
        pad.steps.push(last.unwrap_or(Step::new(0, 0, 1.0)));
    }
    remove_pad
}

/// The steps over time, strength up for right and down for left.
fn timeline(ui: &mut Ui, pad: &Pad) {
    let width = ui.available_width().min(560.0);
    let size = vec2(width, TIMELINE_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, eframe::egui::Sense::hover());
    let (back, line, bar) = {
        let colors = ui.visuals();
        (
            colors.extreme_bg_color,
            colors.weak_text_color(),
            colors.selection.bg_fill,
        )
    };
    let in_ms = |step: &Step| step.at.as_secs_f32() * 1000.0;
    let last_ms = pad.steps.iter().map(in_ms).fold(0.0, f32::max);
    let shown_ms = (last_ms * 1.1).max(SHORTEST_TIMELINE_MS);
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, back);
    painter.hline(rect.x_range(), rect.center().y, (1.0, line));
    for step in &pad.steps {
        let x = rect.left() + 4.0 + (rect.width() - 8.0) * in_ms(step) / shown_ms;
        let top = rect.center().y - step.strength * (rect.height() / 2.0 - 2.0);
        painter.line_segment([pos2(x, rect.center().y), pos2(x, top)], (4.0, bar));
    }
}
