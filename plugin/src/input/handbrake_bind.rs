//! An input bound to the game's handbrake, set like a key binding, and the H-shifter handbrake
//! gate built on it (`handbrake.bind`, docs/using/settings.md): one of the H-shifter's gates that
//! holds the handbrake, on top of the wheel's handbrake button and the external lever.
//! `pad_buttons.rs` turns it into the pad's handbrake button.
//!
//! A bind is a wheel button, a real pad's button or trigger, or a keyboard key, kept as text:
//! `D-input: 15`, `X-input: LB`, `Key: Space`, or anything else for none ([`UNSET`], the default).
//! The handbrake gate takes only a gate ([`Bind::on_shifter`]): the tick feeds it the wheel alone.
//! The Mod Settings page sets it like a key binding: clicking its row makes it listen
//! (`redscript/dryverpunk/handbrake_bind.reds`), and the next input that goes down is written into
//! the row (`natives::input::set_handbrake_bind`), where Apply saves it. A middle click on the row,
//! or the page's Restore Defaults, unsets it.

use dryverpunk_core::input::Shifter;
use dryverpunk_core::pad;

/// A real pad's left and right triggers, as bits past the 16 button bits.
pub const LEFT_TRIGGER: u32 = 1 << 16;
pub const RIGHT_TRIGGER: u32 = 1 << 17;
/// A trigger counts as held past this (of 255).
const TRIGGER_ON: u8 = 128;

/// The keys a bind can be: the mouse buttons (1–6, the row's own click among them) aren't.
const FIRST_KEY: u16 = 0x08;
const LAST_KEY: u16 = 0xFE;

/// No bind: the setting's default, as the row shows it.
pub const UNSET: &str = "Unset (Click to bind)";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bind {
    /// No bind (the default, and any text that isn't one).
    Unset,
    /// A wheel button, as the plugin log numbers them.
    Wheel(usize),
    /// A real pad's button (`pad` bits) or trigger ([`LEFT_TRIGGER`], [`RIGHT_TRIGGER`]).
    Pad(u32),
    /// A keyboard key (Windows virtual-key code).
    Key(u16),
}

/// What the inputs hold this tick.
pub struct Held<'a> {
    /// The wheel's buttons, if a wheel is read.
    pub wheel: Option<&'a [bool]>,
    /// A real pad's buttons and triggers (not the wheel's buttons passed to the pad).
    pub pad: u32,
    /// Whether a key is down; only asked with the game's window in front.
    pub key: &'a dyn Fn(u16) -> bool,
}

/// A real pad's held buttons and triggers as bind bits.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "a pad bind's input; the handbrake gate reads the wheel alone"
    )
)]
pub fn pad_bits(buttons: u16, left_trigger: u8, right_trigger: u8) -> u32 {
    let mut bits = u32::from(buttons);
    if left_trigger > TRIGGER_ON {
        bits |= LEFT_TRIGGER;
    }
    if right_trigger > TRIGGER_ON {
        bits |= RIGHT_TRIGGER;
    }
    bits
}

/// Pad inputs with their names, as the row shows them.
fn pad_names() -> impl Iterator<Item = (u32, &'static str)> {
    pad::NAMES
        .iter()
        .map(|&(bit, name)| (u32::from(bit), name))
        .chain([(LEFT_TRIGGER, "LT"), (RIGHT_TRIGGER, "RT")])
}

/// Key names, for the row; a key not listed shows as its code (`Key: 0xBA`).
const KEY_NAMES: &[(u16, &str)] = &[
    (0x08, "Backspace"),
    (0x09, "Tab"),
    (0x0D, "Enter"),
    (0x10, "Shift"),
    (0x11, "Ctrl"),
    (0x12, "Alt"),
    (0x13, "Pause"),
    (0x14, "Caps Lock"),
    (0x1B, "Esc"),
    (0x20, "Space"),
    (0x21, "Page Up"),
    (0x22, "Page Down"),
    (0x23, "End"),
    (0x24, "Home"),
    (0x25, "Left"),
    (0x26, "Up"),
    (0x27, "Right"),
    (0x28, "Down"),
    (0x2D, "Insert"),
    (0x2E, "Delete"),
    (0x60, "Num 0"),
    (0x61, "Num 1"),
    (0x62, "Num 2"),
    (0x63, "Num 3"),
    (0x64, "Num 4"),
    (0x65, "Num 5"),
    (0x66, "Num 6"),
    (0x67, "Num 7"),
    (0x68, "Num 8"),
    (0x69, "Num 9"),
    (0x6A, "Num *"),
    (0x6B, "Num +"),
    (0x6D, "Num -"),
    (0x6E, "Num ."),
    (0x6F, "Num /"),
    (0xA0, "Left Shift"),
    (0xA1, "Right Shift"),
    (0xA2, "Left Ctrl"),
    (0xA3, "Right Ctrl"),
    (0xA4, "Left Alt"),
    (0xA5, "Right Alt"),
];

fn key_name(code: u16) -> String {
    match code {
        0x30..=0x39 | 0x41..=0x5A => char::from(code as u8).to_string(),
        0x70..=0x87 => format!("F{}", code - 0x6F),
        _ => KEY_NAMES
            .iter()
            .find(|&&(c, _)| c == code)
            .map_or_else(|| format!("{code:#04X}"), |&(_, n)| n.to_string()),
    }
}

fn key_code(name: &str) -> Option<u16> {
    let name = name.trim();
    if let Some(hex) = name.strip_prefix("0x").or_else(|| name.strip_prefix("0X")) {
        return u16::from_str_radix(hex, 16).ok();
    }
    let upper = name.to_ascii_uppercase();
    if let [c] = upper.as_bytes()
        && c.is_ascii_alphanumeric()
    {
        return Some(u16::from(*c));
    }
    if let Some(n) = upper.strip_prefix('F').and_then(|n| n.parse::<u16>().ok())
        && (1..=24).contains(&n)
    {
        return Some(0x6F + n);
    }
    KEY_NAMES
        .iter()
        .find(|(_, n)| n.eq_ignore_ascii_case(name))
        .map(|&(c, _)| c)
}

impl Bind {
    /// The bind in `text`; anything that isn't one is [`Bind::Unset`].
    pub fn parse(text: &str) -> Self {
        let Some((kind, value)) = text.split_once(':') else {
            return Bind::Unset;
        };
        let value = value.trim();
        let bind = match kind.trim().to_ascii_lowercase().as_str() {
            "d-input" => value.parse().ok().map(Bind::Wheel),
            "x-input" => pad_names()
                .find(|(_, n)| n.eq_ignore_ascii_case(value))
                .map(|(bit, _)| Bind::Pad(bit)),
            "key" => key_code(value).map(Bind::Key),
            _ => None,
        };
        bind.unwrap_or(Bind::Unset)
    }

    /// The text the row shows and the setting keeps.
    pub fn text(self) -> String {
        match self {
            Bind::Unset => UNSET.into(),
            Bind::Wheel(b) => format!("D-input: {b}"),
            Bind::Pad(bit) => pad_names().find(|&(b, _)| b == bit).map_or_else(
                || format!("X-input: {bit:#x}"),
                |(_, n)| format!("X-input: {n}"),
            ),
            Bind::Key(code) => format!("Key: {}", key_name(code)),
        }
    }

    /// The H-shifter gear on its wheel button, if it's one: `reverse` or `gear 3`.
    fn shifter_gear(self, shifter: Option<Shifter>) -> Option<String> {
        let (Bind::Wheel(b), Some(s)) = (self, shifter) else {
            return None;
        };
        if b == s.reverse {
            Some("reverse".into())
        } else {
            (s.first_gear..s.first_gear + 6)
                .contains(&b)
                .then(|| format!("gear {}", b - s.first_gear + 1))
        }
    }

    /// Whether it's one of the H-shifter's gates, so the H-shifter can't choose gears.
    pub fn takes_shifter(self, shifter: Option<Shifter>) -> bool {
        self.shifter_gear(shifter).is_some()
    }

    /// The bind if it's one of the H-shifter's gates, otherwise [`Bind::Unset`].
    pub fn on_shifter(self, shifter: Option<Shifter>) -> Self {
        if self.takes_shifter(shifter) {
            self
        } else {
            Bind::Unset
        }
    }

    /// Whether it's held now.
    pub fn held(self, h: &Held) -> bool {
        match self {
            Bind::Unset => false,
            Bind::Wheel(b) => h.wheel.and_then(|w| w.get(b)).is_some_and(|&on| on),
            Bind::Pad(bit) => h.pad & bit != 0,
            Bind::Key(code) => (h.key)(code),
        }
    }
}

/// The bind for the overlay: its text, and the H-shifter's gear if it's on one.
pub fn text(bind: Bind, shifter: Option<Shifter>, listening: bool) -> String {
    if listening {
        return "listening: press the input to bind".into();
    }
    match bind.shifter_gear(shifter) {
        Some(g) => format!("{} ({g})", bind.text()),
        None => bind.text(),
    }
}

/// The inputs held last tick, so listening takes one that goes down, not one already held.
#[derive(Default)]
pub struct HandbrakeBind {
    wheel: Vec<bool>,
    pad: u32,
    /// Keys, only while listening (reading them all costs a call each).
    keys: Option<Vec<bool>>,
}

impl HandbrakeBind {
    /// Read the inputs this tick. Returns whether `bind` is held (never while listening), and
    /// while listening, the input just pressed: the new bind.
    pub fn update(&mut self, bind: Bind, h: &Held, listening: bool) -> (bool, Option<Bind>) {
        let wheel = h.wheel.map(<[bool]>::to_vec).unwrap_or_default();
        let keys = listening.then(|| {
            (FIRST_KEY..=LAST_KEY)
                .map(|k| (h.key)(k))
                .collect::<Vec<_>>()
        });
        let mut pressed = None;
        if listening {
            pressed = wheel
                .iter()
                .zip(&self.wheel)
                .position(|(&now, &before)| now && !before)
                .map(Bind::Wheel)
                .or_else(|| {
                    let down = h.pad & !self.pad;
                    pad_names()
                        .find(|&(bit, _)| down & bit != 0)
                        .map(|(bit, _)| Bind::Pad(bit))
                })
                .or_else(|| {
                    let (now, before) = (keys.as_ref()?, self.keys.as_ref()?);
                    now.iter()
                        .zip(before)
                        .position(|(&now, &before)| now && !before)
                        .map(|i| Bind::Key(FIRST_KEY + i as u16))
                });
        }
        self.wheel = wheel;
        self.pad = h.pad;
        self.keys = keys;
        (!listening && bind.held(h), pressed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIFTER: Shifter = Shifter {
        reverse: 11,
        first_gear: 12,
    };

    fn wheel(held: &[usize]) -> Vec<bool> {
        let mut buttons = vec![false; 128];
        for &b in held {
            buttons[b] = true;
        }
        buttons
    }

    fn no_key(_: u16) -> bool {
        false
    }

    #[test]
    fn text_round_trips() {
        for bind in [
            Bind::Unset,
            Bind::Wheel(15),
            Bind::Pad(u32::from(pad::LEFT_SHOULDER)),
            Bind::Pad(RIGHT_TRIGGER),
            Bind::Key(0x20),
            Bind::Key(0x41),
            Bind::Key(0x74),
            Bind::Key(0xBA),
        ] {
            assert_eq!(Bind::parse(&bind.text()), bind, "{}", bind.text());
        }
        assert_eq!(Bind::Unset.text(), "Unset (Click to bind)");
        assert_eq!(Bind::Wheel(15).text(), "D-input: 15");
        assert_eq!(Bind::Pad(u32::from(pad::A)).text(), "X-input: A");
        assert_eq!(Bind::Key(0x20).text(), "Key: Space");
        assert_eq!(Bind::Key(0x74).text(), "Key: F5");
        assert_eq!(Bind::Key(0xBA).text(), "Key: 0xBA");
        // Typed by hand: case and spaces don't matter; anything else is unset.
        assert_eq!(Bind::parse(" d-INPUT :3 "), Bind::Wheel(3));
        assert_eq!(Bind::parse("key: left shift"), Bind::Key(0xA0));
        assert_eq!(Bind::parse("Key: q"), Bind::Key(0x51));
        assert_eq!(Bind::parse("4th gear"), Bind::Unset);
        assert_eq!(Bind::parse("D-input: x"), Bind::Unset);
        assert_eq!(Bind::parse(""), Bind::Unset);
    }

    #[test]
    fn a_gate_holds_and_the_others_release() {
        let mut h = HandbrakeBind::default();
        let mut tick = |bind: Bind, held: &[usize]| {
            let w = wheel(held);
            let held = Held {
                wheel: Some(&w),
                pad: 0,
                key: &no_key,
            };
            h.update(bind, &held, false).0
        };
        assert!(tick(Bind::Wheel(15), &[15]));
        for b in [11, 12, 13, 14, 16, 17] {
            assert!(!tick(Bind::Wheel(15), &[b]), "button {b}");
        }
        assert!(!tick(Bind::Wheel(15), &[]));
        assert!(!tick(Bind::Unset, &[15]));
    }

    #[test]
    fn pad_and_key_binds_hold_and_keep_the_shifter() {
        let space = |k: u16| k == 0x20;
        let held = Held {
            wheel: None,
            pad: pad_bits(0, 0, 200),
            key: &space,
        };
        assert!(Bind::Pad(RIGHT_TRIGGER).held(&held));
        assert!(!Bind::Pad(LEFT_TRIGGER).held(&held));
        assert!(Bind::Key(0x20).held(&held));
        assert!(!Bind::Key(0x41).held(&held));
        // Only a gate of the H-shifter takes it from the gears.
        assert!(Bind::Wheel(15).takes_shifter(Some(SHIFTER)));
        assert!(Bind::Wheel(11).takes_shifter(Some(SHIFTER)));
        assert!(!Bind::Wheel(3).takes_shifter(Some(SHIFTER)));
        assert!(!Bind::Wheel(15).takes_shifter(None));
        assert!(!Bind::Key(0x20).takes_shifter(Some(SHIFTER)));
        assert!(!Bind::Pad(RIGHT_TRIGGER).takes_shifter(Some(SHIFTER)));
        assert!(!Bind::Unset.takes_shifter(Some(SHIFTER)));
        // The handbrake gate keeps only a gate.
        assert_eq!(Bind::Wheel(15).on_shifter(Some(SHIFTER)), Bind::Wheel(15));
        assert_eq!(Bind::Wheel(3).on_shifter(Some(SHIFTER)), Bind::Unset);
        assert_eq!(Bind::Key(0x20).on_shifter(Some(SHIFTER)), Bind::Unset);
        assert_eq!(Bind::Wheel(15).on_shifter(None), Bind::Unset);
    }

    #[test]
    fn listening_takes_the_input_that_goes_down_and_never_pulls() {
        let mut h = HandbrakeBind::default();
        let resting = wheel(&[15]);
        let mut tick = |w: &[bool], pad: u32, key: &dyn Fn(u16) -> bool| {
            let held = Held {
                wheel: Some(w),
                pad,
                key,
            };
            h.update(Bind::Wheel(15), &held, true)
        };
        // The lever resting in a gate isn't taken, and nothing pulls while listening.
        assert_eq!(tick(&resting, 0, &no_key), (false, None));
        assert_eq!(tick(&resting, 0, &no_key), (false, None));
        assert_eq!(
            tick(&wheel(&[11]), 0, &no_key),
            (false, Some(Bind::Wheel(11)))
        );
        let a = u32::from(pad::A);
        assert_eq!(tick(&wheel(&[11]), a, &no_key), (false, Some(Bind::Pad(a))));
        assert_eq!(
            tick(&wheel(&[11]), a, &|k| k == 0x51),
            (false, Some(Bind::Key(0x51)))
        );
        // Held across ticks: taken once. The mouse buttons are never taken.
        assert_eq!(tick(&wheel(&[11]), a, &|k| k == 0x51), (false, None));
        assert_eq!(
            tick(&wheel(&[11]), a, &|k| k == 0x51 || k <= 6),
            (false, None)
        );
    }

    #[test]
    fn the_overlay_names_the_gear() {
        assert_eq!(
            text(Bind::Wheel(15), Some(SHIFTER), false),
            "D-input: 15 (gear 4)"
        );
        assert_eq!(
            text(Bind::Wheel(11), Some(SHIFTER), false),
            "D-input: 11 (reverse)"
        );
        assert_eq!(text(Bind::Key(0x20), Some(SHIFTER), false), "Key: Space");
        assert_eq!(text(Bind::Unset, Some(SHIFTER), false), UNSET);
        assert!(text(Bind::Unset, Some(SHIFTER), true).starts_with("listening"));
    }
}
