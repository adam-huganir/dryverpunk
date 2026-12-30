//! Binds: what an action or an axis is read from, kept as text a settings page can show and
//! save.
//!
//! A bind's text names its device by its USB VID and PID:
//! - [`Words::default`] (`Default` in [`Words::PLAIN`]): the application's own default for the
//!   row;
//! - [`Words::unset`] (`Unset`): nothing;
//! - `D-input: G923 Racing Wheel (046D:C26E) button 15`, or `... POV up`: a DirectInput button
//!   or POV direction on that device;
//! - `Axis: Fanatec Pedals (0EB7:1839) Y+`: an axis on that device, `+` if it rises as the pedal
//!   is pressed (or a wheel turns right), `-` if it falls;
//! - `Key: Space`: a keyboard key.
//!
//! An action's bind ([`Trigger`]) can carry a kind before it ([`crate::gesture`]): `Hold: ...`,
//! `Double: ...`, and `Mod + ...` in front of either or of a plain bind.
//!
//! The device's name is only for reading: [`Bind::parse`] goes by the IDs. [`Source::Primary`]
//! is the application's main device (a racing wheel, say), written as [`Words::primary`];
//! [`Bind::resolve`] reads a device with its IDs as it.
//!
//! The words an application may want its own ([`Words`]) are passed to every call that reads or
//! writes text, so a settings file keeps the application's wording.

use std::fmt;

use crate::device::{AXIS_MAX, AXIS_NAMES, Device, pov};

/// The words of a bind's text an application chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Words<'a> {
    /// [`Bind::Default`]'s text. Read back case-insensitively, also as its part before ` (`
    /// (`Profile` for `Profile (Click to bind)`).
    pub default: &'a str,
    /// [`Bind::Unset`]'s text. Any text that isn't a bind reads as unset too.
    pub unset: &'a str,
    /// The name of [`Source::Primary`] in a bind's text (`D-input: primary button 3`): one word.
    pub primary: &'a str,
}

impl Words<'static> {
    pub const PLAIN: Words<'static> = Words {
        default: "Default",
        unset: "Unset",
        primary: "primary",
    };
}

/// The longest bind text, with [`Words`] no longer than 24 characters: a device's bind with both
/// of a [`Trigger`]'s prefixes fits.
pub const MAX_TEXT: u32 = 80;
/// The longest device name a bind's text keeps.
const MAX_NAME: usize = 24;

/// The keys a bind can be: the mouse buttons (1–6, the row's own click among them) aren't.
const FIRST_KEY: u16 = 0x08;
const LAST_KEY: u16 = 0xFE;

/// While listening, an axis is taken once it moves this far from where it rested (a quarter
/// of its range: a pedal half pressed, a 900° wheel turned about 110°).
const AXIS_MOVE: i32 = AXIS_MAX / 2;
/// Ticks a device is read before its axes' resting values are taken: a device just opened
/// reads 0 on every axis until its first report.
const SETTLE_TICKS: u32 = 10;

/// A USB device by its vendor and product IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DeviceId {
    pub vid: u16,
    pub pid: u16,
}

impl DeviceId {
    fn parse(text: &str) -> Option<Self> {
        let (vid, pid) = text.trim().split_once(':')?;
        Some(DeviceId {
            vid: u16::from_str_radix(vid.trim(), 16).ok()?,
            pid: u16::from_str_radix(pid.trim(), 16).ok()?,
        })
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04X}:{:04X}", self.vid, self.pid)
    }
}

/// Where a bind's input is read: the application's main device, or another device by its IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Primary,
    Device(DeviceId),
}

impl Source {
    /// [`Source::Primary`] when `self` is the main device (`primary`, its IDs).
    fn local(self, primary: Option<DeviceId>) -> Self {
        match self {
            Source::Device(id) if Some(id) == primary => Source::Primary,
            s => s,
        }
    }
}

/// A button-like input on a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// A button, numbered from 0.
    Button(usize),
    /// A direction of the first POV hat, as its [`pov`] bit.
    Pov(u16),
}

const POV_NAMES: [(u16, &str); 4] = [
    (pov::UP, "up"),
    (pov::RIGHT, "right"),
    (pov::DOWN, "down"),
    (pov::LEFT, "left"),
];

/// An axis, and which way it goes when pressed (pedals, a lever) or turned right (steering).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Axis {
    pub source: Source,
    /// Index in [`Device::axes`] (X, Y, Z, Rx, Ry, Rz, slider 0, slider 1).
    pub index: usize,
    /// It rises when pressed (or turned right).
    pub positive: bool,
}

impl Axis {
    /// The axis value with its direction applied, `AXIS_MIN..=AXIS_MAX`: high when pressed.
    pub fn raw<D: Device>(self, i: &Inputs<D>) -> Option<i32> {
        let raw = *i.state(self.source)?.axes().get(self.index)?;
        Some(if self.positive {
            raw
        } else {
            raw.saturating_neg().min(AXIS_MAX)
        })
    }

    /// 0 (released) .. 1 (pressed) over the axis' whole range.
    pub fn pressed<D: Device>(self, i: &Inputs<D>) -> Option<f32> {
        self.raw(i)
            .map(|raw| ((raw as f32 / AXIS_MAX as f32 + 1.0) / 2.0).clamp(0.0, 1.0))
    }

    fn local(self, primary: Option<DeviceId>) -> Self {
        Axis {
            source: self.source.local(primary),
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bind {
    /// Nothing (also any text that isn't a bind).
    #[default]
    Unset,
    /// The application's own default for the row; [`Bind::resolve`] turns it into a button.
    Default,
    Button(Source, Input),
    Axis(Axis),
    /// A keyboard key (Windows virtual-key code).
    Key(u16),
}

/// What a bind's row takes while it listens: a set of the flags below. An application adds its
/// own flags with [`Accepts::app`] (they don't change what [`Bind::fits`] takes) and combines
/// them with [`Accepts::or`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accepts(u16);

impl Accepts {
    pub const BUTTON: Accepts = Accepts(1);
    pub const POV: Accepts = Accepts(2);
    pub const KEY: Accepts = Accepts(4);
    pub const AXIS: Accepts = Accepts(8);
    /// Only the main device's own inputs ([`Source::Primary`]).
    pub const PRIMARY: Accepts = Accepts(16);
    /// A [`Trigger`] with a kind: the row binds holds, double taps and the modifier's layer.
    pub const GESTURE: Accepts = Accepts(64);
    /// An action: a button, a POV direction or a key, with any [`Kind`] and the modifier.
    pub const ACTION: Accepts = Accepts(1 | 2 | 4 | 64);
    /// The modifier itself: a button, a POV direction or a key, plain.
    pub const MODIFIER: Accepts = Accepts(1 | 2 | 4);

    /// The application's own flag `n` (0–7), for its own checks.
    pub const fn app(n: u8) -> Accepts {
        Accepts(1 << (8 + (n & 7)))
    }

    /// Both sets.
    pub const fn or(self, other: Accepts) -> Accepts {
        Accepts(self.0 | other.0)
    }

    pub const fn has(self, other: Accepts) -> bool {
        self.0 & other.0 == other.0
    }
}

/// What the inputs hold this tick.
pub struct Inputs<'a, D> {
    /// The main device's state, if it's read.
    pub primary: Option<&'a D>,
    /// The other devices binds use, each with its state.
    pub devices: &'a [(DeviceId, D)],
    /// Whether a key (Windows virtual-key code) is down.
    pub key: &'a dyn Fn(u16) -> bool,
}

impl<D> Inputs<'_, D> {
    pub fn state(&self, source: Source) -> Option<&D> {
        match source {
            Source::Primary => self.primary,
            Source::Device(id) => self.devices.iter().find(|(d, _)| *d == id).map(|(_, s)| s),
        }
    }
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

/// The source in a bind's text, and the text after it: `<name> (046D:C26E) rest` or
/// `<primary> rest`.
fn parse_source<'t>(text: &'t str, words: &Words) -> Option<(Source, &'t str)> {
    let text = text.trim();
    if let Some(close) = text.rfind(')') {
        let open = text[..close].rfind('(')?;
        let id = DeviceId::parse(&text[open + 1..close])?;
        return Some((Source::Device(id), text[close + 1..].trim()));
    }
    let rest = strip_prefix_ci(text, words.primary)?;
    Some((Source::Primary, rest.trim()))
}

/// The device as a bind's text names it: `<name> (046D:C26E)`, or `<primary>`.
fn source_text(source: Source, name: Option<&str>, words: &Words) -> String {
    match source {
        Source::Primary => words.primary.into(),
        Source::Device(id) => {
            let name: String = name
                .unwrap_or("")
                .chars()
                .filter(|&c| c != '(' && c != ')')
                .take(MAX_NAME)
                .collect();
            let name = name.trim();
            if name.is_empty() {
                format!("({id})")
            } else {
                format!("{name} ({id})")
            }
        }
    }
}

/// Whether `text` is `words.default`, or its part before ` (`.
fn is_default(text: &str, words: &Words) -> bool {
    let short = words
        .default
        .split(" (")
        .next()
        .unwrap_or(words.default)
        .trim();
    text.eq_ignore_ascii_case(words.default)
        || (!short.is_empty() && text.eq_ignore_ascii_case(short))
}

impl Bind {
    /// The bind in `text`; anything that isn't one is [`Bind::Unset`].
    pub fn parse(text: &str, words: &Words) -> Self {
        let text = text.trim();
        if is_default(text, words) {
            return Bind::Default;
        }
        let Some((kind, value)) = text.split_once(':') else {
            return Bind::Unset;
        };
        let bind = match kind.trim().to_ascii_lowercase().as_str() {
            "d-input" => parse_source(value, words).and_then(|(source, rest)| {
                let (what, n) = rest.split_once(' ')?;
                let input = match what.to_ascii_lowercase().as_str() {
                    "button" => Input::Button(n.trim().parse().ok()?),
                    "pov" => POV_NAMES
                        .iter()
                        .find(|(_, name)| name.eq_ignore_ascii_case(n.trim()))
                        .map(|&(bit, _)| Input::Pov(bit))?,
                    _ => return None,
                };
                Some(Bind::Button(source, input))
            }),
            "axis" => parse_source(value, words).and_then(|(source, rest)| {
                let positive = match rest.chars().last()? {
                    '+' => true,
                    '-' => false,
                    _ => return None,
                };
                let name = rest[..rest.len() - 1].trim();
                let index = AXIS_NAMES
                    .iter()
                    .position(|n| n.eq_ignore_ascii_case(name))?;
                Some(Bind::Axis(Axis {
                    source,
                    index,
                    positive,
                }))
            }),
            "key" => key_code(value).map(Bind::Key),
            _ => None,
        };
        bind.unwrap_or(Bind::Unset)
    }

    /// The text the row shows and the setting keeps, naming the device `name`.
    pub fn text_named(self, name: Option<&str>, words: &Words) -> String {
        match self {
            Bind::Unset => words.unset.into(),
            Bind::Default => words.default.into(),
            Bind::Button(source, Input::Button(b)) => {
                format!("D-input: {} button {b}", source_text(source, name, words))
            }
            Bind::Button(source, Input::Pov(bit)) => format!(
                "D-input: {} POV {}",
                source_text(source, name, words),
                POV_NAMES
                    .iter()
                    .find(|(b, _)| *b == bit)
                    .map_or("?", |(_, n)| n)
            ),
            Bind::Axis(a) => format!(
                "Axis: {} {}{}",
                source_text(a.source, name, words),
                AXIS_NAMES[a.index.min(7)],
                if a.positive { '+' } else { '-' }
            ),
            Bind::Key(code) => format!("Key: {}", key_name(code)),
        }
    }

    /// The text without the device's name.
    pub fn text(self, words: &Words) -> String {
        self.text_named(None, words)
    }

    /// Whether `self` is a kind the row takes.
    pub fn fits(self, accepts: Accepts) -> bool {
        match self {
            Bind::Unset | Bind::Default => true,
            Bind::Button(source, input) => {
                (!accepts.has(Accepts::PRIMARY) || source == Source::Primary)
                    && match input {
                        Input::Button(_) => accepts.has(Accepts::BUTTON),
                        Input::Pov(_) => accepts.has(Accepts::POV),
                    }
            }
            Bind::Axis(a) => {
                accepts.has(Accepts::AXIS)
                    && (!accepts.has(Accepts::PRIMARY) || a.source == Source::Primary)
            }
            Bind::Key(_) => accepts.has(Accepts::KEY),
        }
    }

    /// The bind as it's read: [`Bind::Default`] is the main device's button `default` (or
    /// unset), and a device with the main device's IDs (`primary`) is [`Source::Primary`].
    pub fn resolve(self, default: Option<usize>, primary: Option<DeviceId>) -> Self {
        match self {
            Bind::Default => default.map_or(Bind::Unset, |b| {
                Bind::Button(Source::Primary, Input::Button(b))
            }),
            Bind::Button(source, input) => Bind::Button(source.local(primary), input),
            Bind::Axis(a) => Bind::Axis(a.local(primary)),
            b => b,
        }
    }

    /// An axis bind as it's read: the `default` axis for [`Bind::Default`] or a bind that
    /// isn't an axis, `None` when unset.
    pub fn resolve_axis(self, default: Option<Axis>, primary: Option<DeviceId>) -> Option<Axis> {
        match self {
            Bind::Axis(a) => Some(a.local(primary)),
            Bind::Unset => None,
            _ => default,
        }
    }

    /// The device it's on, if any.
    pub fn source(self) -> Option<Source> {
        match self {
            Bind::Button(s, _) => Some(s),
            Bind::Axis(a) => Some(a.source),
            _ => None,
        }
    }

    /// Whether it's held now: an axis past half way.
    pub fn held<D: Device>(self, i: &Inputs<D>) -> bool {
        match self {
            Bind::Unset | Bind::Default => false,
            Bind::Button(source, Input::Button(b)) => i
                .state(source)
                .and_then(|s| s.buttons().get(b).copied())
                .unwrap_or(false),
            Bind::Button(source, Input::Pov(bit)) => {
                i.state(source).is_some_and(|s| s.pov() & bit != 0)
            }
            Bind::Axis(a) => a.pressed(i).is_some_and(|v| v > 0.5),
            Bind::Key(code) => (i.key)(code),
        }
    }
}

/// How an action's input acts ([`crate::gesture`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// While it's held; a tap instead if the same input also has a hold or a double tap.
    Press,
    /// Once held past the hold time, until it's let go.
    Hold,
    /// The second of two taps within the double-tap window.
    Double,
}

/// An action's bind: its input, how that input acts, and whether it's in the modifier's layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trigger {
    pub input: Bind,
    pub kind: Kind,
    /// Pressed while the modifier is held ([`crate::gesture`]).
    pub modded: bool,
}

const MOD_PREFIX: &str = "Mod + ";

/// `text` without the case-insensitive `prefix` (and the spaces after it), if it starts with it.
fn strip_prefix_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| text[prefix.len()..].trim_start())
}

impl Trigger {
    /// A plain press of `input`.
    pub const fn press(input: Bind) -> Self {
        Trigger {
            input,
            kind: Kind::Press,
            modded: false,
        }
    }

    /// The trigger in `text`; a bind with no prefix is a plain press.
    pub fn parse(text: &str, words: &Words) -> Self {
        let text = text.trim();
        let (modded, text) =
            match strip_prefix_ci(text, "mod +").or_else(|| strip_prefix_ci(text, "mod+")) {
                Some(rest) => (true, rest),
                None => (false, text),
            };
        let (kind, text) = if let Some(rest) = strip_prefix_ci(text, "hold:") {
            (Kind::Hold, rest)
        } else if let Some(rest) = strip_prefix_ci(text, "double:") {
            (Kind::Double, rest)
        } else {
            (Kind::Press, text)
        };
        Trigger {
            input: Bind::parse(text, words),
            kind,
            modded,
        }
    }

    /// The text the row shows and the setting keeps, naming the device `name`. An unset bind has
    /// no prefix.
    pub fn text_named(self, name: Option<&str>, words: &Words) -> String {
        let kind = match self.kind {
            Kind::Press => "",
            Kind::Hold => "Hold: ",
            Kind::Double => "Double: ",
        };
        let modded = if self.modded { MOD_PREFIX } else { "" };
        match self.input {
            Bind::Unset => words.unset.into(),
            input => format!("{modded}{kind}{}", input.text_named(name, words)),
        }
    }

    /// The text without the device's name.
    pub fn text(self, words: &Words) -> String {
        self.text_named(None, words)
    }

    /// Whether the row takes it: its input, and a kind or the modifier only where the row binds
    /// gestures.
    pub fn fits(self, accepts: Accepts) -> bool {
        self.input.fits(accepts) && (self.plain() || accepts.has(Accepts::GESTURE))
    }

    /// A plain press, no kind and not in the modifier's layer.
    pub fn plain(self) -> bool {
        self.kind == Kind::Press && !self.modded
    }

    /// The trigger as it's read: its input resolved ([`Bind::resolve`]).
    pub fn resolve(self, default: Option<usize>, primary: Option<DeviceId>) -> Self {
        Trigger {
            input: self.input.resolve(default, primary),
            ..self
        }
    }
}

/// A device's state while listening: since when it's read, and where its axes rest.
struct Seen {
    source: Source,
    ticks: u32,
    rest: [i32; 8],
}

/// A row listening for its bind: each tick it compares the inputs with the last tick's, so it
/// takes an input that goes down, not one already held, and an axis that moves far from where
/// it rested when listening started.
pub struct Listener<D> {
    last: Vec<(Source, D)>,
    seen: Vec<Seen>,
    /// Keys, only while a row that takes keys listens (reading them all costs a call each).
    keys: Option<Vec<bool>>,
}

impl<D> Default for Listener<D> {
    fn default() -> Self {
        Listener {
            last: Vec::new(),
            seen: Vec::new(),
            keys: None,
        }
    }
}

impl<D: Device> Listener<D> {
    /// Read the inputs this tick while a row taking `accepts` listens (`None`: no row does).
    /// Returns the input just pressed or moved, named by `primary` (the main device's IDs, if
    /// it's open) when it's the main device's own, so the text holds the IDs.
    pub fn update(
        &mut self,
        i: &Inputs<D>,
        accepts: Option<Accepts>,
        primary: Option<DeviceId>,
    ) -> Option<Bind> {
        let Some(accepts) = accepts else {
            *self = Listener::default();
            return None;
        };
        let primary_only = accepts.has(Accepts::PRIMARY);
        let now: Vec<(Source, D)> = i
            .primary
            .map(|s| (Source::Primary, s.clone()))
            .into_iter()
            .chain(
                i.devices
                    .iter()
                    .filter(|_| !primary_only)
                    .map(|(id, s)| (Source::Device(*id), s.clone())),
            )
            .collect();
        for (source, state) in &now {
            match self.seen.iter_mut().find(|s| s.source == *source) {
                Some(s) => {
                    s.ticks += 1;
                    if s.ticks == SETTLE_TICKS {
                        s.rest = state.axes();
                    }
                }
                None => self.seen.push(Seen {
                    source: *source,
                    ticks: 1,
                    rest: state.axes(),
                }),
            }
        }
        let keys = accepts.has(Accepts::KEY).then(|| {
            (FIRST_KEY..=LAST_KEY)
                .map(|k| (i.key)(k))
                .collect::<Vec<_>>()
        });
        let pressed = self.pressed(&now, keys.as_deref(), accepts);
        self.last = now;
        self.keys = keys;
        pressed.map(|b| match b {
            Bind::Button(Source::Primary, input) => {
                Bind::Button(primary.map_or(Source::Primary, Source::Device), input)
            }
            Bind::Axis(a) if a.source == Source::Primary => Bind::Axis(Axis {
                source: primary.map_or(Source::Primary, Source::Device),
                ..a
            }),
            b => b,
        })
    }

    fn pressed(
        &self,
        now: &[(Source, D)],
        keys: Option<&[bool]>,
        accepts: Accepts,
    ) -> Option<Bind> {
        for (source, state) in now {
            let Some((_, before)) = self.last.iter().find(|(s, _)| s == source) else {
                continue;
            };
            if accepts.has(Accepts::BUTTON)
                && let Some(b) = state
                    .buttons()
                    .iter()
                    .zip(before.buttons())
                    .position(|(&now, &before)| now && !before)
            {
                return Some(Bind::Button(*source, Input::Button(b)));
            }
            if accepts.has(Accepts::POV) {
                let down = state.pov() & !before.pov();
                if let Some(&(bit, _)) = POV_NAMES.iter().find(|(bit, _)| down & bit != 0) {
                    return Some(Bind::Button(*source, Input::Pov(bit)));
                }
            }
            if accepts.has(Accepts::AXIS)
                && let Some(seen) = self
                    .seen
                    .iter()
                    .find(|s| s.source == *source && s.ticks > SETTLE_TICKS)
                && let Some((index, moved)) = state
                    .axes()
                    .iter()
                    .zip(seen.rest)
                    .map(|(&now, rest)| now - rest)
                    .enumerate()
                    .find(|(_, moved)| moved.abs() > AXIS_MOVE)
            {
                return Some(Bind::Axis(Axis {
                    source: *source,
                    index,
                    positive: moved > 0,
                }));
            }
        }
        let (now, before) = (keys?, self.keys.as_deref()?);
        now.iter()
            .zip(before)
            .position(|(&now, &before)| now && !before)
            .map(|k| Bind::Key(FIRST_KEY + k as u16))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G923: DeviceId = DeviceId {
        vid: 0x046D,
        pid: 0xC26E,
    };
    const BOX: DeviceId = DeviceId {
        vid: 0x346E,
        pid: 0x0021,
    };
    use crate::device::Snapshot;

    /// Dryverpunk's words, which its saved settings use.
    const W: Words = Words {
        default: "Profile (Click to bind)",
        unset: "Unset (Click to bind)",
        primary: "wheel",
    };

    const LEVER: Accepts = Accepts::AXIS.or(Accepts::BUTTON);
    const STEERING: Accepts = Accepts::AXIS.or(Accepts::PRIMARY);

    fn state(held: &[usize]) -> Snapshot {
        let mut s = Snapshot {
            axes: [0; 8],
            pov: 0,
            buttons: vec![false; 128],
        };
        for &b in held {
            s.buttons[b] = true;
        }
        s
    }

    fn no_key(_: u16) -> bool {
        false
    }

    #[test]
    fn text_round_trips_and_parsing_goes_by_the_ids() {
        for bind in [
            Bind::Unset,
            Bind::Default,
            Bind::Button(Source::Device(G923), Input::Button(15)),
            Bind::Button(Source::Device(BOX), Input::Pov(pov::LEFT)),
            Bind::Button(Source::Primary, Input::Button(3)),
            Bind::Axis(Axis {
                source: Source::Device(BOX),
                index: 6,
                positive: false,
            }),
            Bind::Axis(Axis {
                source: Source::Primary,
                index: 0,
                positive: true,
            }),
            Bind::Key(0x20),
            Bind::Key(0x74),
            Bind::Key(0xBA),
        ] {
            assert_eq!(Bind::parse(&bind.text(&W), &W), bind, "{}", bind.text(&W));
            let named = bind.text_named(Some("Wheel (SGP) Shifter, a very long name indeed"), &W);
            assert_eq!(Bind::parse(&named, &W), bind, "{named}");
            assert!(named.len() <= MAX_TEXT as usize, "{named}");
        }
        assert_eq!(Bind::Unset.text(&W), W.unset);
        assert_eq!(Bind::Default.text(&W), W.default);
        assert_eq!(
            Bind::Button(Source::Device(G923), Input::Button(15)).text_named(Some("G923"), &W),
            "D-input: G923 (046D:C26E) button 15"
        );
        assert_eq!(
            Bind::Axis(Axis {
                source: Source::Device(BOX),
                index: 1,
                positive: true
            })
            .text_named(Some("Pedals"), &W),
            "Axis: Pedals (346E:0021) Y+"
        );
        assert_eq!(Bind::Key(0x20).text(&W), "Key: Space");
        // Typed by hand: case and spaces don't matter; anything else is unset.
        assert_eq!(
            Bind::parse(" d-INPUT : x (346e:0021)  BUTTON 3 ", &W),
            Bind::Button(Source::Device(BOX), Input::Button(3))
        );
        assert_eq!(Bind::parse("key: left shift", &W), Bind::Key(0xA0));
        assert_eq!(Bind::parse("profile", &W), Bind::Default);
        assert_eq!(Bind::parse("D-input: 15", &W), Bind::Unset);
        assert_eq!(Bind::parse("Axis: (346E:0021) Y", &W), Bind::Unset);
        assert_eq!(Bind::parse("4th gear", &W), Bind::Unset);
        assert_eq!(Bind::parse("", &W), Bind::Unset);
    }

    #[test]
    fn triggers_carry_their_kind_in_the_text() {
        let input = Bind::Button(Source::Device(G923), Input::Button(15));
        for kind in [Kind::Press, Kind::Hold, Kind::Double] {
            for modded in [false, true] {
                let t = Trigger {
                    input,
                    kind,
                    modded,
                };
                assert_eq!(Trigger::parse(&t.text(&W), &W), t, "{}", t.text(&W));
                let named = t.text_named(Some("Wheel (SGP) Shifter, a very long name indeed"), &W);
                assert_eq!(Trigger::parse(&named, &W), t, "{named}");
                assert!(named.len() <= MAX_TEXT as usize, "{named}");
                assert!(t.fits(Accepts::ACTION));
                assert_eq!(t.fits(Accepts::MODIFIER), t.plain());
            }
        }
        assert_eq!(
            Trigger {
                input,
                kind: Kind::Double,
                modded: true
            }
            .text_named(Some("G923"), &W),
            "Mod + Double: D-input: G923 (046D:C26E) button 15"
        );
        // A bind with no prefix is a plain press, so saved binds read as before.
        assert_eq!(
            Trigger::parse("D-input: G923 (046D:C26E) button 15", &W),
            Trigger::press(input)
        );
        assert_eq!(
            Trigger::parse(" mod+hold:key: h", &W),
            Trigger {
                input: Bind::Key(0x48),
                kind: Kind::Hold,
                modded: true
            }
        );
        assert_eq!(Trigger::press(Bind::Unset).text(&W), W.unset);
        assert_eq!(Trigger::parse(W.default, &W), Trigger::press(Bind::Default));
    }

    #[test]
    fn profile_and_the_wheels_ids_resolve_to_the_wheel() {
        let on_wheel = Bind::Button(Source::Primary, Input::Button(22));
        assert_eq!(Bind::Default.resolve(Some(22), Some(G923)), on_wheel);
        assert_eq!(Bind::Default.resolve(None, Some(G923)), Bind::Unset);
        assert_eq!(
            Bind::Button(Source::Device(G923), Input::Button(22)).resolve(None, Some(G923)),
            on_wheel
        );
        let on_box = Bind::Button(Source::Device(BOX), Input::Button(2));
        assert_eq!(on_box.resolve(Some(22), Some(G923)), on_box);
        let profile = Axis {
            source: Source::Primary,
            index: 1,
            positive: false,
        };
        assert_eq!(
            Bind::Default.resolve_axis(Some(profile), None),
            Some(profile)
        );
        assert_eq!(Bind::Unset.resolve_axis(Some(profile), None), None);
        assert_eq!(
            Bind::Key(1).resolve_axis(Some(profile), None),
            Some(profile)
        );
    }

    #[test]
    fn binds_hold_on_their_own_device() {
        let wheel = state(&[15]);
        let mut pedals = state(&[2]);
        pedals.axes[1] = AXIS_MAX;
        pedals.pov = pov::RIGHT;
        let devices = [(BOX, pedals)];
        let space = |k: u16| k == 0x20;
        let i = Inputs {
            primary: Some(&wheel),
            devices: &devices,
            key: &space,
        };
        assert!(Bind::Button(Source::Primary, Input::Button(15)).held(&i));
        assert!(!Bind::Button(Source::Primary, Input::Button(2)).held(&i));
        assert!(Bind::Button(Source::Device(BOX), Input::Button(2)).held(&i));
        assert!(!Bind::Button(Source::Device(G923), Input::Button(2)).held(&i));
        assert!(Bind::Button(Source::Device(BOX), Input::Pov(pov::RIGHT)).held(&i));
        assert!(!Bind::Button(Source::Device(BOX), Input::Pov(pov::UP)).held(&i));
        assert!(Bind::Key(0x20).held(&i));
        let up = Axis {
            source: Source::Device(BOX),
            index: 1,
            positive: true,
        };
        assert_eq!(up.pressed(&i), Some(1.0));
        assert!(Bind::Axis(up).held(&i));
        let down = Axis {
            positive: false,
            ..up
        };
        assert_eq!(down.pressed(&i), Some(0.0));
        assert!(!Bind::Unset.held(&i) && !Bind::Default.held(&i));
    }

    #[test]
    fn rows_take_only_their_kind() {
        let button = Bind::Button(Source::Device(BOX), Input::Button(1));
        let pov = Bind::Button(Source::Device(BOX), Input::Pov(pov::UP));
        let axis = Bind::Axis(Axis {
            source: Source::Device(BOX),
            index: 0,
            positive: true,
        });
        assert!(button.fits(Accepts::ACTION) && pov.fits(Accepts::ACTION));
        assert!(Bind::Key(1).fits(Accepts::ACTION) && !axis.fits(Accepts::ACTION));
        assert!(axis.fits(LEVER) && button.fits(LEVER));
        assert!(!pov.fits(LEVER) && !Bind::Key(1).fits(LEVER));
        assert!(!axis.fits(STEERING));
        assert!(
            Bind::Axis(Axis {
                source: Source::Primary,
                index: 0,
                positive: true
            })
            .fits(STEERING)
        );
        assert!(button.fits(Accepts::BUTTON) && !pov.fits(Accepts::BUTTON));
    }

    #[test]
    fn listening_takes_what_goes_down_or_moves_far() {
        let mut l = Listener::default();
        let mut tick = |wheel: &Snapshot,
                        others: &[(DeviceId, Snapshot)],
                        accepts,
                        key: &dyn Fn(u16) -> bool| {
            let i = Inputs {
                primary: Some(wheel),
                devices: others,
                key,
            };
            l.update(&i, Some(accepts), Some(G923))
        };
        let resting = state(&[15]);
        let mut pedals = state(&[]);
        pedals.axes[2] = -AXIS_MAX;
        let quiet = [(BOX, pedals.clone())];
        // An input already held isn't taken.
        for _ in 0..=SETTLE_TICKS {
            assert_eq!(tick(&resting, &quiet, Accepts::ACTION, &no_key), None);
        }
        // The wheel's own input names the wheel's IDs.
        assert_eq!(
            tick(&state(&[15, 4]), &quiet, Accepts::ACTION, &no_key),
            Some(Bind::Button(Source::Device(G923), Input::Button(4)))
        );
        // Held across ticks: taken once.
        assert_eq!(
            tick(&state(&[15, 4]), &quiet, Accepts::ACTION, &no_key),
            None
        );
        let mut pressed = pedals.clone();
        pressed.buttons[7] = true;
        assert_eq!(
            tick(&resting, &[(BOX, pressed)], Accepts::ACTION, &no_key),
            Some(Bind::Button(Source::Device(BOX), Input::Button(7)))
        );
        assert_eq!(
            tick(&resting, &quiet, Accepts::ACTION, &|k| k == 0x51),
            Some(Bind::Key(0x51))
        );
        // A row that takes no keys doesn't see them; the mouse buttons are never taken.
        assert_eq!(
            tick(&resting, &quiet, Accepts::BUTTON, &|k| k == 0x52),
            None
        );
        assert_eq!(tick(&resting, &quiet, Accepts::ACTION, &|k| k <= 6), None);
        // An axis: a small move isn't taken, a far one is, with its direction.
        let mut a_bit = pedals.clone();
        a_bit.axes[2] = -AXIS_MAX + 1000;
        assert_eq!(tick(&resting, &[(BOX, a_bit)], LEVER, &no_key), None);
        let mut pressed = pedals.clone();
        pressed.axes[2] = 0;
        assert_eq!(
            tick(&resting, &[(BOX, pressed.clone())], LEVER, &no_key),
            Some(Bind::Axis(Axis {
                source: Source::Device(BOX),
                index: 2,
                positive: true
            }))
        );
        // The steering row takes the wheel alone.
        let mut turned = resting.clone();
        turned.axes[0] = -20000;
        assert_eq!(
            tick(&turned, &[(BOX, pressed)], STEERING, &no_key),
            Some(Bind::Axis(Axis {
                source: Source::Device(G923),
                index: 0,
                positive: false
            }))
        );
    }

    #[test]
    fn a_device_just_opened_settles_before_its_axes_count() {
        let mut l = Listener::default();
        let wheel = state(&[]);
        let mut tick = |pedals: &Snapshot| {
            let devices = [(BOX, pedals.clone())];
            let i = Inputs {
                primary: Some(&wheel),
                devices: &devices,
                key: &no_key,
            };
            l.update(&i, Some(LEVER), None)
        };
        // Every axis reads 0 until the first report, then rests at the low end.
        assert_eq!(tick(&state(&[])), None);
        let mut rest = state(&[]);
        rest.axes = [-AXIS_MAX; 8];
        for _ in 0..SETTLE_TICKS {
            assert_eq!(tick(&rest), None);
        }
        let mut pulled = rest.clone();
        pulled.axes[3] = AXIS_MAX;
        assert_eq!(
            tick(&pulled),
            Some(Bind::Axis(Axis {
                source: Source::Device(BOX),
                index: 3,
                positive: true
            }))
        );
        // No row listening: forgotten.
        let i: Inputs<Snapshot> = Inputs {
            primary: None,
            devices: &[],
            key: &no_key,
        };
        assert_eq!(l.update(&i, None, None), None);
        assert!(l.seen.is_empty());
    }

    #[test]
    fn the_words_are_the_applications() {
        let p = Words::PLAIN;
        let on_primary = Bind::Button(Source::Primary, Input::Button(3));
        assert_eq!(on_primary.text(&p), "D-input: primary button 3");
        assert_eq!(on_primary.text(&W), "D-input: wheel button 3");
        assert_eq!(Bind::parse("D-input: primary button 3", &p), on_primary);
        assert_eq!(Bind::parse("D-input: primary button 3", &W), Bind::Unset);
        assert_eq!(Bind::Default.text(&p), "Default");
        assert_eq!(Bind::parse("default", &p), Bind::Default);
        assert_eq!(Bind::parse("Profile", &W), Bind::Default);
        assert_eq!(Bind::parse("Profile", &p), Bind::Unset);
        assert_eq!(Trigger::press(Bind::Unset).text(&p), "Unset");
    }
}
