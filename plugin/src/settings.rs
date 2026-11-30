//! Settings (docs/settings.md): values the CET settings window changes, saved by the CET mod
//! in `settings.txt`. The plugin is the source of truth for what exists: one list below
//! generates the [`Settings`] struct, its defaults and the schema the window builds its
//! controls from (`Dryverpunk_SettingsSchema`). The window sends `key=value` lines
//! (`Dryverpunk_SetSettings`) when it loads and on every change.
//!
//! The defaults are the values the code used before they were settings, so without the CET
//! mod the plugin behaves as before. To add a setting, add a line here and read it where it's
//! used; the window picks it up from the schema.

use std::sync::RwLock;

/// A setting's kind and range, for the schema and clamping.
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Float {
        min: f32,
        max: f32,
    },
    Int {
        min: i32,
        max: i32,
    },
    Bool,
    /// One of the names, stored as its index.
    Choice(&'static [&'static str]),
}

/// One setting's description, as the CET window sees it.
pub struct Def {
    pub key: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub help: &'static str,
}

/// Rust types for a setting's kind, so the list can stay one line per setting.
macro_rules! setting_type {
    (Float) => {
        f32
    };
    (Int) => {
        i32
    };
    (Bool) => {
        bool
    };
    (Choice) => {
        i32
    };
}

macro_rules! settings {
    ($( $field:ident : $kind:ident $({ $($range:tt)* })? = $default:expr,
        $key:literal, $group:literal, $label:literal, $help:literal; )*) => {
        /// The current settings (see the module doc).
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Settings {
            $( pub $field: setting_type!($kind), )*
        }

        impl Default for Settings {
            fn default() -> Self {
                Settings { $( $field: $default, )* }
            }
        }

        /// Every setting, in window order.
        pub const SCHEMA: &[Def] = &[
            $( Def {
                key: $key,
                group: $group,
                label: $label,
                kind: settings!(@kind $kind $({ $($range)* })?),
                help: $help,
            }, )*
        ];

        impl Settings {
            /// Set one value by key from text (clamped to its range). Errors name the key.
            fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
                match key {
                    $( $key => {
                        let def = SCHEMA.iter().find(|d| d.key == key).expect("schema has every key");
                        self.$field = parse(def, value).ok_or_else(|| format!("{key}: bad value \"{value}\""))?.into_value();
                        Ok(())
                    } )*
                    _ => Err(format!("{key}: unknown setting")),
                }
            }

            /// Each value as text, in schema order (the schema's default column).
            fn values(&self) -> Vec<String> {
                vec![ $( Value::from(self.$field).text(), )* ]
            }
        }
    };
    (@kind Float { $min:expr, $max:expr }) => { Kind::Float { min: $min, max: $max } };
    (@kind Int { $min:expr, $max:expr }) => { Kind::Int { min: $min, max: $max } };
    (@kind Bool) => { Kind::Bool };
    (@kind Choice { $($name:literal),* }) => { Kind::Choice(&[$($name),*]) };
}

settings! {
    wheel_rotation_deg: Float { 0.0, 3600.0 } = 0.0,
        "wheel.rotation_deg", "Wheel", "Rotation, degrees lock to lock (0 = profile)",
        "The wheel's full rotation as its driver reports it (G HUB's operating range). Below 90 uses the wheel profile's value.";
    steer_axis: Int { -1, 7 } = -1,
        "wheel.steer_axis", "Wheel", "Steering axis (-1 = profile)",
        "0..7 = X, Y, Z, Rx, Ry, Rz, slider 0, slider 1. -1 uses the wheel profile's axis.";
    throttle_axis: Int { -1, 7 } = -1,
        "wheel.throttle_axis", "Wheel", "Throttle axis (-1 = profile)",
        "0..7 = X, Y, Z, Rx, Ry, Rz, slider 0, slider 1. -1 uses the wheel profile's axis.";
    brake_axis: Int { -1, 7 } = -1,
        "wheel.brake_axis", "Wheel", "Brake axis (-1 = profile)",
        "0..7 = X, Y, Z, Rx, Ry, Rz, slider 0, slider 1. -1 uses the wheel profile's axis.";
    clutch_axis: Int { -1, 7 } = -1,
        "wheel.clutch_axis", "Wheel", "Clutch axis (-1 = profile)",
        "0..7 = X, Y, Z, Rx, Ry, Rz, slider 0, slider 1. -1 uses the wheel profile's axis.";
    invert_pedals: Bool = false,
        "wheel.invert_pedals", "Wheel", "Invert pedals",
        "Flip the profile's pedal direction (for pedals that read low when released).";
    invert_force: Bool = false,
        "wheel.invert_force", "Wheel", "Invert force direction",
        "Flip the profile's force sign: use it if the wheel pushes away from center (F10 should push left, F11 right).";
    shifter_reverse_button: Int { -1, 120 } = -1,
        "wheel.shifter_reverse_button", "Wheel", "Shifter reverse button (-1 = profile)",
        "The H-shifter's reverse button; gears 1-6 are the next six buttons. Button numbers as the plugin log shows them.";
    handbrake_button: Int { -1, 127 } = -1,
        "wheel.handbrake_button", "Wheel", "Handbrake button (-1 = profile)",
        "The wheel button that holds the game's handbrake key (Space).";
    rev_lights: Bool = true,
        "wheel.rev_lights", "Wheel", "Rev lights",
        "Light the G923 (Xbox edition) rev LEDs from the engine RPM, over HID++. Turn off if G HUB fights it.";
    input_mode: Choice { "off", "xinput", "direct" } = 2,
        "input.mode", "Input", "Input mode",
        "How the wheel reaches the game: off (keyboard/pad only), xinput (as Xbox controller 0) or direct (written into the car; the default).";
    steer_range_deg: Float { 90.0, 3600.0 } = 540.0,
        "steer.range_deg", "Steering", "Steering range, degrees lock to lock",
        "Wheel rotation that turns the car's wheels from full left to full right. The soft-lock wall sits at its ends (direct mode).";
    steer_curve: Float { 1.0, 3.0 } = 1.4,
        "steer.curve", "Steering", "Steering curve (1 = linear)",
        "Direct mode sends wheel^(1/curve): above 1 turns more near center.";
    xinput_deadzone: Float { 0.0, 0.5 } = 0.24,
        "steer.xinput_deadzone", "Steering", "XInput stick deadzone compensation",
        "XInput mode only: the game's stick deadzone that the smallest wheel movement skips past.";
    ffb_gain: Float { 0.0, 1.0 } = 0.8,
        "ffb.gain", "Force feedback", "Master gain",
        "Scales the force from the FFB model (not the soft-lock wall or impact jolts).";
    ffb_min_force: Float { 0.0, 0.2 } = 0.04,
        "ffb.min_force", "Force feedback", "Minimum force",
        "Lifts small forces past the wheel's weak zone near center (0 = off). It ramps in through center, so raising it doesn't add a step on the straight.";
    ffb_engine_buzz: Float { 0.0, 2.0 } = 1.0,
        "ffb.engine_buzz", "Force feedback", "Engine buzz strength (0 = off)",
        "A faint vibration that rises in strength and pitch with RPM; 1 = the designed level. Plays when no other cue does, or over a lighter road texture. The Engine buzz switch below also turns it off.";
    ffb_shift_kick: Float { 0.0, 2.0 } = 1.0,
        "ffb.shift_kick", "Force feedback", "Gear shift kick (0 = off)",
        "A short pulse on each gear change while moving; 1 = the designed level.";
    strict_clutch: Bool = false,
        "gearbox.strict_clutch", "Gearbox", "Strict clutch",
        "No automatic clutch: braking to a stop in gear without the clutch stalls (until you press the clutch, pick neutral or let go of the brake), and a gear stalls below its full minimum speed instead of the stall share of it.";
    clutch_bite: Float { 0.05, 0.95 } = 0.5,
        "gearbox.clutch_bite", "Gearbox", "Clutch pedal counts as in past",
        "Clutch pedal travel (0..1) past which the gear is disengaged.";
    stall_share: Float { 0.0, 1.0 } = 0.5,
        "gearbox.stall_share", "Gearbox", "Stall share of the gear's minimum speed",
        "Without strict clutch, a gear stalls below this share of its minimum speed.";
    hud_ffb: Bool = true,
        "hud.ffb", "HUD", "FFB meter",
        "In-game widget while driving: the left/right push and its parts, the vibration and its cue, the spring, damper and friction levels and the safety gate.";
    hud_drivetrain: Bool = true,
        "hud.drivetrain", "HUD", "Drivetrain",
        "In-game widget while driving: gear, RPM, stall and the pedals.";
    hud_wheel: Bool = true,
        "hud.wheel", "HUD", "Steering wheel",
        "In-game widget while driving: a wheel at the bottom center that turns with the rim, with the car's front wheel angle.";
    hud_scale: Float { 0.5, 2.0 } = 1.0,
        "hud.scale", "HUD", "Widget scale",
        "Size of the in-game widgets.";
    debug: Bool = false,
        "debug.enabled", "Debug", "Debug tools",
        "Developer tools: recording (F6: the CSV and the memory scan together), the memory scan and poke, the method dump, drive model and plots in the Dryverpunk window, the export telemetry window, and the triage and wheel preset files. Off, none of them run or write files.";
}

/// A parsed value.
enum Value {
    Float(f32),
    Int(i32),
    Bool(bool),
}

impl Value {
    fn text(&self) -> String {
        match self {
            Value::Float(v) => format!("{v}"),
            Value::Int(v) => v.to_string(),
            Value::Bool(v) => String::from(if *v { "1" } else { "0" }),
        }
    }

    fn into_value<T: FromValue>(self) -> T {
        T::from_value(self)
    }
}

impl From<f32> for Value {
    fn from(v: f32) -> Self {
        Value::Float(v)
    }
}
impl From<i32> for Value {
    fn from(v: i32) -> Self {
        Value::Int(v)
    }
}
impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Value::Bool(v)
    }
}

trait FromValue {
    fn from_value(v: Value) -> Self;
}
impl FromValue for f32 {
    fn from_value(v: Value) -> Self {
        match v {
            Value::Float(f) => f,
            Value::Int(i) => i as f32,
            Value::Bool(b) => b as i32 as f32,
        }
    }
}
impl FromValue for i32 {
    fn from_value(v: Value) -> Self {
        match v {
            Value::Int(i) => i,
            Value::Float(f) => f.round() as i32,
            Value::Bool(b) => b as i32,
        }
    }
}
impl FromValue for bool {
    fn from_value(v: Value) -> Self {
        match v {
            Value::Bool(b) => b,
            Value::Int(i) => i != 0,
            Value::Float(f) => f != 0.0,
        }
    }
}

/// Parse `text` for a setting and clamp it to the setting's range. A decimal comma (from a
/// locale) reads as a point; a choice accepts its index or its name.
fn parse(def: &Def, text: &str) -> Option<Value> {
    let text = text.trim().replace(',', ".");
    let number = || text.parse::<f32>().ok().filter(|v| v.is_finite());
    Some(match def.kind {
        Kind::Float { min, max } => Value::Float(number()?.clamp(min, max)),
        Kind::Int { min, max } => Value::Int((number()?.round() as i32).clamp(min, max)),
        Kind::Bool => Value::Bool(match text.as_str() {
            "1" | "true" => true,
            "0" | "false" => false,
            _ => return None,
        }),
        Kind::Choice(names) => {
            let index = match names.iter().position(|n| *n == text) {
                Some(i) => i as i32,
                None => number()?.round() as i32,
            };
            Value::Int(index.clamp(0, names.len() as i32 - 1))
        }
    })
}

static SETTINGS: RwLock<Option<Settings>> = RwLock::new(None);

/// The current settings (the defaults until the CET mod sends some).
pub fn get() -> Settings {
    SETTINGS
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .unwrap_or_default()
}

/// Apply `key=value` lines to `settings`. Unknown keys and bad values are skipped and
/// reported, one per line; the rest still apply.
fn apply_to(settings: &mut Settings, text: &str) -> String {
    let mut errors = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        match line.split_once('=') {
            Some((key, value)) => {
                if let Err(e) = settings.set(key.trim(), value) {
                    errors.push(e);
                }
            }
            None => errors.push(format!("not key=value: \"{line}\"")),
        }
    }
    errors.join("\n")
}

/// `Dryverpunk_SetSettings`: apply `key=value` lines to the current settings. Returns the
/// errors, or "" when everything applied.
pub fn apply(text: &str) -> String {
    let mut lock = SETTINGS.write().unwrap_or_else(|e| e.into_inner());
    let mut settings = lock.unwrap_or_default();
    let errors = apply_to(&mut settings, text);
    *lock = Some(settings);
    errors
}

/// `Dryverpunk_SettingsSchema`: one line per setting,
/// `key|group|label|kind|default|min|max|choices|help` (choices comma-separated; empty
/// fields where they don't apply).
pub fn schema() -> String {
    let defaults = Settings::default().values();
    SCHEMA
        .iter()
        .zip(defaults)
        .map(|(d, default)| {
            let (kind, min, max, choices) = match d.kind {
                Kind::Float { min, max } => {
                    ("float", min.to_string(), max.to_string(), String::new())
                }
                Kind::Int { min, max } => ("int", min.to_string(), max.to_string(), String::new()),
                Kind::Bool => ("bool", String::new(), String::new(), String::new()),
                Kind::Choice(names) => ("choice", String::new(), String::new(), names.join(",")),
            };
            format!(
                "{}|{}|{}|{kind}|{default}|{min}|{max}|{choices}|{}",
                d.key, d.group, d.label, d.help
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_old_constants() {
        let s = Settings::default();
        assert_eq!(s.ffb_gain, 0.8);
        assert_eq!(s.steer_range_deg, 540.0);
        assert_eq!(s.input_mode, 2);
    }

    #[test]
    fn applies_clamps_and_reports() {
        let mut s = Settings::default();
        let errors = apply_to(
            &mut s,
            "ffb.gain=0,5\nsteer.range_deg=5000\nwheel.invert_force=1\ninput.mode=xinput\nnope=1\nwheel.steer_axis=abc\n",
        );
        assert_eq!(s.ffb_gain, 0.5);
        assert_eq!(s.steer_range_deg, 3600.0);
        assert!(s.invert_force);
        assert_eq!(s.input_mode, 1);
        assert_eq!(s.steer_axis, -1);
        assert_eq!(errors.lines().count(), 2);
        assert!(errors.contains("nope"));
    }

    #[test]
    fn schema_has_one_line_per_setting_with_nine_fields() {
        let text = schema();
        assert_eq!(text.lines().count(), SCHEMA.len());
        for line in text.lines() {
            assert_eq!(line.split('|').count(), 9, "{line}");
        }
        assert!(text.contains("input.mode|Input|Input mode|choice|2|||off,xinput,direct|"));
    }
}
