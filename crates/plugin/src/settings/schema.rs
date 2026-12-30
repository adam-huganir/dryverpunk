//! The list of settings. One entry per setting generates the [`Settings`] struct, its defaults,
//! [`SCHEMA`] (what the Mod Settings pages are generated from) and setting and reading a value by
//! key.

use super::value::{Value, parse};
use super::{DEBUG_DEFAULTS, Def, Kind, Page};
use crate::input::bind::{PROFILE, UNSET};

/// Rust types for a setting's kind, so the list can stay concise.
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
    (Text) => {
        String
    };
    (Bind) => {
        String
    };
}

macro_rules! settings {
    ($( $page:ident $( [$dep:ident] )? $field:ident : $kind:ident $({ $($range:tt)* })? = $default:expr,
        $key:literal, $group:literal, $label:literal, $help:literal; )*) => {
        /// The current settings (see the module doc).
        #[derive(Clone, Debug, PartialEq)]
        pub struct Settings {
            $( pub $field: setting_type!($kind), )*
        }

        impl Default for Settings {
            fn default() -> Self {
                Self::default_for(DEBUG_DEFAULTS)
            }
        }

        impl Settings {
            /// Defaults for a release (`debug_defaults = false`) or debug (`true`) build.
            pub fn default_for(debug_defaults: bool) -> Self {
                let mut s = Settings { $( $field: settings!(@default $kind, $default), )* };
                if debug_defaults {
                    s.debug = true;
                    s.debug_telemetry_dump = true;
                }
                s
            }
        }

        /// Every setting, in page and category order.
        pub const SCHEMA: &[Def] = &[
            $( Def {
                key: $key,
                field: stringify!($field),
                page: Page::$page,
                group: $group,
                dependency: settings!(@dep $( $dep )?),
                label: $label,
                kind: settings!(@kind $kind $({ $($range)* })?),
                help: $help,
            }, )*
        ];

        impl Settings {
            /// Set one value by key from text (clamped to its range). Errors name the key.
            pub(super) fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
                match key {
                    $( $key => {
                        let def = SCHEMA.iter().find(|d| d.key == key).expect("schema has every key");
                        self.$field = parse(def, value).ok_or_else(|| format!("{key}: bad value \"{value}\""))?.into_value();
                        Ok(())
                    } )*
                    _ => Err(format!("{key}: unknown setting")),
                }
            }

            /// Each value as text, in schema order (the page generator's defaults and dump snapshot).
            pub(super) fn values(&self) -> Vec<String> {
                vec![ $( Value::from(self.$field.clone()).text(), )* ]
            }

            /// One value as text, by key; `None` for an unknown key.
            pub(super) fn value_of(&self, key: &str) -> Option<String> {
                match key {
                    $( $key => Some(Value::from(self.$field.clone()).text()), )*
                    _ => None,
                }
            }
        }
    };
    (@dep) => { None };
    (@dep $dep:ident) => { Some(stringify!($dep)) };
    (@default Text, $default:expr) => { String::from($default) };
    (@default Bind, $default:expr) => { String::from($default) };
    (@default $other:ident, $default:expr) => { $default };
    (@kind Float { $min:expr, $max:expr }) => { Kind::Float { min: $min, max: $max } };
    (@kind Int { $min:expr, $max:expr }) => { Kind::Int { min: $min, max: $max } };
    (@kind Bool) => { Kind::Bool };
    (@kind Choice { $($name:literal),* }) => { Kind::Choice(&[$($name),*]) };
    (@kind Text { $max_length:expr }) => { Kind::Text { max_length: $max_length } };
    (@kind Bind { $accepts:ident, $prompt:literal }) => { Kind::Bind { accepts: crate::input::bind::accepts::$accepts, prompt: $prompt } };
}

settings! {
    // ── Page 1: Dryverpunk ──────────────────────────────────────────────────────────────────────

    Main enabled: Bool = true,
        "general.enabled", "General", "Enable Dryverpunk",
        "Master switch. Off, Dryverpunk does nothing to the game: no force feedback, no wheel input (the game's own controls apply), no wheel buttons, no manual gearbox (the automatic is unblocked), no HUD, no rev lights, no handbrake lever or separate pedals, and no UDP telemetry. Your other settings are kept.";

    Main ffb_on: Bool = true,
        "ffb.enabled", "Driving", "Enable force feedback",
        "Off, no force goes to the wheel at all (every effect, the centering and the engine buzz), while the wheel still steers and the pedals work. The same as the FFB on/off button, but saved.";
    Main [ffb_on] ffb_gain: Float { 0.0, 1.0 } = 0.8,
        "ffb.gain", "Driving", "Master gain",
        "Scales the force from the FFB model (not the soft-lock wall or impact jolts).";
    Main steer_range_deg: Float { 90.0, 3600.0 } = 540.0,
        "steer.range_deg", "Driving", "Steering range, degrees lock to lock",
        "Wheel rotation that turns the car's wheels from full left to full right. The soft-lock wall sits at its ends.";
    Main rev_lights: Bool = false,
        "wheel.rev_lights", "Driving", "Rev lights (Logitech only)",
        "Logitech wheels only. The wheel's rev LEDs follow the RPM, lit through the Logitech driver (G HUB must be running), and blink at the shift point. Turn off if the rim drifts, sticks off center or runs into its stop by itself.";

    Main gearbox_manual: Bool = false,
        "gearbox.manual", "Transmission", "Manual gearbox",
        "The H-shifter's or the paddles' gear is written into the transmission and the game's automatic is blocked for the player's car only (NPC cars keep shifting normally).";
    Main gearbox_prnd: Bool = true,
        "gearbox.prnd", "Transmission", "PRND automatic",
        "With the manual gearbox off: the game's automatic picks the forward gears and you select P, R, N or D (Shift with). The brake never drives the car backward: it stops the car and keeps it stopped. D and R creep with the brake released, R drives backward on the throttle, N gives the throttle nothing, P holds the car with the handbrake. R and P only near a stop. The manual gearbox wins when both are on.";
    Main shift_mode: Choice { "shifter", "paddles", "both" } = 2,
        "gearbox.shift_mode", "Transmission", "Shift with",
        "Manual gearbox or PRND automatic. Manual: the paddles (and a sequential shifter) step R, N, 1, 2, ... (R only near a stop) and need no clutch. PRND: they step P, R, N, D (up toward D; P and R only near a stop), and the H-shifter's R gate is R, neutral N and any other gate D. Both: moving the H-shifter sets the gear, and the paddles go on from there. With H-shifter only, the paddles are the pad's bumpers.";
    Main [gearbox_manual] strict_clutch: Bool = false,
        "gearbox.strict_clutch", "Transmission", "Strict clutch",
        "No clutch assists. No automatic clutch: braking to a stop in gear without the clutch stalls, and so does moving the H-shifter into a gear without it (unless the engine is within 5% of the speed that gear needs). Rev matching's clutch assists are off too: no throttle lift between gears, no revving up or wait as a gear comes in, no throttle cut after it, and with the clutch down the engine is yours. A gear goes in the moment the clutch comes up. Only for the H-shifter: the paddles work like a dual-clutch gearbox and keep every assist. A stalled engine starts again with the clutch in or neutral and Engine start (Controls).";

    Main [gearbox_manual] hill_start: Bool = false,
        "gearbox.hill_start", "Transmission", "Hill start assist",
        "Stopped uphill with a gear selected and the clutch in, the car stays put for 2 seconds after you let go of the brake, or until the clutch starts to pull. Not in neutral, not downhill and not from the handbrake. Off, the car rolls back as soon as the brake is let go.";
    Main [gearbox_manual] throttle_start: Bool = false,
        "gearbox.throttle_start", "Transmission", "Throttle starts a stalled engine",
        "Off: a stalled engine starts only on the Engine start input or a push start. On: the throttle starts it too (past half with strict clutch; otherwise 1.5 s after the stall). With no start input bound at all, the throttle always starts it.";

    Main park_brake: Bool = true,
        "handbrake.park", "Transmission", "Parking brake",
        "Hold the handbrake for a second while the car stands and it stays on after you let go, like a car's electric parking brake. Press the handbrake again to let it go, or just pull away: in gear, clutch up, on the throttle. While moving, the handbrake only holds while pressed.";

    Main handbrake_gate: Bind { HANDBRAKE_GATE, "Move the H-shifter into the gate" } = UNSET,
        "handbrake.gate", "Transmission", "H-shifter handbrake gate",
        "Use the H-shifter as a handbrake lever: one gate holds the game's handbrake while driving and out of menus, and neutral or any other gate releases it. Click the row, then move the lever into the gate; Apply to keep it. Click again to stop listening; middle click on it unsets it. While it's set, the H-shifter chooses no gears: with the manual gearbox the paddles shift, whatever Shift with says.";

    Main air_drag: Bool = false,
        "physics.air_drag", "Car physics", "Air drag from the car's size (experimental)",
        "Your car's air drag comes from its body's width and height, as a real car's does, and its tires get rolling resistance. The game's air drag is about six times a sports car's. Cars coast further and are faster at speed. Experimental.";

    Main hud_wheel: Bool = true,
        "hud.wheel", "HUD", "Show the HUD",
        "In-game panel while driving, in the bottom right of the screen left of the weapon panel: the top row (the game's autodrive wheel icon turning with the rim, the indicator lights and the gear) and the sections below.";
    Main [hud_wheel] hud_scale: Float { 0.5, 2.0 } = 0.75,
        "hud.scale", "HUD", "Widget scale",
        "Size of the in-game widgets.";
    Main [hud_wheel] hud_tach: Bool = true,
        "hud.tach", "HUD", "Tachometer",
        "The HUD's RPM bars, under the top row.";
    Main [hud_wheel] hud_pedals: Bool = false,
        "hud.pedals", "HUD", "Pedals",
        "The HUD's clutch, brake and throttle meters.";
    Main [hud_wheel] hud_cue: Bool = true,
        "hud.cue", "HUD", "Force feedback cue",
        "The HUD's name of the vibration cue playing.";

    Main clutch_as_brake: Bool = false,
        "wheel.clutch_as_brake", "Wheel preferences", "Clutch pedal brakes",
        "The clutch pedal brakes too (the harder-pressed of the two counts), for pedal sets where the clutch is the softer pedal. The manual gearbox then sees no clutch.";
    Main pad_buttons: Bool = true,
        "input.pad_buttons", "Wheel preferences", "Wheel buttons as pad buttons",
        "The Game actions binds (the wheel's A, B, X, Y, D-pad, ... by default) reach the game as Xbox controller 0's buttons, so the game's gamepad controls apply: X horn, B exit (hold), D-pad left lights, and so on. Off: only the handbrake still goes through.";
    Main game_rumble: Bool = false,
        "input.game_rumble", "Wheel preferences", "Pass the game's controller rumble",
        "Off: the game's rumble for Xbox controller 0 is dropped. The G923 (Xbox edition) can receive it and turn the rim by itself while driving. Turn on only to feel rumble on a separate gamepad.";

    Main bind_ffb_toggle: Bind { ACTION, "Press the FFB on/off input" } = PROFILE,
        "controls.ffb_toggle", "Controls", "Force feedback on/off",
        "Each press turns force feedback off or back on, like Pause (the kill switch, always on). A wheel button, a button or POV direction on any controller, or a key. Profile: the wheel profile's button (the G923's +). Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_gearbox_toggle: Bind { ACTION, "Press the gearbox on/off input" } = PROFILE,
        "controls.gearbox_toggle", "Controls", "Manual gearbox on/off",
        "Each press turns the manual gearbox (Transmission group) on or off. The Mod Settings page doesn't follow it: the next change on the page sends the page's value again. Profile: the wheel profile's button (the G923's -). Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_hud_toggle: Bind { ACTION, "Press the HUD on/off input" } = UNSET,
        "controls.hud_toggle", "Controls", "HUD on/off",
        "Each press shows or hides Dryverpunk's HUD (HUD: Show the HUD). A wheel button, a button or POV direction on any controller, or a key. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_cruise: Bind { ACTION, "Press the cruise control input" } = UNSET,
        "cruise.toggle", "Controls", "Cruise control",
        "One button. Hold it for half a second: cruise holds the speed you have now, with the throttle only. Tap it: back to the last set speed, or off if cruise is on. The brake, clutch, handbrake, neutral, a stall or an impact switch it off. Unset by default. Click the row, then tap the input (the hold is built in, so don't hold it while binding); Apply to keep it. Click again to stop listening; middle click on it unsets it.";
    Main bind_cruise_up: Bind { ACTION, "Press the cruise + input" } = UNSET,
        "cruise.up", "Controls", "Cruise speed +",
        "The cruise speed up by its step per press, 5 km/h at a time while held. Unset by default. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer).";
    Main bind_cruise_down: Bind { ACTION, "Press the cruise - input" } = UNSET,
        "cruise.down", "Controls", "Cruise speed -",
        "The cruise speed down by its step per press, 5 km/h at a time while held. Unset by default. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer).";
    Main bind_strict_clutch_toggle: Bind { ACTION, "Press the strict clutch on/off input" } = UNSET,
        "controls.strict_clutch_toggle", "Controls", "Strict clutch on/off",
        "Each press turns Strict clutch (Transmission) on or off, while the manual gearbox is on. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_handbrake: Bind { ACTION, "Press the handbrake input" } = PROFILE,
        "controls.handbrake", "Controls", "Handbrake",
        "Holds the game's handbrake (the pad's A button), as well as an external handbrake lever and the H-shifter handbrake gate. Profile: the wheel profile's button. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_upshift: Bind { ACTION, "Press the upshift input" } = PROFILE,
        "controls.upshift", "Controls", "Upshift paddle",
        "Shifts up with the manual gearbox, or toward D with the PRND automatic (Transmission: Shift with), otherwise the pad's right bumper. Profile: the wheel profile's paddle. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_downshift: Bind { ACTION, "Press the downshift input" } = PROFILE,
        "controls.downshift", "Controls", "Downshift paddle",
        "Shifts down with the manual gearbox, or toward P with the PRND automatic (Transmission: Shift with), otherwise the pad's left bumper. Profile: the wheel profile's paddle. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_engine_start: Bind { ACTION, "Press the engine start input" } = PROFILE,
        "controls.engine_start", "Controls", "Engine start",
        "Manual gearbox, the ignition: a press starts the engine (clutch in or neutral) after a stall; held 0.7 s, it switches the engine off. So does the game's Engine bind. Profile: the dial press on the G29 and G923. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_seq_up: Bind { ACTION, "Push the sequential shifter up" } = UNSET,
        "controls.seq_up", "Controls", "Sequential shifter up",
        "A sequential shifter on its own USB device (or any button): shifts up with the manual gearbox (toward D with the PRND automatic), like the upshift paddle, which keeps working. Click the row, then shift up; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Middle click on it unsets it.";
    Main bind_seq_down: Bind { ACTION, "Pull the sequential shifter down" } = UNSET,
        "controls.seq_down", "Controls", "Sequential shifter down",
        "A sequential shifter on its own USB device (or any button): shifts down with the manual gearbox (toward P with the PRND automatic), like the downshift paddle, which keeps working. Click the row, then shift down; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Middle click on it unsets it.";
    Main bind_modifier: Bind { MODIFIER, "Press the modifier input" } = UNSET,
        "controls.modifier", "Controls", "Modifier (shift layer)",
        "While it's held, other inputs do their modified action: bind one by holding the modifier, then pressing the input, on its row. Inputs with no modified action act as usual. Tapped alone, the modifier does what its own input is bound to, on release. A wheel button, a button or POV direction on any controller, or a key. Click the row, then press the input; Apply to keep it. Click Apply before binding other rows with it: until then they don't see it as the modifier. Middle click on it unsets it.";
    Main hold_ms: Int { 200, 1000 } = 400,
        "controls.hold_ms", "Controls", "Hold time (ms)",
        "How long an input is held before its hold action acts, and before a row listening takes it as a hold. An input with a hold action does its plain action on release instead of on press.";
    Main double_tap_ms: Int { 150, 600 } = 250,
        "controls.double_tap_ms", "Controls", "Double-tap window (ms)",
        "How soon after the first press the second must come for a double tap. An input with a double-tap action does its plain action once this has passed, or at once when another bound input is pressed; held past it, the plain action stays on until release.";

    Main bind_vehicle_engine: Bind { ACTION, "Press the input for Engine on/off" } = UNSET,
        "vehicle.engine", "Vehicle", "Engine on/off",
        "Turns the engine of the car you drive off, or on again. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_horn: Bind { ACTION, "Press the input for Horn" } = UNSET,
        "vehicle.horn", "Vehicle", "Horn",
        "Sounds the horn while held, straight on the car (not the pad's X). Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_headlights: Bind { ACTION, "Press the input for Headlights" } = UNSET,
        "vehicle.headlights", "Vehicle", "Headlights",
        "Each press steps the headlights off, on, high beams, as the game's lights button does. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_high_beams: Bind { ACTION, "Press the input for High beams on/off" } = UNSET,
        "vehicle.high_beams", "Vehicle", "High beams on/off",
        "Switches between high beams and normal headlights. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_blinker_left: Bind { ACTION, "Press the input for Left blinker" } = UNSET,
        "vehicle.blinker_left", "Vehicle", "Left blinker",
        "Each press turns the left blinker on or off (the game has no blinker control of its own). Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_blinker_right: Bind { ACTION, "Press the input for Right blinker" } = UNSET,
        "vehicle.blinker_right", "Vehicle", "Right blinker",
        "Each press turns the right blinker on or off. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_hazards: Bind { ACTION, "Press the input for Hazard lights" } = UNSET,
        "vehicle.hazards", "Vehicle", "Hazard lights",
        "Each press turns both blinkers on or off. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_interior_light: Bind { ACTION, "Press the input for Interior light" } = UNSET,
        "vehicle.interior_light", "Vehicle", "Interior light",
        "Each press turns the cabin light on or off. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_utility_light: Bind { ACTION, "Press the input for Utility light" } = UNSET,
        "vehicle.utility_light", "Vehicle", "Utility light",
        "Each press turns the car's utility light on or off, on cars that have one. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_radio: Bind { ACTION, "Press the input for Radio on/off" } = UNSET,
        "vehicle.radio", "Vehicle", "Radio on/off",
        "Turns the car radio on or off, straight on the car (not the pad's RB). Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_radio_next: Bind { ACTION, "Press the input for Next radio station" } = UNSET,
        "vehicle.radio_next", "Vehicle", "Next radio station",
        "Each press tunes the car radio to the next station. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";

    Main bind_vehicle_radio_volume_up: Bind { ACTION, "Press the input for Radio volume up" } = UNSET,
        "vehicle.radio_volume_up", "Vehicle", "Radio volume up",
        "Each press turns the car radio up one step, the setting the game's radio menu changes (Audio: Car radio volume). Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_radio_volume_down: Bind { ACTION, "Press the input for Radio volume down" } = UNSET,
        "vehicle.radio_volume_down", "Vehicle", "Radio volume down",
        "Each press turns the car radio down one step, the setting the game's radio menu changes (Audio: Car radio volume). Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_flash: Bind { ACTION, "Press the input for Headlight flash" } = UNSET,
        "vehicle.flash", "Vehicle", "Headlight flash",
        "High beams while held, then back to the headlights as they were: a flash to signal. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_door: Bind { ACTION, "Press the input for Driver's door" } = UNSET,
        "vehicle.door", "Vehicle", "Driver's door",
        "Opens the driver's door, or closes it. The game closes open doors by itself once the car is going fast enough. Not on bikes. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_doors: Bind { ACTION, "Press the input for All doors" } = UNSET,
        "vehicle.doors", "Vehicle", "All doors",
        "Opens every door, or closes them all if one is open. Not on bikes. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_window: Bind { ACTION, "Press the input for Driver's window" } = UNSET,
        "vehicle.window", "Vehicle", "Driver's window",
        "Rolls the driver's window down, or up, on cars whose windows roll down. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_windows: Bind { ACTION, "Press the input for All windows" } = UNSET,
        "vehicle.windows", "Vehicle", "All windows",
        "Rolls every window down, or up if one is down, on cars whose windows roll down. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_hood: Bind { ACTION, "Press the input for Hood" } = UNSET,
        "vehicle.hood", "Vehicle", "Hood",
        "Opens the hood, or closes it. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_trunk: Bind { ACTION, "Press the input for Trunk" } = UNSET,
        "vehicle.trunk", "Vehicle", "Trunk",
        "Opens the trunk, or closes it. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_spoiler: Bind { ACTION, "Press the input for Spoiler" } = UNSET,
        "vehicle.spoiler", "Vehicle", "Spoiler",
        "Deploys the spoiler or retracts it, on cars that have one. Once moved by this bind, it stays where it was put instead of following the car's speed, until you leave the car. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_crystal_dome: Bind { ACTION, "Press the input for Crystal dome" } = UNSET,
        "vehicle.crystal_dome", "Vehicle", "Crystal dome",
        "Turns the crystal dome (the screens over the windows on armored cars) on or off, on cars that have one. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_crystal_coat: Bind { ACTION, "Press the input for Crystal Coat picker" } = UNSET,
        "vehicle.crystal_coat", "Vehicle", "Crystal Coat picker",
        "Opens the Crystal Coat paint picker, as holding the game's D-pad left does, on cars that have Crystal Coat. Elsewhere, the game's notice says why not. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_crystal_coat_toggle: Bind { ACTION, "Press the input for Crystal Coat on/off" } = UNSET,
        "vehicle.crystal_coat_toggle", "Vehicle", "Crystal Coat on/off",
        "Turns the car's Crystal Coat paint on or off; with no paint chosen yet, opens the picker. Only on cars that have Crystal Coat. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_police_lights: Bind { ACTION, "Press the input for Police lights" } = UNSET,
        "vehicle.police_lights", "Vehicle", "Police lights",
        "Turns the police lights on or off, on police cars. Off also stops the siren. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_siren: Bind { ACTION, "Press the input for Siren" } = UNSET,
        "vehicle.siren", "Vehicle", "Siren",
        "Turns the siren on or off, on police cars. The siren turns the police lights on with it. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_vehicle_look_left: Bind { ACTION, "Press the input for Look left" } = UNSET,
        "vehicle.look_left", "Vehicle", "Look left",
        "Turns your view 90 degrees to the left while held, and back to straight ahead on release. With Look up also held it is 45 degrees, with Look back 135. Acts while you drive in first person, out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it.";
    Main bind_vehicle_look_right: Bind { ACTION, "Press the input for Look right" } = UNSET,
        "vehicle.look_right", "Vehicle", "Look right",
        "Turns your view 90 degrees to the right while held, and back to straight ahead on release. With Look up also held it is 45 degrees, with Look back 135. Acts while you drive in first person, out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it.";
    Main bind_vehicle_look_up: Bind { ACTION, "Press the input for Look up" } = UNSET,
        "vehicle.look_up", "Vehicle", "Look up",
        "Tilts your view up 25 degrees while held (traffic lights), and back on release. Held with Look left or Look right it makes that a 45 degree glance. Acts while you drive in first person, out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it.";
    Main bind_vehicle_look_back: Bind { ACTION, "Press the input for Look back" } = UNSET,
        "vehicle.look_back", "Vehicle", "Look back",
        "Turns your view straight back while held, and back to straight ahead on release. Held with Look left or Look right it looks over that shoulder (135 degrees). Acts while you drive in first person, out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it.";
    Main blinker_cancel: Bool = true,
        "vehicle.blinker_cancel", "Vehicle", "Blinkers cancel themselves",
        "A left or right blinker turned on by its bind goes off by itself once the wheel has turned its way and come back toward center, as in a real car. The hazards never do.";
    Main [blinker_cancel] blinker_cancel_deg: Float { 30.0, 360.0 } = 90.0,
        "vehicle.blinker_cancel_deg", "Vehicle", "Blinker cancel: turn, degrees",
        "How far the wheel (at the rim) has to turn the blinker's way before coming back cancels it.";
    Main [blinker_cancel] blinker_center_deg: Float { 5.0, 90.0 } = 20.0,
        "vehicle.blinker_center_deg", "Vehicle", "Blinker cancel: back to, degrees",
        "How close to center the wheel (at the rim) has to come back for the blinker to cancel.";

    Main bind_pad_a: Bind { ACTION, "Press the input for the pad's A button" } = PROFILE,
        "pad.a", "Game actions", "A button (handbrake in the car; confirm)",
        "Pad A: the handbrake in the car (also the Handbrake row), confirm and dialogue choice 3 elsewhere. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_pad_b: Bind { ACTION, "Press the input for the pad's B button" } = PROFILE,
        "pad.b", "Game actions", "B button (exit the car, held; back)",
        "Pad B: exit the vehicle (hold) in the car, back / cancel in menus. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_pad_x: Bind { ACTION, "Press the input for the pad's X button" } = PROFILE,
        "pad.x", "Game actions", "X button (horn in the car; reload, dialogue)",
        "Pad X: the game's horn in the car (or bind Horn under Vehicle), reload and dialogue choice 1 elsewhere. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_pad_y: Bind { ACTION, "Press the input for the pad's Y button" } = PROFILE,
        "pad.y", "Game actions", "Y button (draw a weapon in the car)",
        "Pad Y: draw a weapon (driver combat) in the car, the weapon wheel elsewhere. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_pad_rb: Bind { ACTION, "Press the input for the pad's RB" } = PROFILE,
        "pad.rb", "Game actions", "RB (radio in the car; next tab)",
        "Pad RB: the game's radio in the car (or bind Radio under Vehicle; also the upshift paddle while the paddles don't shift gears), next tab in menus. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_pad_lb: Bind { ACTION, "Press the input for the pad's LB" } = PROFILE,
        "pad.lb", "Game actions", "LB (aim in the car; previous tab)",
        "Pad LB: aim in driver combat (also the downshift paddle while the paddles don't shift gears), previous tab in menus. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_pad_ls: Bind { ACTION, "Press the input for the pad's Left stick press" } = PROFILE,
        "pad.ls", "Game actions", "Left stick press (autodrive, camera reset)",
        "Pad left stick press: autodrive and the camera reset in the car. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_pad_rs: Bind { ACTION, "Press the input for the pad's Right stick press" } = PROFILE,
        "pad.rs", "Game actions", "Right stick press (reverse camera)",
        "Pad right stick press: the reverse camera in the car. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_pad_menu: Bind { ACTION, "Press the input for the pad's Menu button" } = PROFILE,
        "pad.menu", "Game actions", "Menu button (map, hub)",
        "Pad Menu (Start): the hub menu and map. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_pad_view: Bind { ACTION, "Press the input for the pad's View button" } = PROFILE,
        "pad.view", "Game actions", "View button (pause menu)",
        "Pad View (Back): the pause menu. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_pad_dpad_left: Bind { ACTION, "Press the input for the pad's D-pad left" } = PROFILE,
        "pad.dpad_left", "Game actions", "D-pad left (lights, siren in the car)",
        "Pad D-pad left: the game's lights cycle (or siren) in the car (or bind Headlights under Vehicle), and menus. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_pad_dpad_right: Bind { ACTION, "Press the input for the pad's D-pad right" } = PROFILE,
        "pad.dpad_right", "Game actions", "D-pad right (camera in the car)",
        "Pad D-pad right: the camera view in the car, and menus. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_pad_dpad_up: Bind { ACTION, "Press the input for the pad's D-pad up" } = PROFILE,
        "pad.dpad_up", "Game actions", "D-pad up (healing item)",
        "Pad D-pad up: a healing item, dialogue choices and menus. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Main bind_pad_dpad_down: Bind { ACTION, "Press the input for the pad's D-pad down" } = PROFILE,
        "pad.dpad_down", "Game actions", "D-pad down (phone)",
        "Pad D-pad down: the phone (answer / reject), dialogue choices and menus. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";

    Main vr_enabled: Bool = true,
        "vr.enabled", "VR", "CyberpunkVR Port compatibility",
        "Auto-detect CyberpunkVR Port and apply VR compatibility: unfocused-window handling, VR menu safety gate, and live steering-curve conflict suppression.";
    Main [vr_enabled] vr_match_cabin_lock: Bool = false,
        "vr.match_cabin_lock", "VR", "Match VR cabin wheel lock (325 deg)",
        "While VR is active on a car, override Steering range to 325 degrees lock to lock (+/-162.5 deg) and invert CyberpunkVR Port's cabin wheel cubic curve so the in-game steering wheel matches your physical wheel 1:1.";
    Main [vr_enabled] vr_hide_hud: Bool = false,
        "vr.hide_hud", "VR", "Hide Dryverpunk HUD in VR",
        "Automatically hide the Dryverpunk HUD widgets while VR stereo is active.";
    Main [vr_enabled] vr_hud_dash: Bool = true,
        "vr.hud_dash", "VR", "Mount HUD on car dash in VR",
        "While VR is active, show the Dryverpunk HUD as a 3D panel on the car's dash (via CyberpunkVR Port), placed for each car (a default spot for cars Dryverpunk has no mount for), so it rides with the car inside your field of view instead of off the screen edge.";
    Main [vr_enabled] vr_hud_right: Float { -0.8, 0.8 } = 0.0,
        "vr.hud_right", "VR", "VR dash HUD: left / right (m)",
        "Moves the VR dash HUD from the car's mount, in meters (positive = right).";
    Main [vr_enabled] vr_hud_up: Float { -0.5, 0.6 } = 0.0,
        "vr.hud_up", "VR", "VR dash HUD: down / up (m)",
        "Moves the VR dash HUD from the car's mount, in meters (positive = up).";
    Main [vr_enabled] vr_hud_forward: Float { -0.3, 1.0 } = 0.0,
        "vr.hud_forward", "VR", "VR dash HUD: back / forward (m)",
        "Moves the VR dash HUD from the car's mount, in meters (positive = forward, toward the windshield).";

    Main telemetry_enabled: Bool = false,
        "telemetry.enabled", "Telemetry/Data Out (Forza)", "Enable UDP telemetry",
        "Stream live vehicle telemetry over UDP to external dashboard apps (Stryder-IT SIM Dashboard, SimHub) or debug receivers.";
    Main [telemetry_enabled] telemetry_protocol: Choice { "forza_dash", "forza_horizon" } = 0,
        "telemetry.protocol", "Telemetry/Data Out (Forza)", "UDP telemetry protocol",
        "forza_dash sends the 311-byte Forza Motorsport Car Dash packet; forza_horizon sends the 324-byte Forza Horizon 4/5 packet.";
    Main [telemetry_enabled] telemetry_target: Text { 64 } = "127.0.0.1:5300",
        "telemetry.target", "Telemetry/Data Out (Forza)", "Target address (IP:port)",
        "Destination IP address and UDP port, e.g. 127.0.0.1:5300 (same PC) or 192.168.1.42:5555 (phone, tablet or second PC on LAN). Also accepts localhost:port, a bare IP (defaults to port 5300) or :port (defaults to 127.0.0.1).";
    Main [telemetry_enabled] telemetry_rate_hz: Int { 10, 120 } = 60,
        "telemetry.rate_hz", "Telemetry/Data Out (Forza)", "Send rate (Hz)",
        "Maximum telemetry packets per second (10-120; Forza games send around 60 Hz).";

    // ── Page 2: Dryverpunk: Advanced ────────────────────────────────────────────────────────────

    Advanced ffb_parking_weight: Float { 0.0, 3.0 } = 1.0,
        "ffb.parking_weight", "Force feedback tuning", "Parking weight (0 = off)",
        "How heavy the steering is when stopped: the wheel's friction and damper at a standstill, fading to their driving level by 5 m/s (friction) and 10 m/s (damper); 1 = the designed level. Some wheel drivers scale these effects too (Moza Pit House's game friction and damper).";
    Advanced ffb_soft_lock: Float { 0.0, 1.0 } = 1.0,
        "ffb.soft_lock", "Force feedback tuning", "Soft-lock wall strength",
        "The wall's force at the car's full lock, as a share of the wheel's full force (not scaled by Master gain). Lower it on a strong direct-drive base. The Soft lock switch below turns the wall off.";
    Advanced ffb_mass_weight: Float { 0.0, 1.0 } = 0.5,
        "ffb.mass_weight", "Force feedback tuning", "Steering weight by car mass (0 = off)",
        "Heavier cars steer heavier: the cornering weight, centering, damper and friction scale with the car's mass against a 1,500 kg car. At 0.5 a 1,930 kg car is about 13% heavier and a 960 kg one 20% lighter; limited to 0.7-1.4 times. Not on motorcycles.";
    Advanced ffb_tire_peak_deg: Float { 1.0, 30.0 } = 12.0,
        "ffb.tire_peak_deg", "Force feedback tuning", "Grip from the tires: light from, degrees",
        "The steering keeps its full weight until the front tires' own slip angle passes this (where they grip hardest), then goes light, so each car goes light at its own limit. Lower goes light sooner.";
    Advanced ffb_tire_fade_deg: Float { 1.0, 45.0 } = 22.0,
        "ffb.tire_fade_deg", "Force feedback tuning", "Grip from the tires: lightest at, degrees",
        "Front tire slip angle at which the steering is at its lightest (30% of its weight). Keep it above the angle it goes light from.";
    Advanced ffb_centering: Float { 0.0, 2.0 } = 1.0,
        "ffb.centering", "Force feedback tuning", "High-speed centering (0 = off)",
        "A pull back to center from the wheel's position above 10 m/s (full by 20 m/s); 1 = the designed level.";
    Advanced ffb_centering_damper: Float { 0.0, 3.0 } = 1.0,
        "ffb.centering_damper", "Force feedback tuning", "High-speed damper (0 = off)",
        "Drag against how fast the wheel turns, above 10 m/s (full by 20 m/s), so a released wheel settles at center instead of swinging past it; 1 = the designed level. Raise it if the wheel still swings, lower it if steering feels sluggish.";
    Advanced ffb_engine_buzz: Float { 0.0, 2.0 } = 1.0,
        "ffb.engine_buzz", "Force feedback tuning", "Engine buzz strength (0 = off)",
        "A faint vibration that rises in strength and pitch with RPM; 1 = the designed level. Plays when no other cue does, or over a lighter road texture. The Engine buzz switch below also turns it off.";
    Advanced ffb_shift_kick: Float { 0.0, 2.0 } = 1.0,
        "ffb.shift_kick", "Force feedback tuning", "Gear shift kick (0 = off)",
        "A short pulse on each gear change while moving; 1 = the designed level.";
    Advanced ffb_device_rate: Choice { "low_250", "normal_500", "high_1000" } = 1,
        "ffb.device_rate", "Force feedback tuning", "Wheel update rate",
        "Updates per second: how often the plugin reads the wheel and sends it the force, apart from the game's frame rate. 500 is the default; 250 for slower machines (still several times the frame rate). The plugin log shows how busy the wheel thread is.";

    Advanced steer_curve: Float { 1.0, 3.0 } = 1.0,
        "steer.curve", "Steering & gearbox tuning", "Steering curve (1 = linear)",
        "Applies scaled^(1/curve): 1 is linear (the default, since Dryverpunk turns off useAlternativeTurnUpdate's squared steering branch); above 1 turns more near center. Ignored on cars while Match VR cabin wheel lock is active in VR.";
    Advanced steer_linear_lock: Bool = true,
        "steer.linear_lock", "Steering & gearbox tuning", "Full steering lock at speed",
        "On (the default), the car's front wheels keep their full steering lock at every speed. Off, the game's own steering applies, which turns the wheels less as speed rises. Turn it off if the game crashes a few seconds into hard acceleration. Off is not compatible with the VR mod (CyberpunkVR Port).";
    Advanced clutch_bite: Float { 0.05, 0.95 } = 0.5,
        "gearbox.clutch_bite", "Steering & gearbox tuning", "Clutch pedal counts as in past",
        "Clutch pedal travel (0..1) past which the gear is disengaged.";
    Advanced prnd_creep: Float { 0.0, 1.0 } = 0.25,
        "gearbox.prnd_creep", "Steering & gearbox tuning", "PRND creep",
        "PRND automatic: the throttle D and R give at a standstill with neither pedal pressed, fading to none at 1.5 m/s (5 km/h), like an automatic creeping. 0: no creep.";
    Advanced rev_match: Bool = true,
        "gearbox.rev_match", "Steering & gearbox tuning", "Rev matching",
        "Manual gearbox assists, all off with this off. A gear engaging while moving sets the engine to the speed that gear needs, and the throttle is cut for a moment while the engine is still over it. The throttle lifts between H-shifter gears shifted without the clutch (0.5 s at most). A clutch pedal let out puts the gear in at once, and a difference in engine speed is felt as a tug: with the pedal down the engine idles unless you rev it, and the throttle is cut for the first 0.6 s while the engine is over the gear's speed. A gear coming in with the paddles, without the clutch or after the automatic clutch revs the engine up and waits for it: 0.12 to 0.25 s, or up to 0.5 s with the throttle closed and the engine over the gear's speed. Strict clutch turns all of it off for the H-shifter, except setting the engine to the gear's speed. Off, the game takes the gear at the engine's speed.";
    Advanced rev_match_ms: Int { 0, 500 } = 150,
        "gearbox.rev_match_ms", "Steering & gearbox tuning", "Rev matching: longest throttle cut (ms)",
        "The longest the throttle stays cut after a gear engages, in milliseconds, while the engine is still over the gear's speed. Shorter pulls again sooner but can spin the wheels; the throttle comes back over 0.1 s.";
    Advanced over_rev_guard: Bool = false,
        "gearbox.over_rev_guard", "Steering & gearbox tuning", "Refuse gears that would over-rev",
        "Manual gearbox: a gear isn't taken above 1.25 times its top speed (1st at motorway speed), and a downshift not above 0.97 times it (it would land on the limiter). The H-shifter's gear stays out and a paddle downshift is refused: pull again once the car is slower. Never the top gear. Off (the default), a gear is only refused where it would turn the engine past its maximum. A refused H-shifter gear needs the clutch pressed again.";
    Advanced free_rev: Bool = false,
        "gearbox.free_rev", "Steering & gearbox tuning", "Free revving with the clutch in",
        "Manual gearbox, with rev matching on: while rolling with a gear selected and the clutch pedal in, the engine follows the throttle between idle and the limiter (so you can blip it before a downshift). Off, the game keeps the engine tied to the wheels. Experimental.";
    Advanced shift_sound: Bool = true,
        "gearbox.shift_sound", "Steering & gearbox tuning", "Gear-change sound",
        "Manual gearbox: the car's own gear-change sound plays as a gear goes in, the one the game's automatic plays. Off, manual shifts are silent.";
    Advanced clutch_slip: Bool = false,
        "gearbox.clutch_slip", "Steering & gearbox tuning", "Clutch slip",
        "Manual gearbox: the clutch pedal slips. Around the bite point (0.2 of the travel either side) the clutch passes only as much of the engine's torque as the pedal lets it, and the engine revs freely above that, so you can hold the revs and slip it to pull away, and a dropped clutch at idle chokes the engine. Forward gears only.";
    Advanced clutch_pull: Bool = true,
        "gearbox.clutch_pull", "Steering & gearbox tuning", "Clutch pulls the engine up",
        "Manual gearbox, with rev matching on: a gear going in with the engine under its speed pulls the engine up quickly, as a clutch does, so the car gets a short tug. Off, the game slows the car down to the engine for up to two seconds. Clutch slip always pulls the engine up while the clutch slips.";
    Advanced free_roll: Bool = true,
        "gearbox.free_roll", "Steering & gearbox tuning", "Roll freely out of gear",
        "Manual gearbox: in neutral or with the clutch in, the car rolls on and down a slope as a real one does, slowed by its tires. Off, the game brakes a car with no gear in and holds it on a slope. The brake or handbrake holds it at a stop either way.";
    Advanced cruise_min_kmh: Float { 10.0, 150.0 } = 30.0,
        "cruise.min_kmh", "Steering & gearbox tuning", "Cruise control lowest speed (km/h)",
        "Cruise control won't come on under this speed, and switches off 5 km/h under it.";
    Advanced cruise_step_kmh: Float { 1.0, 10.0 } = 1.0,
        "cruise.step_kmh", "Steering & gearbox tuning", "Cruise step (km/h)",
        "How far one press of + or - moves the cruise speed. Held, it moves 5 km/h at a time.";
    Advanced other_mods_warning: Bool = true,
        "physics.other_mods_warning", "Steering & gearbox tuning", "Warn about other driving mods",
        "On entering a car whose driving setup another mod changes (Authentic Shift so far), the HUD says which mod and what of it overlaps with Dryverpunk, once a session per mod. The plugin log has a line for each car either way.";
    Advanced uphill_assist: Bool = false,
        "physics.uphill_assist", "Steering & gearbox tuning", "Game's uphill assist",
        "The game pushes cars up slopes of up to 20 degrees (UphillDriveHelper; Authentic Shift's cars have it too). Off, a slope slows a car going up and rolls it back, as it does a real one. Read at game start: restart the game after changing it.";
    Advanced clutch_to_shift: Bool = false,
        "gearbox.clutch_to_shift", "Steering & gearbox tuning", "H-shifter needs the clutch",
        "Manual gearbox: a gear picked with the H-shifter only goes in if the clutch pedal is pressed past its bite point. Without it the rim buzzes and the gearbox stays in neutral until you press the clutch. The paddles never need the clutch. Only for wheels with a clutch pedal. With strict clutch on, the H-shifter always needs the clutch, and a gear without it stalls the engine. Either way a gear goes in without the clutch if the engine is within 5% of the speed it needs (rev matched with the throttle in neutral).";

    Advanced fx_aligning: Bool = true,
        "ffb.fx.aligning", "Force feedback effects", "Aligning torque (cornering weight)",
        "On/off, for testing effects one at a time.";
    Advanced fx_soft_lock: Bool = true,
        "ffb.fx.soft_lock", "Force feedback effects", "Soft lock wall",
        "On/off, for testing effects one at a time.";
    Advanced fx_impact: Bool = true,
        "ffb.fx.impact", "Force feedback effects", "Impact jolt",
        "On/off, for testing effects one at a time.";
    Advanced fx_spring: Bool = true,
        "ffb.fx.spring", "Force feedback effects", "Centering spring",
        "On/off, for testing effects one at a time.";
    Advanced fx_damper: Bool = true,
        "ffb.fx.damper", "Force feedback effects", "Damper",
        "On/off, for testing effects one at a time.";
    Advanced fx_friction: Bool = true,
        "ffb.fx.friction", "Force feedback effects", "Friction",
        "On/off, for testing effects one at a time.";
    Advanced fx_front_buzz: Bool = true,
        "ffb.fx.front_buzz", "Force feedback effects", "Front grip buzz",
        "On/off, for testing effects one at a time.";
    Advanced fx_rear_rumble: Bool = true,
        "ffb.fx.rear_rumble", "Force feedback effects", "Rear slide rumble",
        "On/off, for testing effects one at a time.";
    Advanced fx_wheelspin: Bool = true,
        "ffb.fx.wheelspin", "Force feedback effects", "Wheelspin buzz",
        "On/off, for testing effects one at a time.";
    Advanced fx_thump: Bool = true,
        "ffb.fx.thump", "Force feedback effects", "Thump (hits, landings, bumps)",
        "On/off, for testing effects one at a time.";
    Advanced fx_road: Bool = true,
        "ffb.fx.road", "Force feedback effects", "Road texture",
        "On/off, for testing effects one at a time.";
    Advanced fx_stall: Bool = true,
        "ffb.fx.stall", "Force feedback effects", "Stall shudder and starter",
        "On/off, for testing effects one at a time. Also the starter's crank after a stall.";
    Advanced fx_engine: Bool = true,
        "ffb.fx.engine", "Force feedback effects", "Engine buzz",
        "On/off, for testing effects one at a time.";
    Advanced fx_shift: Bool = true,
        "ffb.fx.shift", "Force feedback effects", "Gear shift kick",
        "On/off, for testing effects one at a time.";
    Advanced fx_limiter: Bool = true,
        "ffb.fx.limiter", "Force feedback effects", "Rev limiter shudder",
        "On/off, for testing effects one at a time.";
    Advanced fx_centering: Bool = true,
        "ffb.fx.centering", "Force feedback effects", "High-speed centering",
        "On/off, for testing effects one at a time.";
    Advanced fx_brake: Bool = true,
        "ffb.fx.brake", "Force feedback effects", "Brake slip buzz and lock-up pulse",
        "A buzz as the front tires start to slip under the brake, and a slower pulse once a front wheel is close to locked.";
    Advanced fx_grind: Bool = true,
        "ffb.fx.grind", "Force feedback effects", "Wall rasp and pull",
        "A rasp and a pull toward a wall or another car you grind along, and the steering keeping its weight there.";
    Advanced fx_flat_tire: Bool = true,
        "ffb.fx.flat_tire", "Force feedback effects", "Flat tire wobble and pull",
        "One soft wobble per turn of a flat tire, and a pull toward a flat front one.";
    Advanced fx_heave: Bool = true,
        "ffb.fx.heave", "Force feedback effects", "Suspension swell",
        "A slow, soft back-and-forth when the front suspension is pressed down (a dip, a landing).";
    Advanced fx_torque_steer: Bool = true,
        "ffb.fx.torque_steer", "Force feedback effects", "Torque steer (front- and all-wheel drive)",
        "A pull under throttle when one front wheel drives more than the other.";
    Advanced fx_water: Bool = true,
        "ffb.fx.water", "Force feedback effects", "Driving into water",
        "A dull thump on entry, then a light rim with some drag, and a short shudder as the engine dies. Off, the wheel acts as on land, without the landing thump and the stall shake.";

    Advanced wheel_rotation_deg: Float { 0.0, 3600.0 } = 0.0,
        "wheel.rotation_deg", "Custom wheel overrides", "Rotation, degrees lock to lock (0 = profile)",
        "The wheel's full rotation as its driver reports it (G HUB's operating range). Below 90 uses the wheel profile's value.";
    Advanced invert_force: Bool = false,
        "wheel.invert_force", "Custom wheel overrides", "Invert force direction",
        "Flip the profile's force sign: use it if the wheel pushes away from center instead of self-centering.";
    Advanced wheel_custom_min_force: Bool = false,
        "wheel.custom_min_force", "Custom wheel overrides", "Custom minimum force",
        "Off, the wheel profile's minimum force applies: 0.04 on Logitech's gear-driven wheels, which have a weak zone near center, and 0 on others, such as direct-drive bases, where a lift feels like a notch at center. On, Minimum force below sets it.";
    Advanced [wheel_custom_min_force] wheel_min_force: Float { 0.0, 0.2 } = 0.0,
        "wheel.min_force", "Custom wheel overrides", "Minimum force",
        "Lifts small forces past the wheel's weak zone near center (0 = off). It ramps in through center, so raising it doesn't add a step on the straight. Used while Custom minimum force is on.";
    Advanced bind_steer: Bind { STEERING, "Turn the wheel to the right" } = PROFILE,
        "wheel.steer", "Custom wheel overrides", "Steering axis",
        "The wheel's steering axis; it has to be on the wheel, which the force feedback turns. Profile: the wheel profile's axis. Click the row, then press the pedal all the way (or turn the wheel right); Apply to keep it. The direction it moved is kept, so a pedal that reads high when released works as it is. Click again to stop listening; middle click on it puts back the profile's.";
    Advanced bind_throttle: Bind { PEDAL, "Press the throttle pedal" } = PROFILE,
        "wheel.throttle", "Custom wheel overrides", "Throttle axis",
        "The throttle pedal, on the wheel or a separate pedal set. Profile: the wheel profile's axis. Click the row, then press the pedal all the way (or turn the wheel right); Apply to keep it. The direction it moved is kept, so a pedal that reads high when released works as it is. Click again to stop listening; middle click on it puts back the profile's.";
    Advanced bind_brake: Bind { PEDAL, "Press the brake pedal" } = PROFILE,
        "wheel.brake", "Custom wheel overrides", "Brake axis",
        "The brake pedal, on the wheel or a separate pedal set. Profile: the wheel profile's axis. Click the row, then press the pedal all the way (or turn the wheel right); Apply to keep it. The direction it moved is kept, so a pedal that reads high when released works as it is. Click again to stop listening; middle click on it puts back the profile's.";
    Advanced bind_clutch: Bind { PEDAL, "Press the clutch pedal" } = PROFILE,
        "wheel.clutch", "Custom wheel overrides", "Clutch axis",
        "The clutch pedal, on the wheel or a separate pedal set. Profile: the wheel profile's axis (none on a wheel without a clutch). Click the row, then press the pedal all the way (or turn the wheel right); Apply to keep it. The direction it moved is kept, so a pedal that reads high when released works as it is. Click again to stop listening; middle click on it puts back the profile's.";
    Advanced bind_shifter_reverse: Bind { SHIFTER, "Move the H-shifter into reverse" } = PROFILE,
        "wheel.shifter_reverse", "Custom wheel overrides", "H-shifter reverse",
        "The H-shifter's reverse gate, on the wheel or a shifter on its own USB device. Profile: the wheel profile's. Click the row, then move the lever into reverse; Apply to keep it. Middle click on it puts back the profile's.";
    Advanced bind_shifter_first_gear: Bind { SHIFTER, "Move the H-shifter into 1st gear" } = PROFILE,
        "wheel.shifter_first_gear", "Custom wheel overrides", "H-shifter 1st gear",
        "The H-shifter's 1st gear; the other gears are the next buttons on the same device. Profile: the wheel profile's, or the button after reverse for a wheel whose profile has no shifter. Click the row, then move the lever into 1st; Apply to keep it. Middle click on it puts back the profile's.";
    Advanced shifter_n_forward_gears: Int { 6, 7 } = 6,
        "wheel.shifter_gears", "Custom wheel overrides", "H-shifter forward gears",
        "How many forward gears the H-shifter has. With 7, the button after 6th gear's is 7th, unless that is reverse's. In a car with more gears than the shifter, 1st also stands for the gear after the shifter's last one, 2nd for the one after that, when the car is at the speed for it.";

    Advanced bind_handbrake_lever: Bind { LEVER, "Pull the handbrake lever" } = UNSET,
        "handbrake.lever", "External handbrake", "Handbrake lever",
        "A standalone USB handbrake lever, read as the game's handbrake as well as the Handbrake input: its axis (pulled past On past below) or, for levers in button mode, its button. Click the row, then pull the lever all the way; Apply to keep it. Middle click on it unsets it.";
    Advanced lever_on_at: Float { 0.05, 0.95 } = 0.3,
        "handbrake.on_at", "External handbrake", "On past",
        "Lever travel (0..1) past which the handbrake is on; it turns off 0.1 lower, so a lever at the line doesn't flicker.";

    Advanced vr_allow_unfocused: Bool = true,
        "vr.allow_unfocused", "VR overrides", "Keep active when desktop window is unfocused",
        "In VR, keep wheel steering, pedals, gearbox, buttons and FFB active while the headset is rendering even if the game's desktop mirror window loses focus. Keyboard keys (Keys group on the Dryverpunk page) still need the desktop window in front.";
    Advanced vr_suppress_hand_steering: Bool = true,
        "vr.suppress_hand_steering", "VR overrides", "Suppress VR steering overrides",
        "Disable CyberpunkVR Port's live steering-curve physics override while the wheel is active and hold steering at center so VR hand-grab input does not fight the wheel. Restored automatically when disabled or unloaded.";

    Advanced debug: Bool = false,
        "debug.enabled", "Debug", "Debug tools",
        "Developer tools: recording (the Record key below, F6 by default: a .drvp recording of the drive and the memory scan together), the memory scan and poke, the method dump, plugin status, drive model and export telemetry in the CET Dryverpunk debug window (shown while the CET overlay is open), and the triage and wheel preset files. Off, none of them run or write files.";
    Advanced [debug] debug_telemetry_dump: Bool = false,
        "debug.telemetry_dump", "Debug", "Record telemetry binary per drive",
        "Only with Debug tools on above. Records every drive to a compact .drvp file (telemetry-<unix>.drvp in the CET mod folder), closed on vehicle exit (paused time, menus and overlays aren't recorded). Includes game/mod versions, generic PC specs, controller list, settings, raw DirectInput/XInput inputs, every FFB value, each device tick, the car physics, the CET mod's readings, and allowlisted driving/menu keys (only while actively driving with the game focused).";
    Advanced [debug] bind_record: Bind { ACTION, "Press the record input" } = "Key: F6",
        "debug.record", "Debug", "Record (debug tools)",
        "Starts or stops a .drvp recording of this drive, with the memory scan, even with Record telemetry binary per drive off. Only with Debug tools on above. Default F6. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
    Advanced [debug] bind_mark: Bind { ACTION, "Press the mark input" } = UNSET,
        "debug.mark", "Debug", "Mark (debug tools)",
        "Adds a marker to the open .drvp recording, for example to line it up with a video of the drive. Only with Debug tools on above. Unset by default. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.";
}
