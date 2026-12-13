//! External handbrake (docs/using/hardware/handbrake.md): a standalone USB lever, bound like any
//! input (`handbrake.lever`, `bind.rs`) and read as its own device next to the wheel
//! (`devices.rs`). The game's handbrake is on or off, so an analog lever counts as pulled past
//! `handbrake.on_at`, with hysteresis; a lever in button mode is bound to its button.
//! `pad_buttons.rs` turns it into the pad's handbrake button, ORed with the handbrake bind.

use super::bind::{Bind, Inputs};

/// The lever turns off this far below `handbrake.on_at`.
const HYSTERESIS: f32 = 0.1;

#[derive(Default)]
pub struct Handbrake {
    /// The axis has reported a real value: until then it reads 0, half pulled.
    seen: bool,
    on: bool,
    /// The lever 0 (released) .. 1 (pulled), or NaN for a button or without a device.
    pub value: f32,
}

/// On past `on_at`; once on, off only below `on_at - HYSTERESIS`.
fn pulled(was_on: bool, value: f32, on_at: f32) -> bool {
    if was_on {
        value >= (on_at - HYSTERESIS).max(0.0)
    } else {
        value > on_at
    }
}

impl Handbrake {
    /// Read the lever's bind; true while pulled.
    pub fn update(&mut self, bind: Bind, i: &Inputs, on_at: f32) -> bool {
        let raw = match bind {
            Bind::Axis(a) => a.raw(i).map(|raw| (raw, a)),
            _ => None,
        };
        (self.on, self.value) = match (bind, raw) {
            (Bind::Axis(_), Some((raw, a))) => {
                self.seen |= raw != 0;
                let value = if self.seen {
                    a.pressed(i).unwrap_or(0.0)
                } else {
                    0.0
                };
                (pulled(self.on, value, on_at), value)
            }
            (Bind::Axis(_), None) => {
                // Missing or unplugged: not pulled, and the axis unseen until it reports.
                self.seen = false;
                (false, f32::NAN)
            }
            (b, _) => (b.held(i), f32::NAN),
        };
        self.on
    }

    /// Whether the lever is pulled (or its button held).
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// One line for the overlay.
    pub fn text(&self, bind: Bind, on_at: f32) -> String {
        let on = if self.on { "ON" } else { "off" };
        match bind {
            Bind::Unset | Bind::Default => "unbound".into(),
            Bind::Axis(_) if self.value.is_finite() => {
                format!("{:.2} (on at {on_at:.2}) {on}", self.value)
            }
            Bind::Axis(_) => "searching".into(),
            _ => on.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::bind::{Axis, DeviceId, Source};
    use dryverpunk_core::input::{AXIS_MAX, AXIS_MIN, State};

    #[test]
    fn pulled_has_hysteresis() {
        assert!(!pulled(false, 0.3, 0.3));
        assert!(pulled(false, 0.31, 0.3));
        // On: stays on until under 0.2.
        assert!(pulled(true, 0.25, 0.3));
        assert!(!pulled(true, 0.19, 0.3));
    }

    #[test]
    fn an_axis_counts_once_seen_and_in_its_direction() {
        let id = DeviceId { vid: 1, pid: 2 };
        let bind = |positive| {
            Bind::Axis(Axis {
                source: Source::Device(id),
                index: 1,
                positive,
            })
        };
        let mut lever = Handbrake::default();
        let mut read = |raw: i32, positive: bool| {
            let mut state = State {
                axes: [0; 8],
                pov: u32::MAX,
                buttons: [false; 128],
            };
            state.axes[1] = raw;
            let devices = [(id, state)];
            let i = Inputs {
                primary: None,
                devices: &devices,
                key: &|_| false,
            };
            (lever.update(bind(positive), &i, 0.3), lever.value)
        };
        // 0 before the first report: not pulled.
        assert_eq!(read(0, true), (false, 0.0));
        assert_eq!(read(AXIS_MIN, true), (false, 0.0));
        assert_eq!(read(AXIS_MAX, true), (true, 1.0));
        // Reads high when released.
        assert_eq!(read(AXIS_MAX, false), (false, 0.0));
    }
}
