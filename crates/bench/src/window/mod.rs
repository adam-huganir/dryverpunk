//! The bench's window.

mod graph;
mod pads;
mod strips;

use std::error::Error;
use std::time::Instant;

use dryverpunk_mixer::Level;
use eframe::egui::{CentralPanel, ComboBox, Key, Panel, Slider, TextEdit, Ui, vec2};
use eframe::{CreationContext, NativeOptions, egui};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use self::graph::Graph;
use self::pads::Pads;
use crate::board::{self, Board};
use crate::player::{Player, WheelStatus};

const TITLE: &str = "Dryverpunk bench";
const SIZE: [f32; 2] = [1480.0, 980.0];
const PADS_HEIGHT: f32 = 230.0;
const STRIPS_HEIGHT: f32 = 366.0;
/// Each start of the bench begins with this.
const START_WHEEL_STRENGTH: f32 = 0.5;

/// # Errors
/// The window can't be made.
pub fn run() -> eframe::Result {
    let options = NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(SIZE),
        ..NativeOptions::default()
    };
    eframe::run_native(
        TITLE,
        options,
        Box::new(|context| Ok(Box::new(Window::new(context)?))),
    )
}

struct Window {
    board: Board,
    player: Option<Player>,
    name: String,
    message: String,
    pads: Pads,
    graph: Graph,
}

impl Window {
    fn new(context: &CreationContext<'_>) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let RawWindowHandle::Win32(window) = context.window_handle()?.as_raw() else {
            return Err("not a Windows window".into());
        };
        let board = Board::load(board::LAST).unwrap_or_default();
        let player = Player::start(board.clone(), window.hwnd.get(), START_WHEEL_STRENGTH);
        Ok(Self {
            board,
            player: Some(player),
            name: String::from("my board"),
            message: String::new(),
            pads: Pads::default(),
            graph: Graph::default(),
        })
    }

    fn files(&mut self, ui: &mut Ui) {
        ui.add(TextEdit::singleline(&mut self.name).desired_width(110.0));
        if ui.button("Save").clicked() {
            self.message = match self.board.save(&self.name) {
                Ok(()) => format!("saved \"{}\"", self.name),
                Err(error) => error.to_string(),
            };
        }
        let mut chosen = None;
        ComboBox::from_id_salt("load")
            .selected_text("Load")
            .show_ui(ui, |ui| {
                for name in board::saved() {
                    if ui.selectable_label(false, &name).clicked() {
                        chosen = Some(name);
                    }
                }
                if ui.selectable_label(false, "(the mod's effects)").clicked() {
                    self.board = Board::default();
                    self.message = String::from("loaded the mod's effects");
                }
            });
        if let Some(name) = chosen {
            match Board::load(&name) {
                Ok(board) => {
                    self.board = board;
                    self.message = format!("loaded \"{name}\"");
                    self.name = name;
                }
                Err(error) => self.message = error.to_string(),
            }
        }
        ui.label(&self.message);
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let Some(player) = self.player.take() else {
            return;
        };
        let typing = ui.ctx().text_edit_focused();
        let stop_key = !typing && ui.input_mut(|i| i.consume_key(Default::default(), Key::Space));

        let (levels, master, playing, mut wheel_on, mut wheel_strength, status);
        {
            let mut shared = player.shared();
            shared.window_drawn = Instant::now();
            let sequencer = &shared.sequencer;
            levels = sequencer.levels();
            master = sequencer.master();
            playing = (0..self.board.pads.len())
                .map(|pad| sequencer.is_playing(pad))
                .collect::<Vec<_>>();
            self.graph.take(sequencer.history());
            (wheel_on, wheel_strength) = (shared.wheel_on, shared.wheel_strength);
            status = shared.status.clone();
        }
        let wheel_was_on = wheel_on;
        let mut stop = stop_key;
        let mut hits = Vec::new();

        Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                stop |= ui.button("STOP (space)").clicked();
                ui.separator();
                let name = if wheel_on { "Wheel on" } else { "Wheel off" };
                ui.toggle_value(&mut wheel_on, name);
                ui.add(Slider::new(&mut wheel_strength, 0.0..=1.0).text("wheel strength"));
                ui.label(match &status {
                    WheelStatus::Off => "",
                    WheelStatus::On { name } => name,
                    WheelStatus::Stopped { reason } => reason,
                });
                ui.separator();
                self.files(ui);
            });
            ui.horizontal(|ui| {
                ui.label("The wheel's own:");
                let rim = &mut self.board.rim;
                for (name, value) in [
                    ("spring", &mut rim.spring),
                    ("damper", &mut rim.damper),
                    ("friction", &mut rim.friction),
                ] {
                    ui.add(Slider::new(value, 0.0..=1.0).text(name));
                }
            });
        });
        let pressed = Panel::bottom("pads")
            .exact_size(PADS_HEIGHT)
            .show(ui, |ui| {
                self.pads.show(ui, &mut self.board, &playing, !typing)
            })
            .inner;
        Panel::bottom("strips")
            .exact_size(STRIPS_HEIGHT)
            .show(ui, |ui| {
                hits = strips::show(ui, &mut self.board, &levels, master);
            });
        CentralPanel::default().show(ui, |ui| self.graph.show(ui, &self.board));

        {
            let mut shared = player.shared();
            if *shared.sequencer.board() != self.board {
                shared.sequencer.set_board(self.board.clone());
            }
            // Unless the wheel stopped by itself meanwhile.
            if wheel_on != wheel_was_on {
                shared.wheel_on = wheel_on;
                shared.status = WheelStatus::Off;
            }
            shared.wheel_strength = wheel_strength;
            for pad in pressed.down {
                shared.sequencer.press(pad);
            }
            for pad in pressed.up {
                shared.sequencer.release(pad);
            }
            for track in hits {
                shared.sequencer.hit_track(track);
            }
            if stop {
                shared.sequencer.stop();
            }
        }
        self.player = Some(player);
        ui.ctx().request_repaint();
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.player = None; // lets go of the wheel
        let _ = self.board.save(board::LAST); // nowhere left to show an error
    }
}

/// A vertical meter: the force now, its peak as a line, and how much had to make room.
fn meter(ui: &mut Ui, level: Level, height: f32) {
    let (rect, response) = ui.allocate_exact_size(vec2(14.0, height), egui::Sense::hover());
    let colors = ui.visuals();
    let (back, fill) = (colors.extreme_bg_color, colors.selection.bg_fill);
    let (warn, line) = (colors.warn_fg_color, colors.strong_text_color());
    let at = |strength: f32| rect.bottom() - rect.height() * strength.min(1.0);
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, back);
    let mut bar = rect;
    bar.set_top(at(level.force.strength()));
    painter.rect_filled(bar, 2.0, if level.kept < 0.99 { warn } else { fill });
    painter.hline(rect.x_range(), at(level.peak), (1.0, line));
    response.on_hover_text(format!(
        "peak {:.2}, {:.0}% kept",
        level.peak,
        level.kept * 100.0
    ));
}
