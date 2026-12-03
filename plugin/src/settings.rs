//! Settings (docs/using/settings.md): values set on the Dryverpunk page of Mod Settings in the game
//! menu, which saves them. The plugin is the source of truth for what exists: one list below
//! generates the [`Settings`] struct and its defaults, and (as a test, `task settings:reds`)
//! the page, `redscript/dryverpunk/settings.reds`. The page sends `key=value` lines
//! (`Dryverpunk_SetNativeSettings`) at start and after every change.
//!
//! To add a setting, add a line here, read it where it's used, and run `task settings:reds`.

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
    /// A keyboard key as its Windows virtual-key code, 0 for none. On the page it's an
    /// `EInputKey` key binding, whose keyboard values are the same codes.
    Key,
}

/// One setting's description. Read by the Mod Settings page generator (`reds`, run as a
/// test), so outside tests only the key and kind are used.
#[cfg_attr(not(test), allow(dead_code))]
pub struct Def {
    pub key: &'static str,
    /// The Rust field name, also the variable name on the Mod Settings page (`reds`).
    pub field: &'static str,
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
    (Key) => {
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
                field: stringify!($field),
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

            /// Each value as text, in schema order (the page generator's defaults).
            #[cfg_attr(not(test), allow(dead_code))]
            fn values(&self) -> Vec<String> {
                vec![ $( Value::from(self.$field).text(), )* ]
            }

            /// One value as text, by key; `None` for an unknown key.
            fn value_of(&self, key: &str) -> Option<String> {
                match key {
                    $( $key => Some(Value::from(self.$field).text()), )*
                    _ => None,
                }
            }
        }
    };
    (@kind Float { $min:expr, $max:expr }) => { Kind::Float { min: $min, max: $max } };
    (@kind Int { $min:expr, $max:expr }) => { Kind::Int { min: $min, max: $max } };
    (@kind Bool) => { Kind::Bool };
    (@kind Choice { $($name:literal),* }) => { Kind::Choice(&[$($name),*]) };
    (@kind Key) => { Kind::Key };
}

settings! {
    enabled: Bool = true,
        "general.enabled", "General", "Enable Dryverpunk",
        "Master switch. Off, Dryverpunk does nothing to the game: no force feedback, no wheel input (the game's own controls apply), no wheel buttons, no manual gearbox (the automatic is unblocked), no HUD, no rev lights and no handbrake lever or separate pedals. Your other settings are kept.";
    ffb_on: Bool = true,
        "ffb.enabled", "Force feedback", "Enable force feedback",
        "Off, no force goes to the wheel at all (every effect, the centering and the engine buzz), while the wheel still steers and the pedals work. The same as the FFB on/off button, but saved.";
    gearbox_manual: Bool = false,
        "gearbox.manual", "Gearbox", "Manual gearbox",
        "The H-shifter's or the paddles' gear is written into the transmission and the game's automatic is blocked (the CET mod sets the game option Vehicle/BlockChangeGear; the plugin's gearbox only runs once that worked).";
    shift_mode: Choice { "shifter", "paddles", "both" } = 2,
        "gearbox.shift_mode", "Gearbox", "Shift with",
        "Manual gearbox only. Paddles step R, N, 1, 2, ... (R only near a stop) and need no clutch. Both: moving the H-shifter sets the gear, and the paddles go on from there. With H-shifter only, the paddles are the pad's bumpers.";
    strict_clutch: Bool = false,
        "gearbox.strict_clutch", "Gearbox", "Strict clutch",
        "No automatic clutch: braking to a stop in gear without the clutch stalls (until you press the clutch, pick neutral or let go of the brake), and a gear stalls below its full minimum speed instead of the stall share of it.";
    clutch_bite: Float { 0.05, 0.95 } = 0.5,
        "gearbox.clutch_bite", "Gearbox", "Clutch pedal counts as in past",
        "Clutch pedal travel (0..1) past which the gear is disengaged.";
    stall_share: Float { 0.0, 1.0 } = 0.5,
        "gearbox.stall_share", "Gearbox", "Stall share of the gear's minimum speed",
        "Without strict clutch, a gear stalls below this share of its minimum speed.";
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
    ffb_centering: Float { 0.0, 2.0 } = 1.0,
        "ffb.centering", "Force feedback", "High-speed centering (0 = off)",
        "A pull back to center from the wheel's position above 10 m/s (full by 20 m/s); 1 = the designed level.";
    ffb_centering_damper: Float { 0.0, 3.0 } = 1.0,
        "ffb.centering_damper", "Force feedback", "High-speed damper (0 = off)",
        "Drag against how fast the wheel turns, above 10 m/s (full by 20 m/s), so a released wheel settles at center instead of swinging past it; 1 = the designed level. Raise it if the wheel still swings, lower it if steering feels sluggish.";
    ffb_device_rate: Choice { "low_250", "normal_500", "high_1000" } = 1,
        "ffb.device_rate", "Force feedback", "Wheel update rate",
        "Updates per second: how often the plugin reads the wheel and sends it the force, apart from the game's frame rate. 500 is the default; 250 for slower machines (still several times the frame rate). The plugin log shows how busy the wheel thread is.";
    ffb_mass_weight: Float { 0.0, 1.0 } = 0.5,
        "ffb.mass_weight", "Force feedback", "Steering weight by car mass (0 = off)",
        "Heavier cars steer heavier: the cornering weight, centering, damper and friction scale with the car's mass against a 1,500 kg car. At 0.5 a 1,930 kg car is about 13% heavier and a 960 kg one 20% lighter; limited to 0.7-1.4 times. Not on motorcycles.";
    fx_aligning: Bool = true,
        "ffb.fx.aligning", "Force feedback effects", "Aligning torque (cornering weight)",
        "On/off, for testing effects one at a time.";
    fx_soft_lock: Bool = true,
        "ffb.fx.soft_lock", "Force feedback effects", "Soft lock wall",
        "On/off, for testing effects one at a time.";
    fx_impact: Bool = true,
        "ffb.fx.impact", "Force feedback effects", "Impact jolt",
        "On/off, for testing effects one at a time.";
    fx_spring: Bool = true,
        "ffb.fx.spring", "Force feedback effects", "Centering spring",
        "On/off, for testing effects one at a time.";
    fx_damper: Bool = true,
        "ffb.fx.damper", "Force feedback effects", "Damper",
        "On/off, for testing effects one at a time.";
    fx_friction: Bool = true,
        "ffb.fx.friction", "Force feedback effects", "Friction",
        "On/off, for testing effects one at a time.";
    fx_front_buzz: Bool = true,
        "ffb.fx.front_buzz", "Force feedback effects", "Front grip buzz",
        "On/off, for testing effects one at a time.";
    fx_rear_rumble: Bool = true,
        "ffb.fx.rear_rumble", "Force feedback effects", "Rear slide rumble",
        "On/off, for testing effects one at a time.";
    fx_wheelspin: Bool = true,
        "ffb.fx.wheelspin", "Force feedback effects", "Wheelspin buzz",
        "On/off, for testing effects one at a time.";
    fx_thump: Bool = true,
        "ffb.fx.thump", "Force feedback effects", "Impact thump",
        "On/off, for testing effects one at a time.";
    fx_road: Bool = true,
        "ffb.fx.road", "Force feedback effects", "Road texture",
        "On/off, for testing effects one at a time.";
    fx_stall: Bool = true,
        "ffb.fx.stall", "Force feedback effects", "Stall shudder",
        "On/off, for testing effects one at a time.";
    fx_engine: Bool = true,
        "ffb.fx.engine", "Force feedback effects", "Engine buzz",
        "On/off, for testing effects one at a time.";
    fx_shift: Bool = true,
        "ffb.fx.shift", "Force feedback effects", "Gear shift kick",
        "On/off, for testing effects one at a time.";
    fx_limiter: Bool = true,
        "ffb.fx.limiter", "Force feedback effects", "Rev limiter shudder",
        "On/off, for testing effects one at a time.";
    fx_centering: Bool = true,
        "ffb.fx.centering", "Force feedback effects", "High-speed centering",
        "On/off, for testing effects one at a time.";
    wheel_rotation_deg: Float { 0.0, 3600.0 } = 0.0,
        "wheel.rotation_deg", "Wheel", "Rotation, degrees lock to lock (0 = profile)",
        "The wheel's full rotation as its driver reports it (G HUB's operating range). Below 90 uses the wheel profile's value.";
    steer_axis: Int { -1, 7 } = -1,
        "wheel.steer_axis", "Wheel", "Steering axis (-1 = profile)",
        "In order from the lowest value: the wheel profile's axis, then X, Y, Z, Rx, Ry, Rz, slider 0, slider 1.";
    throttle_axis: Int { -1, 7 } = -1,
        "wheel.throttle_axis", "Wheel", "Throttle axis (-1 = profile)",
        "In order from the lowest value: the wheel profile's axis, then X, Y, Z, Rx, Ry, Rz, slider 0, slider 1.";
    brake_axis: Int { -1, 7 } = -1,
        "wheel.brake_axis", "Wheel", "Brake axis (-1 = profile)",
        "In order from the lowest value: the wheel profile's axis, then X, Y, Z, Rx, Ry, Rz, slider 0, slider 1.";
    clutch_axis: Int { -1, 7 } = -1,
        "wheel.clutch_axis", "Wheel", "Clutch axis (-1 = profile)",
        "In order from the lowest value: the wheel profile's axis, then X, Y, Z, Rx, Ry, Rz, slider 0, slider 1.";
    invert_pedals: Bool = false,
        "wheel.invert_pedals", "Wheel", "Invert pedals",
        "Flip the profile's pedal direction (for pedals that read low when released).";
    invert_throttle: Bool = false,
        "wheel.invert_throttle", "Wheel", "Invert throttle",
        "Flip the throttle only, on top of Invert pedals.";
    invert_brake: Bool = false,
        "wheel.invert_brake", "Wheel", "Invert brake",
        "Flip the brake only, on top of Invert pedals.";
    invert_clutch: Bool = false,
        "wheel.invert_clutch", "Wheel", "Invert clutch",
        "Flip the clutch only, on top of Invert pedals.";
    clutch_as_brake: Bool = false,
        "wheel.clutch_as_brake", "Wheel", "Clutch pedal brakes",
        "The clutch pedal brakes too (the harder-pressed of the two counts), for pedal sets where the clutch is the softer pedal. The manual gearbox then sees no clutch.";
    invert_force: Bool = false,
        "wheel.invert_force", "Wheel", "Invert force direction",
        "Flip the profile's force sign: use it if the wheel pushes away from center instead of self-centering.";
    shifter_reverse_button: Int { -1, 120 } = -1,
        "wheel.shifter_reverse_button", "Wheel", "Shifter reverse button (-1 = profile)",
        "The H-shifter's reverse button; gears 1-6 are the next six buttons. Button numbers as the plugin log shows them.";
    handbrake_button: Int { -1, 127 } = -1,
        "wheel.handbrake_button", "Wheel", "Handbrake button (-1 = profile)",
        "The wheel button that holds the game's handbrake (the pad's A button).";
    upshift_button: Int { -1, 127 } = -1,
        "wheel.upshift_button", "Wheel", "Upshift paddle button (-1 = profile)",
        "Shifts up with the manual gearbox (Gearbox: shift with), otherwise the pad's right bumper.";
    downshift_button: Int { -1, 127 } = -1,
        "wheel.downshift_button", "Wheel", "Downshift paddle button (-1 = profile)",
        "Shifts down with the manual gearbox (Gearbox: shift with), otherwise the pad's left bumper.";
    ffb_toggle_button: Int { -1, 127 } = -1,
        "wheel.ffb_toggle_button", "Wheel", "FFB on/off button (-1 = profile)",
        "Each press turns force feedback off or back on (the kill switch, like its key in the Keys group). The G923's + button.";
    gearbox_toggle_button: Int { -1, 127 } = -1,
        "wheel.gearbox_toggle_button", "Wheel", "Manual gearbox on/off button (-1 = profile)",
        "Each press turns the manual gearbox (Gearbox group) on or off. The Mod Settings page doesn't follow it: the next change on the page sends the page's value again. The G923's - button.";
    rev_lights_experimental: Bool = false,
        "wheel.rev_lights_experimental", "Wheel", "Rev lights (experimental)",
        "The wheel's rev LEDs follow the RPM, lit through the Logitech driver (G HUB must be running), and blink at the shift point. Turn off if the rim drifts, sticks off center or runs into its stop by itself.";
    input_mode: Choice { "off", "direct" } = 1,
        "input.mode", "Input", "Input mode",
        "How the wheel reaches the game: off (keyboard/pad only) or direct (written into the car; the default).";
    game_rumble: Bool = false,
        "input.game_rumble", "Input", "Pass the game's controller rumble",
        "Off: the game's rumble for Xbox controller 0 is dropped. The G923 (Xbox edition) can receive it and turn the rim by itself while driving. Turn on only to feel rumble on a separate gamepad.";
    pad_buttons: Bool = true,
        "input.pad_buttons", "Input", "Wheel buttons as pad buttons",
        "The wheel's buttons and D-pad reach the game as Xbox controller 0's buttons (whatever the input mode), so the game's gamepad controls apply: A handbrake, X horn, B exit (hold), D-pad dialogue choices, and so on.";
    steer_range_deg: Float { 90.0, 3600.0 } = 540.0,
        "steer.range_deg", "Steering", "Steering range, degrees lock to lock",
        "Wheel rotation that turns the car's wheels from full left to full right. The soft-lock wall sits at its ends (direct mode).";
    steer_curve: Float { 1.0, 3.0 } = 1.0,
        "steer.curve", "Steering", "Steering curve (1 = linear)",
        "Direct mode sends scaled^(1/curve): 1 is linear (the default, since Dryverpunk turns off useAlternativeTurnUpdate's squared steering branch); above 1 turns more near center. Ignored on cars while Match VR cabin wheel lock is active in VR.";
    lever_enabled: Bool = false,
        "handbrake.enabled", "External handbrake", "External handbrake",
        "Read a standalone USB handbrake lever as the game's handbrake, as well as the wheel's handbrake button. The plugin log lists every game controller with its VID and PID.";
    lever_vid: Int { 0, 65535 } = 0,
        "handbrake.vid", "External handbrake", "Device VID (0 = find by name)",
        "The lever's USB vendor ID as a decimal number (the log shows it). 0 picks the first controller whose name contains \"handbrake\".";
    lever_pid: Int { 0, 65535 } = 0,
        "handbrake.pid", "External handbrake", "Device PID (0 = any)",
        "The lever's USB product ID as a decimal number (the log shows it).";
    lever_axis: Int { -1, 7 } = 0,
        "handbrake.axis", "External handbrake", "Axis (-1 = button)",
        "In order from the lowest value: a button instead (the setting below, for levers in button mode), then X, Y, Z, Rx, Ry, Rz, slider 0, slider 1.";
    lever_button: Int { 0, 127 } = 0,
        "handbrake.button", "External handbrake", "Button (when axis is -1)",
        "The lever's button, for levers in button mode.";
    lever_on_at: Float { 0.05, 0.95 } = 0.3,
        "handbrake.on_at", "External handbrake", "On past",
        "Lever travel (0..1) past which the handbrake is on; it turns off 0.1 lower, so a lever at the line doesn't flicker.";
    lever_invert: Bool = false,
        "handbrake.invert", "External handbrake", "Invert lever",
        "For levers that read high when released.";
    pedals_enabled: Bool = false,
        "pedals.enabled", "Separate pedals", "Pedals on their own device",
        "Read throttle, brake and clutch from a separate USB pedal set instead of the wheel. The Wheel group's axis settings then pick the pedal device's axes (by default X, Y, Z), and the pedals count as released at the low end (Invert pedals flips it). The plugin log lists every game controller with its VID and PID.";
    pedals_vid: Int { 0, 65535 } = 0,
        "pedals.vid", "Separate pedals", "Device VID (0 = find by name)",
        "The pedals' USB vendor ID as a decimal number (the log shows it). 0 picks the first controller without force feedback whose name contains \"pedal\".";
    pedals_pid: Int { 0, 65535 } = 0,
        "pedals.pid", "Separate pedals", "Device PID (0 = any)",
        "The pedals' USB product ID as a decimal number (the log shows it).";
    hud_wheel: Bool = true,
        "hud.wheel", "HUD", "Show the HUD",
        "In-game panel while driving, in the bottom right of the screen left of the weapon panel: the top row (the game's autodrive wheel icon turning with the rim, the indicator lights and the gear) and the sections below.";
    hud_tach: Bool = true,
        "hud.tach", "HUD", "Tachometer",
        "The HUD's RPM bars, under the top row.";
    hud_pedals: Bool = false,
        "hud.pedals", "HUD", "Pedals",
        "The HUD's clutch, brake and throttle meters.";
    hud_cue: Bool = true,
        "hud.cue", "HUD", "Force feedback cue",
        "The HUD's name of the vibration cue playing.";
    hud_scale: Float { 0.5, 2.0 } = 1.0,
        "hud.scale", "HUD", "Widget scale",
        "Size of the in-game widgets.";
    vr_enabled: Bool = true,
        "vr.enabled", "VR", "CyberpunkVR Port compatibility",
        "Auto-detect CyberpunkVR Port and apply VR compatibility: unfocused-window handling, VR menu safety gate, and live steering-curve conflict suppression.";
    vr_allow_unfocused: Bool = true,
        "vr.allow_unfocused", "VR", "Keep active when desktop window is unfocused",
        "In VR, keep wheel steering, pedals, gearbox, buttons and FFB active while the headset is rendering even if the game's desktop mirror window loses focus. Keyboard keys (Keys group) still need the desktop window in front.";
    vr_suppress_hand_steering: Bool = true,
        "vr.suppress_hand_steering", "VR", "Suppress VR steering overrides",
        "Disable CyberpunkVR Port's live steering-curve physics override while the wheel is active and hold steering at center so VR hand-grab input does not fight the wheel. Restored automatically when disabled or unloaded.";
    vr_match_cabin_lock: Bool = false,
        "vr.match_cabin_lock", "VR", "Match VR cabin wheel lock (325 deg)",
        "While VR is active on a car, override Steering range to 325 degrees lock to lock (+/-162.5 deg) and invert CyberpunkVR Port's cabin wheel cubic curve so the in-game steering wheel matches your physical wheel 1:1.";
    vr_hide_hud: Bool = false,
        "vr.hide_hud", "VR", "Hide Dryverpunk HUD in VR",
        "Automatically hide the Dryverpunk HUD widgets while VR stereo is active.";
    vr_hud_dash: Bool = true,
        "vr.hud_dash", "VR", "Mount HUD on car dash in VR",
        "While VR is active, attach the Dryverpunk HUD as a 3D panel directly to the vehicle's dash (via CyberpunkVR Port) so it rides rigidly with the car inside your field of view instead of off the screen edge.";
    vr_hud_right: Float { -0.8, 0.8 } = 0.0,
        "vr.hud_right", "VR", "VR dash HUD: left / right (m)",
        "Horizontal adjustment of the VR dash HUD from the car's default dash mount (-0.25, 0, 0 m from the steering wheel hub), in meters (positive = right).";
    vr_hud_up: Float { -0.5, 0.6 } = 0.0,
        "vr.hud_up", "VR", "VR dash HUD: down / up (m)",
        "Vertical adjustment of the VR dash HUD from the car's default dash mount, in meters (positive = up).";
    vr_hud_forward: Float { -0.3, 1.0 } = 0.0,
        "vr.hud_forward", "VR", "VR dash HUD: back / forward (m)",
        "Depth adjustment of the VR dash HUD from the car's default dash mount, in meters (positive = forward toward the windshield).";
    key_record: Key = 0x75,
        "keys.record", "Keys", "Record (debug tools)",
        "Starts or stops recording: the telemetry CSV and the memory scan together. Only with the debug tools on (Debug group). Default F6.";
    key_ffb_kill: Key = 0x13,
        "keys.ffb_kill", "Keys", "Force feedback on/off",
        "Each press turns force feedback off or back on: the kill switch, like the wheel's FFB on/off button. Default Pause.";
    key_gearbox_toggle: Key = 0,
        "keys.gearbox_toggle", "Keys", "Manual gearbox on/off",
        "Each press turns the manual gearbox (Gearbox group) on or off, like the wheel's gearbox button. The Mod Settings page doesn't follow it: the next change on the page sends the page's value again. Unbound by default.";
    debug: Bool = false,
        "debug.enabled", "Debug", "Debug tools",
        "Developer tools: recording (the Keys group's record key, F6 by default: the CSV and the memory scan together), the memory scan and poke, the method dump, drive model and export telemetry in the CET Dryverpunk window (shown while the CET overlay is open), and the triage and wheel preset files. Off, none of them run or write files.";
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
        // EInputKey values past 254 (pad, touch, mouse axes) aren't keyboard keys: none.
        Kind::Key => Value::Int(
            Some(number()?.round() as i32)
                .filter(|k| (1..=254).contains(k))
                .unwrap_or(0),
        ),
    })
}

static SETTINGS: RwLock<Option<Settings>> = RwLock::new(None);

/// The current settings (the defaults until the Mod Settings page sends some).
pub fn get() -> Settings {
    SETTINGS
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .unwrap_or_default()
        .effective()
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

/// `Dryverpunk_SetNativeSettings`: apply `key=value` lines to the current settings. Returns
/// the errors, or "" when everything applied.
pub fn apply(text: &str) -> String {
    let mut lock = SETTINGS.write().unwrap_or_else(|e| e.into_inner());
    let mut settings = lock.unwrap_or_default();
    let errors = apply_to(&mut settings, text);
    *lock = Some(settings);
    errors
}

/// One setting's current value as text (`1`/`0` for a bool, a choice's index), by key, for
/// `Dryverpunk_Setting`; `None` for an unknown key.
pub fn value(key: &str) -> Option<String> {
    get().value_of(key)
}

impl Settings {
    /// The settings as the plugin uses them: with the master switch (`general.enabled`) off,
    /// every feature is off, whatever its own setting says. The debug tools stay as set.
    fn effective(mut self) -> Self {
        if !self.enabled {
            self.ffb_on = false;
            self.gearbox_manual = false;
            self.input_mode = 0;
            self.game_rumble = true;
            self.pad_buttons = false;
            self.hud_wheel = false;
            self.rev_lights_experimental = false;
            self.lever_enabled = false;
            self.pedals_enabled = false;
            self.vr_enabled = false;
        }
        self
    }

    /// The FFB effects switched on, as an `ffb::Category` bitmask.
    pub fn ffb_enabled(&self) -> u32 {
        [
            self.fx_aligning,
            self.fx_soft_lock,
            self.fx_impact,
            self.fx_spring,
            self.fx_damper,
            self.fx_friction,
            self.fx_front_buzz,
            self.fx_rear_rumble,
            self.fx_wheelspin,
            self.fx_thump,
            self.fx_road,
            self.fx_stall,
            self.fx_engine,
            self.fx_shift,
            self.fx_limiter,
            self.fx_centering,
        ]
        .iter()
        .enumerate()
        .fold(0, |mask, (bit, on)| mask | u32::from(*on) << bit)
    }
}

// Generator code: only `task settings:reds` (a test) runs it.
#[cfg(test)]
/// Quote text as a redscript string literal.
fn reds_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `input_mode` -> `InputMode`.
#[cfg(test)]
fn camel(field: &str) -> String {
    field
        .split('_')
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}

#[cfg(test)]
/// How far the Mod Settings page shifts an int setting up so its range starts at 0 (0 for
/// anything else).
fn int_offset(def: &Def) -> i32 {
    match def.kind {
        Kind::Int { min, .. } if min < 0 => -min,
        _ => 0,
    }
}

#[cfg(test)]
/// The `EInputKey` name of a default key (a virtual-key code). Only the codes the defaults
/// use; add one here when a default needs it.
fn key_name(code: i32) -> &'static str {
    match code {
        0 => "IK_None",
        0x13 => "IK_Pause",
        0x75 => "IK_F6",
        _ => panic!("no EInputKey name for default key {code:#x}"),
    }
}

#[cfg(test)]
/// A slider step of about a hundredth of the range, rounded down to a power of ten.
fn slider_step(min: f32, max: f32) -> f32 {
    10f32.powi((max - min).log10().floor() as i32 - 2)
}

#[cfg(test)]
/// The Mod Settings page (docs/using/settings.md#how-it-works): a redscript class with one
/// annotated field per setting, generated from `SCHEMA` into
/// `redscript/dryverpunk/settings.reds` (`task settings:reds`; a test checks it's current).
/// Mod Settings shows the fields in the game's menu and saves them in its `user.ini`; the
/// class sends every value to the plugin (`Dryverpunk_SetNativeSettings`) at start and after
/// each change. Without Mod Settings installed it does nothing (the plugin keeps its
/// defaults).
pub fn reds() -> String {
    let defaults = Settings::default().values();
    let mut groups: Vec<&str> = Vec::new();
    for d in SCHEMA {
        if !groups.contains(&d.group) {
            groups.push(d.group);
        }
    }

    let mut lines: Vec<String> = vec![
        "// GENERATED from plugin/src/settings.rs by `task settings:reds`; don't edit.".into(),
        "// The Dryverpunk page in Mod Settings (docs/using/settings.md#how-it-works). Each".into(),
        "// field is one plugin setting; the class sends them all to the plugin at start and"
            .into(),
        "// after each change. Without Mod Settings installed it does nothing.".into(),
        String::new(),
        "native func Dryverpunk_SetNativeSettings(text: String) -> String;".into(),
    ];
    for d in SCHEMA {
        if let Kind::Choice(names) = d.kind {
            lines.push(String::new());
            lines.push(format!("enum Dryverpunk{} {{", camel(d.field)));
            for (i, n) in names.iter().enumerate() {
                lines.push(format!("  {n} = {i},"));
            }
            lines.push("}".into());
        }
    }
    lines.push(String::new());
    lines.push("public class DryverpunkSettings extends ScriptableService {".into());
    for (i, (d, default)) in SCHEMA.iter().zip(&defaults).enumerate() {
        let group = groups.iter().position(|g| *g == d.group).unwrap_or(0);
        let order = SCHEMA[..i].iter().filter(|e| e.group == d.group).count();
        let mut prop = |name: &str, value: &str| {
            lines.push(format!(
                "  @runtimeProperty(\"ModSettings.{name}\", {})",
                reds_string(value)
            ));
        };
        prop("mod", "Dryverpunk");
        prop("category", d.group);
        prop("category.order", &group.to_string());
        prop("order", &order.to_string());
        // redscript takes no negative field defaults, so an int that can go below zero is
        // shown shifted up to start at 0 (`int_offset`) and shifted back when sent.
        let offset = int_offset(d);
        if offset == 0 {
            prop("displayName", d.label);
            prop("description", d.help);
        } else {
            prop("displayName", &d.label.replace("(-1 = ", "(0 = "));
            prop(
                "description",
                &format!(
                    "{} On this page every number is {offset} higher than in the plugin log.",
                    d.help
                ),
            );
        }
        let (ty, value) = match d.kind {
            Kind::Float { min, max } => {
                prop("min", &min.to_string());
                prop("max", &max.to_string());
                prop("step", &slider_step(min, max).to_string());
                let v: f32 = default.parse().unwrap_or(0.0);
                ("Float".to_string(), format!("{v:?}"))
            }
            Kind::Int { min, max } => {
                prop("min", &(min + offset).to_string());
                prop("max", &(max + offset).to_string());
                prop("step", "1");
                let v: i32 = default.parse().unwrap_or(0);
                ("Int32".to_string(), (v + offset).to_string())
            }
            Kind::Bool => (
                "Bool".to_string(),
                (default == "1" || default == "true").to_string(),
            ),
            Kind::Choice(names) => {
                let ty = format!("Dryverpunk{}", camel(d.field));
                let index: usize = default.parse().unwrap_or(0);
                let value = format!("{ty}.{}", names.get(index).unwrap_or(&names[0]));
                (ty, value)
            }
            Kind::Key => {
                let code: i32 = default.parse().unwrap_or(0);
                (
                    "EInputKey".to_string(),
                    format!("EInputKey.{}", key_name(code)),
                )
            }
        };
        lines.push(format!("  public let {}: {ty} = {value};", d.field));
        lines.push(String::new());
    }
    lines.extend(
        [
            "  // Whether Mod Settings is there and this registered with it.",
            "  private let registered: Bool;",
            "",
            "  private cb func OnInitialize() {",
            "    this.registered = DryverpunkSettings_Register(this);",
            "    this.Resend();",
            "  }",
            "",
            "  // Send every value again (DryverpunkSettingsResend), if Mod Settings is there.",
            "  public func Resend() {",
            "    if this.registered {",
            "      this.Send();",
            "    }",
            "  }",
            "",
            "  private cb func OnUninitialize() {",
            "    DryverpunkSettings_Unregister(this);",
            "  }",
            "",
            "  public cb func OnModSettingsChange() -> Void {",
            "    this.Send();",
            "  }",
            "",
            "  private func Send() {",
            "    let text = \"\";",
        ]
        .map(String::from),
    );
    for d in SCHEMA {
        let value = match d.kind {
            Kind::Choice(_) | Kind::Key => format!("ToString(EnumInt(this.{}))", d.field),
            Kind::Int { .. } if int_offset(d) != 0 => {
                format!("ToString(this.{} - {})", d.field, int_offset(d))
            }
            _ => format!("ToString(this.{})", d.field),
        };
        lines.push(format!(
            "    text = text + \"{}=\" + {value} + \"\\n\";",
            d.key
        ));
    }
    lines.extend(
        [
            "    // Errors are in the plugin's log.",
            "    Dryverpunk_SetNativeSettings(text);",
            "  }",
            "}",
            "",
            "// Mod Settings may fill in the saved values only after the service registers, so",
            "// they're sent again once the player is attached (a save loaded), when they're in place.",
            "public class DryverpunkSettingsResend extends ScriptableSystem {",
            "  private func OnPlayerAttach(request: ref<PlayerAttachRequest>) -> Void {",
            "    let service = GameInstance.GetScriptableServiceContainer().GetService(n\"DryverpunkSettings\") as DryverpunkSettings;",
            "    if IsDefined(service) {",
            "      service.Resend();",
            "    }",
            "  }",
            "}",
            "",
            "@if(ModuleExists(\"ModSettingsModule\"))",
            "func DryverpunkSettings_Register(self: ref<IScriptable>) -> Bool {",
            "  ModSettings.RegisterListenerToClass(self);",
            "  ModSettings.RegisterListenerToModifications(self);",
            "  return true;",
            "}",
            "",
            "@if(!ModuleExists(\"ModSettingsModule\"))",
            "func DryverpunkSettings_Register(self: ref<IScriptable>) -> Bool {",
            "  return false;",
            "}",
            "",
            "@if(ModuleExists(\"ModSettingsModule\"))",
            "func DryverpunkSettings_Unregister(self: ref<IScriptable>) {",
            "  ModSettings.UnregisterListenerToClass(self);",
            "  ModSettings.UnregisterListenerToModifications(self);",
            "}",
            "",
            "@if(!ModuleExists(\"ModSettingsModule\"))",
            "func DryverpunkSettings_Unregister(self: ref<IScriptable>) {}",
        ]
        .map(String::from),
    );
    // Written with two spaces per level above; the repo indents redscript with four.
    let mut out = String::new();
    for line in lines.join("\n").lines() {
        let body = line.trim_start_matches(' ');
        out.push_str(&" ".repeat(2 * (line.len() - body.len())));
        out.push_str(body);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `redscript/dryverpunk/settings.reds` matches `reds()`. With `DRYVERPUNK_WRITE_REDS`
    /// set (`task settings:reds`) it's rewritten first.
    #[test]
    fn settings_reds_is_current() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../redscript/dryverpunk/settings.reds"
        );
        let generated = reds();
        if std::env::var_os("DRYVERPUNK_WRITE_REDS").is_some() {
            std::fs::write(path, &generated).expect("write settings.reds");
        }
        let on_disk = std::fs::read_to_string(path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        assert!(
            on_disk == generated,
            "redscript/dryverpunk/settings.reds is out of date: run `task settings:reds`"
        );
    }

    #[test]
    fn the_master_switch_turns_every_feature_off() {
        let mut s = Settings {
            gearbox_manual: true,
            lever_enabled: true,
            pedals_enabled: true,
            hud_wheel: true,
            rev_lights_experimental: true,
            ..Settings::default()
        };
        assert_eq!(s.effective(), s);
        s.enabled = false;
        let e = s.effective();
        assert!(!e.ffb_on && !e.gearbox_manual && !e.pad_buttons && !e.hud_wheel);
        assert!(
            !e.rev_lights_experimental && !e.lever_enabled && !e.pedals_enabled && !e.vr_enabled
        );
        assert!(e.game_rumble);
        assert_eq!(e.input_mode, 0);
        // The saved values stay.
        assert!(s.gearbox_manual && s.ffb_on && !s.game_rumble && s.vr_enabled);
    }

    #[test]
    fn keys_take_keyboard_codes_only() {
        let mut s = Settings::default();
        assert_eq!(
            (s.key_record, s.key_ffb_kill, s.key_gearbox_toggle),
            (0x75, 0x13, 0)
        );
        apply_to(
            &mut s,
            "keys.record=120\nkeys.ffb_kill=0\nkeys.gearbox_toggle=262",
        );
        // F9 binds; IK_None unbinds; a pad value (IK_Pad_Fake_LeftAxis) isn't a key.
        assert_eq!(
            (s.key_record, s.key_ffb_kill, s.key_gearbox_toggle),
            (120, 0, 0)
        );
    }

    #[test]
    fn slider_steps() {
        assert_eq!(slider_step(0.0, 1.0), 0.01);
        assert_eq!(slider_step(0.0, 0.2), 0.001);
        assert_eq!(slider_step(90.0, 3600.0), 10.0);
    }

    #[test]
    fn defaults() {
        let s = Settings::default();
        assert_eq!(s.ffb_gain, 0.8);
        assert_eq!(s.steer_range_deg, 540.0);
        assert_eq!(s.input_mode, 1);
    }

    #[test]
    fn applies_clamps_and_reports() {
        let mut s = Settings::default();
        let errors = apply_to(
            &mut s,
            "ffb.gain=0,5\nsteer.range_deg=5000\nwheel.invert_force=1\ninput.mode=off\nnope=1\nwheel.steer_axis=abc\n",
        );
        assert_eq!(s.ffb_gain, 0.5);
        assert_eq!(s.steer_range_deg, 3600.0);
        assert!(s.invert_force);
        assert_eq!(s.input_mode, 0);
        assert_eq!(s.steer_axis, -1);
        assert_eq!(errors.lines().count(), 2);
        assert!(errors.contains("nope"));
    }

    #[test]
    fn each_effect_switch_clears_its_own_category() {
        use dryverpunk_core::ffb::Category as C;
        let switches = [
            ("ffb.fx.aligning", C::Aligning),
            ("ffb.fx.soft_lock", C::SoftLock),
            ("ffb.fx.impact", C::Impact),
            ("ffb.fx.spring", C::Spring),
            ("ffb.fx.damper", C::Damper),
            ("ffb.fx.friction", C::Friction),
            ("ffb.fx.front_buzz", C::FrontBuzz),
            ("ffb.fx.rear_rumble", C::RearRumble),
            ("ffb.fx.wheelspin", C::Wheelspin),
            ("ffb.fx.thump", C::Thump),
            ("ffb.fx.road", C::Road),
            ("ffb.fx.stall", C::Stall),
            ("ffb.fx.engine", C::Engine),
            ("ffb.fx.shift", C::Shift),
            ("ffb.fx.limiter", C::Limiter),
            ("ffb.fx.centering", C::Centering),
        ];
        assert_eq!(Settings::default().ffb_enabled(), C::ALL_ON);
        assert_eq!(switches.len() as u32, C::ALL_ON.count_ones());
        for (key, category) in switches {
            let mut s = Settings::default();
            assert_eq!(apply_to(&mut s, &format!("{key}=0")), "");
            assert_eq!(
                s.ffb_enabled(),
                C::ALL_ON & !(1 << category as u32),
                "{key}"
            );
        }
    }
}
