//! The manual gearbox's writes into the player car's transmission
//! (docs/internals/memory-layout.md#transmission). The gear logic is in
//! `dryverpunk_core::gearbox`, which describes the target and engaged gears, the stall and
//! the hold.
//!
//! Game 2.5 only. Before each write the current values are read back and must look like
//! gears; if not (other build, other vehicle type), nothing is written and the status says why.

use dryverpunk_core::gearbox::{Decision, Inputs, STOPPED_SPEED, decide, stall_speed};

use crate::memscan::{looks_like_pointer, read, write};

// Offsets and what not to write: docs/internals/memory-layout.md#transmission.
const TRANSMISSION: usize = 0xbc8;
const TARGET_GEAR: usize = 0x1c4;
const ENGAGED_GEAR: usize = 0x1c8;

pub struct Gearbox {
    /// Last real gear selected (0 reverse, 1..); the target gear while in neutral.
    last_gear: i32,
    pub status: String,
    /// The gear the shifter selects this tick (−1 neutral, 0 reverse, 1..), whatever is engaged
    /// (the clutch in or a stall engage neutral); `None` when the gearbox isn't reading the
    /// shifter. For the HUD.
    pub selected_gear: Option<i32>,
    /// Stalled this tick: no throttle, no engine FFB.
    pub stalled: bool,
    /// Stalled and the FFB plays the stall shudder: not for a stop stall once stopped.
    pub shudder: bool,
    /// Reverse selected and written this tick: the throttle drives with decelerate.
    pub reverse: bool,
    /// The gear was written this tick (the pedals are routed, `gearbox::route_pedals`).
    pub active: bool,
    /// The car is held at a standstill this tick (target gear −1).
    pub holding: bool,
    /// The held transmission (its base address), to restore the target gear if writing stops.
    held_at: Option<usize>,
}

impl Default for Gearbox {
    fn default() -> Self {
        Gearbox {
            last_gear: 1,
            status: "off".into(),
            selected_gear: None,
            stalled: false,
            shudder: false,
            reverse: false,
            active: false,
            holding: false,
            held_at: None,
        }
    }
}

fn read_i32(addr: usize) -> Option<i32> {
    let mut b = [0u8; 4];
    read(addr, &mut b).then(|| i32::from_le_bytes(b))
}

impl Gearbox {
    /// The last real gear selected (0 reverse, 1..), kept through neutral.
    pub fn last_gear(&self) -> i32 {
        self.last_gear
    }

    /// Write the selected gear for the player's car (game thread). Returns the engaged gear
    /// written (−1 neutral), or `None` when nothing was written.
    ///
    /// If the car was held (target −1) and nothing is written this tick (alt-tab, out of the
    /// car, no wheel, no gear table), the held transmission gets its real target gear back, so
    /// −1 can't stay in memory while the car starts rolling.
    pub fn update(&mut self, enabled: bool, vehicle: usize, input: &Inputs) -> Option<i32> {
        let held_at = self.held_at.take();
        let written = self.write_gear(enabled, vehicle, input);
        if written.is_none()
            && let Some(base) = held_at
            && read_i32(base + TARGET_GEAR) == Some(-1)
        {
            write(base + TARGET_GEAR, &self.last_gear.to_le_bytes());
        }
        written
    }

    fn write_gear(&mut self, enabled: bool, vehicle: usize, input: &Inputs) -> Option<i32> {
        self.selected_gear = None;
        self.stalled = false;
        self.shudder = false;
        self.reverse = false;
        self.active = false;
        let was_holding = std::mem::take(&mut self.holding);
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

        let d = decide(shifter, forward, &mut self.last_gear, was_holding, input);
        self.selected_gear = Some(d.selected.unwrap_or(-1));

        // Never target −1 with a gear engaged, even between the two writes: into a hold the
        // engaged gear goes first, out of one the target does.
        let mut writes = [(TARGET_GEAR, d.target), (ENGAGED_GEAR, d.engaged)];
        if d.target == -1 {
            writes.reverse();
        }
        let ok = writes
            .iter()
            .all(|&(field, value)| write(base + field, &value.to_le_bytes()));
        // Only what was written takes effect (no throttle cut, shudder or hold otherwise).
        self.stalled = ok && d.stalled;
        // A stop stall goes quiet once stopped (module doc).
        self.shudder = self.stalled && !(d.stopped_in_gear && input.speed.abs() < STOPPED_SPEED);
        self.holding = ok && d.holding;
        if self.holding {
            self.held_at = Some(base);
        }
        self.reverse = ok && d.selected == Some(0);
        self.active = ok;
        self.status = self.status_text(&d, ok, input);
        ok.then_some(d.engaged)
    }

    fn status_text(&self, d: &Decision, ok: bool, input: &Inputs) -> String {
        let name = |g: i32| match g {
            -1 => "N".to_string(),
            0 => "R".to_string(),
            n => n.to_string(),
        };
        let mut status = format!(
            "on, gear {} (engaged {}){}{}",
            name(self.last_gear),
            name(d.engaged),
            if d.clutch_in {
                if d.auto_clutch {
                    "  clutch auto"
                } else {
                    "  clutch in"
                }
            } else {
                ""
            },
            if ok { "" } else { "  WRITE FAILED" }
        );
        if self.holding {
            status += "  held";
        }
        if input.strict_clutch {
            status += "  strict";
        }
        if self.stalled && d.stopped_in_gear {
            status += "  STALLED (clutch in to stop)";
        } else if self.stalled {
            let stall = stall_speed(self.last_gear, input.min_speeds, input.stall_share())
                .unwrap_or(f32::NAN);
            status += &format!("  STALLED (needs {stall:.1} m/s; shift down)");
        }
        status
    }
}
