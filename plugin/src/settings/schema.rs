//! The list of settings. One entry per setting generates the [`Settings`] struct, its defaults,
//! [`SCHEMA`] (what the Mod Settings pages are generated from) and setting and reading a value by
//! key.

use super::value::{Value, parse};
use super::{DEBUG_DEFAULTS, Def, Kind, Page};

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
    (Key) => {
        i32
    };
    (Text) => {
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
    (@default $other:ident, $default:expr) => { $default };
    (@kind Float { $min:expr, $max:expr }) => { Kind::Float { min: $min, max: $max } };
    (@kind Int { $min:expr, $max:expr }) => { Kind::Int { min: $min, max: $max } };
    (@kind Bool) => { Kind::Bool };
    (@kind Choice { $($name:literal),* }) => { Kind::Choice(&[$($name),*]) };
    (@kind Key) => { Kind::Key };
    (@kind Text { $max_length:expr }) => { Kind::Text { max_length: $max_length } };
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
    Main rev_lights_experimental: Bool = false,
        "wheel.rev_lights_experimental", "Driving", "Rev lights (experimental)",
        "The wheel's rev LEDs follow the RPM, lit through the Logitech driver (G HUB must be running), and blink at the shift point. Turn off if the rim drifts, sticks off center or runs into its stop by itself.";

    Main gearbox_manual: Bool = false,
        "gearbox.manual", "Transmission", "Manual gearbox",
        "The H-shifter's or the paddles' gear is written into the transmission and the game's automatic is blocked (the CET mod sets the game option Vehicle/BlockChangeGear; the plugin's gearbox only runs once that worked).";
    Main [gearbox_manual] shift_mode: Choice { "shifter", "paddles", "both" } = 2,
        "gearbox.shift_mode", "Transmission", "Shift with",
        "Manual gearbox only. Paddles step R, N, 1, 2, ... (R only near a stop) and need no clutch. Both: moving the H-shifter sets the gear, and the paddles go on from there. With H-shifter only, the paddles are the pad's bumpers.";
    Main [gearbox_manual] strict_clutch: Bool = false,
        "gearbox.strict_clutch", "Transmission", "Strict clutch",
        "No automatic clutch: braking to a stop in gear without the clutch stalls (until you press the clutch, pick neutral or let go of the brake), and a gear stalls below its full minimum speed instead of the stall share of it.";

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
        "The wheel's buttons and D-pad reach the game as Xbox controller 0's buttons, so the game's gamepad controls apply: A handbrake, X horn, B exit (hold), D-pad dialogue choices, and so on.";
    Main game_rumble: Bool = false,
        "input.game_rumble", "Wheel preferences", "Pass the game's controller rumble",
        "Off: the game's rumble for Xbox controller 0 is dropped. The G923 (Xbox edition) can receive it and turn the rim by itself while driving. Turn on only to feel rumble on a separate gamepad.";

    Main key_ffb_kill: Key = 0x13,
        "keys.ffb_kill", "Keys", "Force feedback on/off",
        "Each press turns force feedback off or back on: the kill switch, like the wheel's FFB on/off button. Default Pause.";
    Main key_gearbox_toggle: Key = 0,
        "keys.gearbox_toggle", "Keys", "Manual gearbox on/off",
        "Each press turns the manual gearbox (Transmission group) on or off, like the wheel's gearbox button. The Mod Settings page doesn't follow it: the next change on the page sends the page's value again. Unbound by default.";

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
        "telemetry.enabled", "Telemetry out", "Enable UDP telemetry",
        "Stream live vehicle telemetry over UDP to external dashboard apps (Stryder-IT SIM Dashboard, SimHub) or debug receivers.";
    Main [telemetry_enabled] telemetry_protocol: Choice { "forza_dash", "forza_horizon" } = 0,
        "telemetry.protocol", "Telemetry out", "UDP telemetry protocol",
        "forza_dash sends the 311-byte Forza Motorsport Car Dash packet; forza_horizon sends the 324-byte Forza Horizon 4/5 packet.";
    Main [telemetry_enabled] telemetry_target: Text { 64 } = "127.0.0.1:5300",
        "telemetry.target", "Telemetry out", "Target address (IP:port)",
        "Destination IPv4 address and UDP port, e.g. 127.0.0.1:5300 (same PC) or 192.168.1.42:5555 (phone, tablet or second PC on LAN). Also accepts localhost:port, a bare IP (defaults to port 5300) or :port (defaults to 127.0.0.1).";
    Main [telemetry_enabled] telemetry_rate_hz: Int { 10, 120 } = 60,
        "telemetry.rate_hz", "Telemetry out", "Send rate (Hz)",
        "Maximum telemetry packets per second (10-120; Forza games send around 60 Hz).";

    // ── Page 2: Dryverpunk: Advanced ────────────────────────────────────────────────────────────

    Advanced ffb_min_force: Float { 0.0, 0.2 } = 0.04,
        "ffb.min_force", "Force feedback tuning", "Minimum force",
        "Lifts small forces past the wheel's weak zone near center (0 = off). It ramps in through center, so raising it doesn't add a step on the straight.";
    Advanced ffb_mass_weight: Float { 0.0, 1.0 } = 0.5,
        "ffb.mass_weight", "Force feedback tuning", "Steering weight by car mass (0 = off)",
        "Heavier cars steer heavier: the cornering weight, centering, damper and friction scale with the car's mass against a 1,500 kg car. At 0.5 a 1,930 kg car is about 13% heavier and a 960 kg one 20% lighter; limited to 0.7-1.4 times. Not on motorcycles.";
    Advanced ffb_tire_peak_deg: Float { 0.0, 30.0 } = 12.0,
        "ffb.tire_peak_deg", "Force feedback tuning", "Grip from the tires: light from, degrees (0 = off)",
        "The steering keeps its full weight until the front tires' own slip angle passes this (where they grip hardest), then goes light, so each car goes light at its own limit. Lower goes light sooner. 0 uses lateral g against one fixed limit for every car instead.";
    Advanced ffb_tire_fade_deg: Float { 1.0, 45.0 } = 22.0,
        "ffb.tire_fade_deg", "Force feedback tuning", "Grip from the tires: lightest at, degrees",
        "Front tire slip angle at which the steering is at its lightest (30% of its weight). Keep it above the angle it goes light from.";
    Advanced ffb_tire_per_car: Bool = false,
        "ffb.tire_per_car", "Force feedback tuning", "Grip window per car (experimental)",
        "Divides the two tire grip angles by the car's own tire curve scale (TweakDB slipAngleCurveScale, within half to twice), so a car with quick tires goes light at a smaller slip angle. The plugin log's car: line shows the scale and the window. Not confirmed in game yet.";
    Advanced ffb_road_feel: Float { 0.0, 3.0 } = 1.0,
        "ffb.road_feel", "Force feedback tuning", "Road thump (curbs, potholes, landings)",
        "A thud when the front suspension moves fast or its damper force jumps: curbs, potholes, joints, landings. 0 = off.";
    Advanced ffb_texture_feel: Float { 0.0, 3.0 } = 1.0,
        "ffb.texture_feel", "Force feedback tuning", "Road texture by surface",
        "A fine buzz while rolling, by the surface under the front wheels (light on asphalt, strong on dirt and sand), one ripple per half meter of road. 0 = off (only the light floor per surface is left).";
    Advanced ffb_counter_feel: Float { 0.0, 3.0 } = 1.0,
        "ffb.counter_feel", "Force feedback tuning", "Counter-steer pull in a slide",
        "When the rear slides, the rim is pulled toward the angle where the front wheels point the way the car is going, and goes quiet once you have caught the slide. 0 = off.";
    Advanced ffb_torque_steer_feel: Float { 0.0, 3.0 } = 1.0,
        "ffb.torque_steer_feel", "Force feedback tuning", "Torque steer (front- and all-wheel drive)",
        "A pull under throttle when the two front wheels drive unevenly (one spinning more than the other). Rear-drive cars have none. 0 = off.";
    Advanced ffb_water_feel: Float { 0.0, 3.0 } = 1.0,
        "ffb.water_feel", "Force feedback tuning", "Driving into water",
        "A dull thump when the car hits water, stronger with speed and from a drop; then the rim goes light, with some drag while the car still moves, and one short shudder as the engine dies. 0 = off (in water the wheel is just quiet).";
    Advanced abs_enabled: Bool = false,
        "abs.enabled", "Steering & gearbox tuning", "ABS",
        "Optional. While braking, when a wheel is close to locking the brake is let go until it turns again, then comes back a little lower and climbs to find the limit, with a pulse in the rim while it works. Needs the wheels' own speeds (game 2.5).";
    Advanced abs_slip: Float { 0.1, 0.9 } = 0.4,
        "abs.slip", "Steering & gearbox tuning", "ABS: wheel slip that counts as locking",
        "How much slower than the road a braked wheel turns before the ABS lets the brake go: 0 is rolling, 1 is locked. Lower works earlier and more often.";
    Advanced abs_vibration: Float { 0.0, 3.0 } = 1.0,
        "abs.vibration", "Steering & gearbox tuning", "ABS: pulse in the rim (0 = off)",
        "The strength of the pulse while the ABS works.";
    Advanced brake_full_at: Float { 0.5, 1.0 } = 1.0,
        "pedals.brake_full_at", "Steering & gearbox tuning", "Brake pedal: full braking at",
        "The share of the brake pedal's travel that gives full braking. 1 = the pedal as it reads. Lower it (0.8 to 0.85) for pedals with a hard stop near the end of their travel, which otherwise never reach full braking.";
    Advanced ffb_brake_feel: Float { 0.0, 3.0 } = 1.0,
        "ffb.brake_feel", "Force feedback tuning", "Brake buzz and lock-up pulse (0 = off)",
        "A buzz as the front tires start to slip under the brake, growing toward the lock, and a slower pulse once a front wheel is close to locked. From each front wheel's own speed against the road. 1 is the designed level.";
    Advanced ffb_load_feel: Float { 0.0, 2.0 } = 1.0,
        "ffb.load_feel", "Force feedback tuning", "Steering weight follows the front load (0 = off)",
        "The steering gets heavier in a dip and under braking, and lighter (and quieter) over a crest, from the load on the front tires and the body's own weight. 1 is the designed level.";
    Advanced ffb_heave_feel: Float { 0.0, 3.0 } = 1.0,
        "ffb.heave_feel", "Force feedback tuning", "Suspension swell (0 = off)",
        "A slow, soft back-and-forth when the front suspension is pressed down (a dip, a compression, a landing), felt with the wheel straight. 1 is the designed level.";
    Advanced ffb_flat_feel: Float { 0.0, 3.0 } = 1.0,
        "ffb.flat_feel", "Force feedback tuning", "Flat tire wobble and pull (0 = off)",
        "With a flat tire: one soft wobble per turn of the wheel, and the steering pulls toward a flat front tire. 1 is the designed level.";
    Advanced ffb_grind_feel: Float { 0.0, 3.0 } = 1.0,
        "ffb.grind_feel", "Force feedback tuning", "Wall rasp and pull (0 = off)",
        "Grinding along a wall or another car: a rasp, a pull toward it, and the steering doesn't go light from the front slip it causes. 1 is the designed level.";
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
    Advanced steer_linear_lock: Bool = false,
        "steer.linear_lock", "Steering & gearbox tuning", "Full steering lock at speed",
        "On, the car's wheels keep their full steering lock at every speed: the game's speed curve that cuts the lock as speed rises is cancelled by raising the car's maxWheelTurnDeg. Off (the default while a game crash linked to it is open), the game's own taper applies and Dryverpunk leaves maxWheelTurnDeg alone.";
    Advanced clutch_bite: Float { 0.05, 0.95 } = 0.5,
        "gearbox.clutch_bite", "Steering & gearbox tuning", "Clutch pedal counts as in past",
        "Clutch pedal travel (0..1) past which the gear is disengaged.";
    Advanced stall_share: Float { 0.0, 1.0 } = 0.5,
        "gearbox.stall_share", "Steering & gearbox tuning", "Stall share of the gear's minimum speed",
        "Without strict clutch, a gear stalls below this share of its minimum speed.";
    Advanced rev_match: Bool = true,
        "gearbox.rev_match", "Steering & gearbox tuning", "Rev matching",
        "Manual gearbox: when a gear engages while moving, the engine is set to the speed that gear needs at the car's speed, and the throttle is cut while the engine is still over it (clutch in with a gear selected, and for a moment after it engages). Off, the game takes the gear at the engine's speed and spins the wheels up to it.";
    Advanced rev_match_ms: Int { 0, 500 } = 150,
        "gearbox.rev_match_ms", "Steering & gearbox tuning", "Rev matching: longest throttle cut (ms)",
        "The longest the throttle stays cut after a gear engages, in milliseconds, while the engine is still over the gear's speed. Shorter pulls again sooner but can spin the wheels; the throttle comes back over 0.1 s.";
    Advanced over_rev_guard: Bool = true,
        "gearbox.over_rev_guard", "Steering & gearbox tuning", "Refuse gears that would over-rev",
        "Manual gearbox: a gear isn't taken above 1.25 times its top speed (1st at motorway speed), and a downshift not above 0.97 times it (it would land on the limiter). The H-shifter's gear stays out and a paddle downshift waits until the car is slow enough. Never the top gear.";
    Advanced free_rev: Bool = true,
        "gearbox.free_rev", "Steering & gearbox tuning", "Free revving with the clutch in",
        "Manual gearbox, with rev matching on: while rolling with the clutch pedal in or in neutral, the engine follows the throttle between idle and the limiter (so you can blip it before a downshift). Off, the game keeps the engine tied to the wheels. Experimental.";
    Advanced clutch_to_shift: Bool = false,
        "gearbox.clutch_to_shift", "Steering & gearbox tuning", "H-shifter needs the clutch",
        "Manual gearbox: a gear picked with the H-shifter only goes in if the clutch pedal is pressed past its bite point. Without it the rim buzzes and the gearbox stays in neutral until you press the clutch. The paddles never need the clutch. Only for wheels with a clutch pedal.";
    Advanced paddle_dip_ms: Int { 0, 300 } = 0,
        "gearbox.paddle_dip_ms", "Steering & gearbox tuning", "Paddle shift gap (ms)",
        "How long a paddle shift holds the gear out, in milliseconds. 0: straight from gear to gear, like the game's automatic. With the throttle held the engine revs up in the gap.";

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
        "ffb.fx.thump", "Force feedback effects", "Impact thump",
        "On/off, for testing effects one at a time.";
    Advanced fx_road: Bool = true,
        "ffb.fx.road", "Force feedback effects", "Road texture",
        "On/off, for testing effects one at a time.";
    Advanced fx_stall: Bool = true,
        "ffb.fx.stall", "Force feedback effects", "Stall shudder",
        "On/off, for testing effects one at a time.";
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

    Advanced wheel_rotation_deg: Float { 0.0, 3600.0 } = 0.0,
        "wheel.rotation_deg", "Custom wheel overrides", "Rotation, degrees lock to lock (0 = profile)",
        "The wheel's full rotation as its driver reports it (G HUB's operating range). Below 90 uses the wheel profile's value.";
    Advanced invert_force: Bool = false,
        "wheel.invert_force", "Custom wheel overrides", "Invert force direction",
        "Flip the profile's force sign: use it if the wheel pushes away from center instead of self-centering.";
    Advanced steer_axis: Int { -1, 7 } = -1,
        "wheel.steer_axis", "Custom wheel overrides", "Steering axis (-1 = profile)",
        "In order from the lowest value: the wheel profile's axis, then X, Y, Z, Rx, Ry, Rz, slider 0, slider 1.";
    Advanced throttle_axis: Int { -1, 7 } = -1,
        "wheel.throttle_axis", "Custom wheel overrides", "Throttle axis (-1 = profile)",
        "In order from the lowest value: the wheel profile's axis, then X, Y, Z, Rx, Ry, Rz, slider 0, slider 1.";
    Advanced brake_axis: Int { -1, 7 } = -1,
        "wheel.brake_axis", "Custom wheel overrides", "Brake axis (-1 = profile)",
        "In order from the lowest value: the wheel profile's axis, then X, Y, Z, Rx, Ry, Rz, slider 0, slider 1.";
    Advanced clutch_axis: Int { -1, 7 } = -1,
        "wheel.clutch_axis", "Custom wheel overrides", "Clutch axis (-1 = profile)",
        "In order from the lowest value: the wheel profile's axis, then X, Y, Z, Rx, Ry, Rz, slider 0, slider 1.";
    Advanced invert_pedals: Bool = false,
        "wheel.invert_pedals", "Custom wheel overrides", "Invert pedals",
        "Flip the profile's pedal direction (for pedals that read low when released).";
    Advanced invert_throttle: Bool = false,
        "wheel.invert_throttle", "Custom wheel overrides", "Invert throttle",
        "Flip the throttle only, on top of Invert pedals.";
    Advanced invert_brake: Bool = false,
        "wheel.invert_brake", "Custom wheel overrides", "Invert brake",
        "Flip the brake only, on top of Invert pedals.";
    Advanced invert_clutch: Bool = false,
        "wheel.invert_clutch", "Custom wheel overrides", "Invert clutch",
        "Flip the clutch only, on top of Invert pedals.";
    Advanced shifter_reverse_button: Int { -1, 127 } = -1,
        "wheel.shifter_reverse_button", "Custom wheel overrides", "Shifter reverse button (-1 = profile)",
        "The H-shifter's reverse button. Button numbers as the plugin log shows them.";
    Advanced shifter_first_gear_button: Int { -1, 122 } = -1,
        "wheel.shifter_first_gear_button", "Custom wheel overrides", "Shifter 1st gear button (-1 = profile)",
        "The H-shifter's 1st gear button; gears 2-6 are the next five buttons. -1 uses the profile's, or the button after reverse for a wheel whose profile has no shifter.";
    Advanced handbrake_button: Int { -1, 127 } = -1,
        "wheel.handbrake_button", "Custom wheel overrides", "Handbrake button (-1 = profile)",
        "The wheel button that holds the game's handbrake (the pad's A button).";
    Advanced upshift_button: Int { -1, 127 } = -1,
        "wheel.upshift_button", "Custom wheel overrides", "Upshift paddle button (-1 = profile)",
        "Shifts up with the manual gearbox (Transmission: Shift with), otherwise the pad's right bumper.";
    Advanced downshift_button: Int { -1, 127 } = -1,
        "wheel.downshift_button", "Custom wheel overrides", "Downshift paddle button (-1 = profile)",
        "Shifts down with the manual gearbox (Transmission: Shift with), otherwise the pad's left bumper.";
    Advanced ffb_toggle_button: Int { -1, 127 } = -1,
        "wheel.ffb_toggle_button", "Custom wheel overrides", "FFB on/off button (-1 = profile)",
        "Each press turns force feedback off or back on (the kill switch, like its key in the Keys group on the Dryverpunk page). The G923's + button.";
    Advanced gearbox_toggle_button: Int { -1, 127 } = -1,
        "wheel.gearbox_toggle_button", "Custom wheel overrides", "Manual gearbox on/off button (-1 = profile)",
        "Each press turns the manual gearbox (Transmission group on the Dryverpunk page) on or off. The Mod Settings page doesn't follow it: the next change on the page sends the page's value again. The G923's - button.";

    Advanced pedals_enabled: Bool = false,
        "pedals.enabled", "Separate pedals", "Pedals on their own device",
        "Read throttle, brake and clutch from a separate USB pedal set instead of the wheel. The Custom wheel overrides axis settings then pick the pedal device's axes (by default X, Y, Z), and the pedals count as released at the low end (Invert pedals flips it). The plugin log lists every game controller with its VID and PID.";
    Advanced [pedals_enabled] pedals_vid: Int { 0, 65535 } = 0,
        "pedals.vid", "Separate pedals", "Device VID (0 = find by name)",
        "The pedals' USB vendor ID as a decimal number (the log shows it). 0 picks the first controller without force feedback whose name contains \"pedal\".";
    Advanced [pedals_enabled] pedals_pid: Int { 0, 65535 } = 0,
        "pedals.pid", "Separate pedals", "Device PID (0 = any)",
        "The pedals' USB product ID as a decimal number (the log shows it).";

    Advanced lever_enabled: Bool = false,
        "handbrake.enabled", "External handbrake", "External handbrake",
        "Read a standalone USB handbrake lever as the game's handbrake, as well as the wheel's handbrake button. The plugin log lists every game controller with its VID and PID.";
    Advanced [lever_enabled] lever_vid: Int { 0, 65535 } = 0,
        "handbrake.vid", "External handbrake", "Device VID (0 = find by name)",
        "The lever's USB vendor ID as a decimal number (the log shows it). 0 picks the first controller whose name contains \"handbrake\".";
    Advanced [lever_enabled] lever_pid: Int { 0, 65535 } = 0,
        "handbrake.pid", "External handbrake", "Device PID (0 = any)",
        "The lever's USB product ID as a decimal number (the log shows it).";
    Advanced [lever_enabled] lever_axis: Int { -1, 7 } = 0,
        "handbrake.axis", "External handbrake", "Axis (-1 = button)",
        "In order from the lowest value: a button instead (the setting below, for levers in button mode), then X, Y, Z, Rx, Ry, Rz, slider 0, slider 1.";
    Advanced [lever_enabled] lever_button: Int { 0, 127 } = 0,
        "handbrake.button", "External handbrake", "Button (when axis is -1)",
        "The lever's button, for levers in button mode.";
    Advanced [lever_enabled] lever_on_at: Float { 0.05, 0.95 } = 0.3,
        "handbrake.on_at", "External handbrake", "On past",
        "Lever travel (0..1) past which the handbrake is on; it turns off 0.1 lower, so a lever at the line doesn't flicker.";
    Advanced [lever_enabled] lever_invert: Bool = false,
        "handbrake.invert", "External handbrake", "Invert lever",
        "For levers that read high when released.";

    Advanced vr_allow_unfocused: Bool = true,
        "vr.allow_unfocused", "VR overrides", "Keep active when desktop window is unfocused",
        "In VR, keep wheel steering, pedals, gearbox, buttons and FFB active while the headset is rendering even if the game's desktop mirror window loses focus. Keyboard keys (Keys group on the Dryverpunk page) still need the desktop window in front.";
    Advanced vr_suppress_hand_steering: Bool = true,
        "vr.suppress_hand_steering", "VR overrides", "Suppress VR steering overrides",
        "Disable CyberpunkVR Port's live steering-curve physics override while the wheel is active and hold steering at center so VR hand-grab input does not fight the wheel. Restored automatically when disabled or unloaded.";

    Advanced debug: Bool = false,
        "debug.enabled", "Debug", "Debug tools",
        "Developer tools: recording (the Record key below, F6 by default: the CSV and the memory scan together), the memory scan and poke, the method dump, drive model and export telemetry in the CET Dryverpunk window (shown while the CET overlay is open), and the triage and wheel preset files. Off, none of them run or write files.";
    Advanced drive_log: Bool = true,
        "debug.drive_log", "Debug", "Drive log",
        "Writes what the car and the force feedback are doing into the plugin log (red4ext/logs/dryverpunk_plugin-*.log): the car on entering it, a line twice a second while driving, each wheel every two seconds, and gear changes, flat tires, wall contact, jumps and wheel lock as they happen. For reading a drive back afterwards; works without Debug tools.";
    Advanced [debug] debug_telemetry_dump: Bool = false,
        "debug.telemetry_dump", "Debug", "Record telemetry binary per drive",
        "Only with Debug tools on above. Automatically saves a compact binary troubleshooting capture (telemetry-<unix>.drvp in the CET mod folder) while driving and closes it on vehicle exit (paused time, menus and overlays aren't recorded). Includes game/mod versions, generic PC specs, controller list, settings, raw DirectInput/XInput inputs, all 16 FFB effect channels, and allowlisted driving/menu keys (only while actively driving with the game focused).";
    Advanced [debug] key_record: Key = 0x75,
        "keys.record", "Debug", "Record (debug tools)",
        "Starts or stops recording: the telemetry CSV and the memory scan together. Only with Debug tools on above. Default F6.";
}
