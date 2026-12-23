//! What the gearbox reads each tick.

use dryverpunk_core::input::Gear;

use super::gear_table::GearTable;

/// The driver's controls. A pedal not seen yet is 0.
#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    pub throttle: f32,
    pub brake: f32,
    pub clutch: f32,
    pub handbrake: bool,
    /// The engine start input, on the tick it goes down.
    pub start_pressed: bool,
    /// The H-shifter's.
    pub raw_lever_position: Option<Gear>,
    pub paddle_up: bool,
    pub paddle_down: bool,
    /// The paddles are menu buttons.
    pub menu_open: bool,
}

#[derive(Clone, Copy)]
pub struct Car<'a> {
    /// Forward is positive.
    pub speed_m_s: f32,
    pub rpm: Option<f32>,
    /// Nose up is positive.
    pub pitch_rad: Option<f32>,
    pub gears: GearTable<'a>,
}
