//! The last forces: the total on top, then each track that played.

use std::collections::VecDeque;

use eframe::egui::{
    Align2, Color32, FontId, Rect, ScrollArea, Sense, Slider, Stroke, Ui, pos2, vec2,
};

use crate::board::Board;
use crate::player::TICK;
use crate::sequencer::{HISTORY, History};

const TOTAL_HEIGHT: f32 = 74.0;
const TRACK_HEIGHT: f32 = 34.0;
const SHORTEST_MS: u128 = 100;
const START_MS: u128 = 1500;

pub struct Graph {
    history: History,
    frozen: bool,
    shown_ms: u128,
    zoom: f32,
}

impl Default for Graph {
    fn default() -> Self {
        Self {
            history: History::default(),
            frozen: false,
            shown_ms: START_MS,
            zoom: 1.0,
        }
    }
}

impl Graph {
    pub fn take(&mut self, history: &History) {
        if !self.frozen {
            self.history.clone_from(history);
        }
    }

    pub fn show(&mut self, ui: &mut Ui, board: &Board) {
        ui.horizontal(|ui| {
            ui.toggle_value(&mut self.frozen, "Freeze");
            let longest_ms = HISTORY as u128 * TICK.as_millis();
            let mut shown_ms = self.shown_ms as u64;
            ui.add(
                Slider::new(&mut shown_ms, SHORTEST_MS as u64..=longest_ms as u64)
                    .logarithmic(true)
                    .suffix(" ms"),
            );
            self.shown_ms = u128::from(shown_ms);
            ui.add(
                Slider::new(&mut self.zoom, 1.0..=10.0)
                    .suffix("x")
                    .text("zoom"),
            );
        });
        ScrollArea::vertical().show(ui, |ui| {
            let strong = ui.visuals().warn_fg_color;
            self.lane(ui, "Total", &self.history.total, TOTAL_HEIGHT, strong);
            let color = ui.visuals().hyperlink_color;
            for (strip, line) in board.strips.iter().zip(&self.history.tracks) {
                if line
                    .iter()
                    .skip(self.skipped(line))
                    .any(|&force| force != 0.0)
                {
                    self.lane(ui, &strip.track.name, line, TRACK_HEIGHT, color);
                }
            }
        });
    }

    fn lane(&self, ui: &mut Ui, name: &str, line: &VecDeque<f32>, height: f32, color: Color32) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let colors = ui.visuals();
        let (back, middle, text) = (
            colors.extreme_bg_color,
            colors.weak_text_color().gamma_multiply(0.4),
            colors.text_color(),
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 2.0, back);
        painter.hline(rect.x_range(), rect.center().y, (1.0, middle));
        painter.line(self.points(line, rect), Stroke::new(1.5, color));
        let corner = rect.left_top() + vec2(4.0, 2.0);
        painter.text(
            corner,
            Align2::LEFT_TOP,
            name,
            FontId::proportional(11.0),
            text,
        );
    }

    /// How many ticks are shown.
    fn shown(&self) -> usize {
        (self.shown_ms / TICK.as_millis()) as usize
    }

    fn skipped(&self, line: &VecDeque<f32>) -> usize {
        line.len().saturating_sub(self.shown())
    }

    fn points(&self, line: &VecDeque<f32>, rect: Rect) -> Vec<eframe::egui::Pos2> {
        let shown = self.shown();
        let skipped = self.skipped(line);
        let from_right = line.len() - skipped;
        line.iter()
            .skip(skipped)
            .enumerate()
            .map(|(i, force)| {
                let back = (from_right - i) as f32 / shown as f32;
                let up = (force * self.zoom).clamp(-1.0, 1.0);
                pos2(
                    rect.right() - back * rect.width(),
                    rect.center().y - up * (rect.height() / 2.0 - 1.0),
                )
            })
            .collect()
    }
}
