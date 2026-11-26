//! Manual gearbox, first version (docs/tasks/09-manual-gearbox.md): the H-shifter selects the
//! gear by writing the transmission state the memory scan found (docs/memory-scan.md):
//!
//! - `[vehicle+0x5f8]+0x3a4` target gear: never −1 (the game indexes a gear table with it;
//!   writing −1 while moving crashed), so it keeps the last real gear in neutral;
//! - `[vehicle+0x5f8]+0x3a8` engaged gear: the gear while driving, −1 for neutral or with the
//!   clutch in (the game does this during every shift; tested safe).
//!
//! The game's automatic must be off (the CET mod turns on `Vehicle/BlockChangeGear` while
//! this is enabled): otherwise its shift attempts fight the writes and surge the car.
//!
//! Clutch: the G923's clutch pedal past half, or an automatic clutch while braking hard or
//! braking near a stop (each gear holds a minimum speed, so a stop needs the clutch in).
//!
//! Game 2.5 only. Before each write the current values are read back and must look like
//! gears; if not (other build, other vehicle type), nothing is written and the status says why.

use dryverpunk_core::wheel::Gear;

use crate::memscan::{looks_like_pointer, read, write};

// Offsets and what not to write: docs/memory-layout.md#transmission.
const TRANSMISSION: usize = 0x5f8;
const TARGET_GEAR: usize = 0x3a4;
const ENGAGED_GEAR: usize = 0x3a8;

/// Automatic clutch: brake pedal for a hard stop; brake pedal and speed (m/s) near a stop.
const CLUTCH_HARD_BRAKE: f32 = 0.6;
const CLUTCH_STOP_BRAKE: f32 = 0.1;
const CLUTCH_STOP_SPEED: f32 = 4.0;
/// Clutch pedal travel that counts as pressed.
const CLUTCH_PEDAL: f32 = 0.5;

/// What the gearbox needs each tick.
pub struct Inputs {
    /// H-shifter position, `None` without a wheel reading.
    pub shifter: Option<Gear>,
    /// Pedals 0..1 (NaN if not seen yet, which never counts as pressed).
    pub clutch: f32,
    pub brake: f32,
    /// Forward speed, m/s.
    pub speed: f32,
    /// Forward gears of the current car (from the CET mod's gear table), `None` until known.
    pub forward_gears: Option<i32>,
}

pub struct Gearbox {
    /// Last real gear selected (0 reverse, 1..); the target gear while in neutral.
    last_gear: i32,
    pub status: String,
}

impl Default for Gearbox {
    fn default() -> Self {
        Gearbox {
            last_gear: 1,
            status: "off".into(),
        }
    }
}

fn read_i32(addr: usize) -> Option<i32> {
    let mut b = [0u8; 4];
    read(addr, &mut b).then(|| i32::from_le_bytes(b))
}

impl Gearbox {
    /// Write the selected gear for the player's car (game thread). Returns the engaged gear
    /// written (−1 neutral), or `None` when nothing was written.
    pub fn update(&mut self, enabled: bool, vehicle: usize, input: &Inputs) -> Option<i32> {
        if !enabled {
            self.status = "off".into();
            return None;
        }
        if vehicle == 0 {
            self.status = "on, not driving".into();
            return None;
        }
        let Some(forward) = input.forward_gears.filter(|&n| n >= 1) else {
            self.status = "on, waiting for the car's gear table (CET)".into();
            return None;
        };
        let Some(shifter) = input.shifter else {
            self.status = "on, no wheel".into();
            return None;
        };

        // The transmission object, and a sanity check that both fields hold gears.
        let mut p = [0u8; 8];
        if !read(vehicle + TRANSMISSION, &mut p) || !looks_like_pointer(usize::from_le_bytes(p)) {
            self.status = "on, transmission pointer not found (not written)".into();
            return None;
        }
        let base = usize::from_le_bytes(p);
        let looks_like_gear = |v: Option<i32>| v.is_some_and(|g| (-1..=forward).contains(&g));
        let (target, engaged) = (read_i32(base + TARGET_GEAR), read_i32(base + ENGAGED_GEAR));
        if !looks_like_gear(target) || !looks_like_gear(engaged) {
            self.status =
                format!("on, unexpected transmission values {target:?} {engaged:?} (not written)");
            return None;
        }

        let selected = match shifter {
            Gear::Reverse => Some(0),
            Gear::Neutral => None,
            Gear::Forward(n) => Some(i32::from(n).min(forward)),
        };
        if let Some(g) = selected {
            self.last_gear = g;
        }
        let auto_clutch = input.brake > CLUTCH_HARD_BRAKE
            || (input.brake > CLUTCH_STOP_BRAKE && input.speed.abs() < CLUTCH_STOP_SPEED);
        let clutch_in = input.clutch > CLUTCH_PEDAL || auto_clutch;
        let engaged = if selected.is_some() && !clutch_in {
            self.last_gear
        } else {
            -1
        };

        let ok = write(base + TARGET_GEAR, &self.last_gear.to_le_bytes())
            && write(base + ENGAGED_GEAR, &engaged.to_le_bytes());
        let name = |g: i32| match g {
            -1 => "N".to_string(),
            0 => "R".to_string(),
            n => n.to_string(),
        };
        self.status = format!(
            "on, gear {} (engaged {}){}{}",
            name(self.last_gear),
            name(engaged),
            if clutch_in {
                if auto_clutch {
                    "  clutch auto"
                } else {
                    "  clutch in"
                }
            } else {
                ""
            },
            if ok { "" } else { "  WRITE FAILED" }
        );
        ok.then_some(engaged)
    }
}
