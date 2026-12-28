//! Binds (docs/using/settings.md#binds): what an action, an axis or the H-shifter is read from,
//! set on the Mod Settings pages like a key binding. The binds themselves, their text, the
//! listening row and the bind kinds are the `input_binds` crate (`crates/binds/`); this module is
//! Dryverpunk's side of them: the rows' kinds, the H-shifter, and the wheel's `State`.
//!
//! Clicking a bind's row makes it listen (`redscript/dryverpunk/bind_rows.reds`), and the next
//! input that goes down, or the next axis that moves far enough, is written into the row
//! (`natives::input::set_bind`), where Apply saves it. A middle click on the row, or the page's
//! Restore Defaults, puts back its default. [`Bind::Default`] is the wheel profile's button or
//! axis (`dryverpunk_core::profile`); [`Source::Primary`] is the wheel the device thread holds, and
//! any other device is opened next to it (`devices.rs`). An action's kinds use
//! `controls.hold_ms`, `controls.double_tap_ms` and `controls.modifier`.

use dryverpunk_core::input::{Gear, Shifter, State};

pub use input_binds::{Axis, Bind, DeviceId, Input, MAX_TEXT, Source, Trigger};

/// [`Bind::Default`]'s text: the wheel profile's button or axis, the default where the profile
/// has one.
pub const PROFILE: &str = "Profile (Click to bind)";
/// [`Bind::Unset`]'s text.
pub const UNSET: &str = "Unset (Click to bind)";
/// Dryverpunk's words in a bind's text, which the saved settings use: the wheel is `wheel`.
pub const WORDS: input_binds::Words<'static> = input_binds::Words {
    default: PROFILE,
    unset: UNSET,
    primary: "wheel",
};

/// What the inputs hold this tick: the wheel's and the other devices' `State`.
pub type Inputs<'a> = input_binds::Inputs<'a, State>;
/// A row listening for its bind.
pub type Listener = input_binds::Listener<State>;
pub use input_binds::Accepts;

/// What each kind of row takes while it listens (`settings::schema`'s `Bind { ... }`).
pub mod accepts {
    use input_binds::Accepts;

    pub const BUTTON: Accepts = Accepts::BUTTON;
    pub const AXIS: Accepts = Accepts::AXIS;
    /// Only the wheel's own inputs (the steering axis: the force feedback turns that device).
    pub const PRIMARY: Accepts = Accepts::PRIMARY;
    /// A trigger with a kind: the row binds holds, double taps and the modifier's layer.
    pub const GESTURE: Accepts = Accepts::GESTURE;
    /// An action: a button, a POV direction or a key, with any kind and the modifier.
    pub const ACTION: Accepts = Accepts::ACTION;
    /// The modifier itself: a button, a POV direction or a key, plain.
    pub const MODIFIER: Accepts = Accepts::MODIFIER;
    /// Only an H-shifter gate (the handbrake gate).
    pub const GATE: Accepts = Accepts::app(0);
    /// A handbrake lever: an axis, or a button for levers in button mode.
    pub const LEVER: Accepts = AXIS.or(BUTTON);
    /// A pedal: an axis.
    pub const PEDAL: Accepts = AXIS;
    /// The steering: an axis on the wheel.
    pub const STEERING: Accepts = AXIS.or(PRIMARY);
    /// The H-shifter's gate for a gear: a button.
    pub const SHIFTER: Accepts = BUTTON;
    /// The handbrake gate: a button that is one of the H-shifter's gates.
    pub const HANDBRAKE_GATE: Accepts = BUTTON.or(GATE);
}

/// The H-shifter gear on a bind's button, if it's one: `reverse` or `gear 3`.
fn shifter_gear(bind: Bind, shifter: Option<(Source, Shifter)>) -> Option<String> {
    let (Bind::Button(source, Input::Button(b)), Some((on, s))) = (bind, shifter) else {
        return None;
    };
    if source != on {
        None
    } else if b == s.reverse {
        Some("reverse".into())
    } else {
        (s.first_gear..s.first_gear + usize::from(s.n_forward_gears))
            .contains(&b)
            .then(|| format!("gear {}", b - s.first_gear + 1))
    }
}

/// A bind on the H-shifter.
pub trait ShifterBind: Sized {
    /// Whether it's one of the H-shifter's gates, so the H-shifter can't choose gears.
    fn takes_shifter(self, shifter: Option<(Source, Shifter)>) -> bool;
    /// The bind if it's one of the H-shifter's gates, otherwise [`Bind::Unset`].
    fn on_shifter(self, shifter: Option<(Source, Shifter)>) -> Self;
}

impl ShifterBind for Bind {
    fn takes_shifter(self, shifter: Option<(Source, Shifter)>) -> bool {
        shifter_gear(self, shifter).is_some()
    }

    fn on_shifter(self, shifter: Option<(Source, Shifter)>) -> Self {
        if self.takes_shifter(shifter) {
            self
        } else {
            Bind::Unset
        }
    }
}

/// The H-shifter's gear; `None` while its device isn't read.
pub fn gear(shifter: Option<(Source, Shifter)>, i: &Inputs) -> Option<Gear> {
    match shifter {
        Some((source, s)) => i.state(source).map(|state| state.gear(s)),
        // No shifter: neutral, while the wheel is read.
        None => i.primary.map(|_| Gear::Neutral),
    }
}

/// A bind for the overlay: its text, and the H-shifter's gear if it's on one.
pub fn overlay_text(bind: Bind, shifter: Option<(Source, Shifter)>) -> String {
    match shifter_gear(bind, shifter) {
        Some(g) => format!("{} ({g})", bind.text(&WORDS)),
        None => bind.text(&WORDS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: DeviceId = DeviceId {
        vid: 0x346E,
        pid: 0x0021,
    };
    const SHIFTER: Option<(Source, Shifter)> = Some((
        Source::Primary,
        Shifter {
            reverse: 11,
            first_gear: 12,
            n_forward_gears: 6,
        },
    ));

    #[test]
    fn only_a_gate_on_the_shifters_device_takes_the_shifter() {
        let gate = Bind::Button(Source::Primary, Input::Button(15));
        assert!(gate.takes_shifter(SHIFTER));
        assert!(Bind::Button(Source::Primary, Input::Button(11)).takes_shifter(SHIFTER));
        assert!(!Bind::Button(Source::Primary, Input::Button(3)).takes_shifter(SHIFTER));
        assert!(!Bind::Button(Source::Device(BOX), Input::Button(15)).takes_shifter(SHIFTER));
        assert!(!gate.takes_shifter(None));
        assert!(!Bind::Key(0x20).takes_shifter(SHIFTER));
        assert_eq!(gate.on_shifter(SHIFTER), gate);
        assert_eq!(Bind::Key(0x20).on_shifter(SHIFTER), Bind::Unset);
        assert_eq!(
            overlay_text(gate, SHIFTER),
            "D-input: wheel button 15 (gear 4)"
        );
    }

    #[test]
    fn rows_take_only_their_kind() {
        let button = Bind::Button(Source::Device(BOX), Input::Button(1));
        let pov = Bind::Button(
            Source::Device(BOX),
            Input::Pov(dryverpunk_core::pad::DPAD_UP),
        );
        let axis = Bind::Axis(Axis {
            source: Source::Device(BOX),
            index: 0,
            positive: true,
        });
        assert!(axis.fits(accepts::LEVER) && button.fits(accepts::LEVER));
        assert!(!pov.fits(accepts::LEVER) && !Bind::Key(1).fits(accepts::LEVER));
        assert!(!axis.fits(accepts::STEERING));
        assert!(button.fits(accepts::SHIFTER) && !pov.fits(accepts::SHIFTER));
        assert!(button.fits(accepts::HANDBRAKE_GATE) && accepts::HANDBRAKE_GATE.has(accepts::GATE));
        assert!(!accepts::ACTION.has(accepts::GATE));
    }
}
