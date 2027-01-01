//! Settings (docs/using/settings.md): values set on the Dryverpunk page of Mod Settings in the game
//! menu, which saves them. The plugin is the source of truth for what exists: one list
//! (`schema.rs`) generates the [`Settings`] struct and its defaults, and (as a test, `task
//! settings:reds`, `reds.rs`) the page, `redscript/dryverpunk/settings.reds`. The page sends
//! `key=value` lines (`Dryverpunk_SetNativeSettings`) at start and after every change.
//!
//! To add a setting, add a line to `schema.rs`, read it where it's used, and run `task
//! settings:reds`. To rename one, also add its old name to `migrations.rs`.

pub mod migrations;
#[cfg(test)]
mod reds;
mod schema;
mod value;

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::path::Path;
use std::sync::RwLock;

use dryverpunk_input::telemetry::{self, Protocol, forza};
use dryverpunk_plumbing::paths;
use dryverpunk_plumbing::saved_settings::{Location, saved_value};

pub use schema::{SCHEMA, Settings};

/// Whether debug tools and per-drive binary telemetry dumps default to `true`: on in debug
/// builds (`cargo build` / `task deploy`), off in release builds (`cargo build --release`).
pub const DEBUG_DEFAULTS: bool = cfg!(debug_assertions);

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
    /// Free-form text input (`String` field on the Mod Settings page, `ModSettings.maxLength`).
    Text {
        max_length: u32,
    },
    /// A bind (`input::bind`), kept as its text. On the page it's a text row that listens for
    /// the input when clicked (`redscript/dryverpunk/bind_rows.reds`), asking with `prompt`.
    Bind {
        accepts: crate::input::bind::Accepts,
        /// Only the page generator reads it.
        #[cfg_attr(not(test), allow(dead_code))]
        prompt: &'static str,
    },
}

/// Which Mod Settings page a setting appears on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Main,
    Advanced,
}

impl Page {
    pub const ALL: [Page; 2] = [Page::Main, Page::Advanced];

    #[cfg(test)]
    pub const fn mod_name(self) -> &'static str {
        match self {
            Page::Main => "Dryverpunk",
            Page::Advanced => "Dryverpunk: Advanced",
        }
    }

    pub const fn class_name(self) -> &'static str {
        match self {
            Page::Main => "DryverpunkSettings",
            Page::Advanced => "DryverpunkAdvancedSettings",
        }
    }
}

/// One setting's description. Read by the Mod Settings page generator (`reds`, run as a
/// test), so outside tests only the key and kind are used.
#[cfg_attr(not(test), allow(dead_code))]
pub struct Def {
    pub key: &'static str,
    /// The Rust field name, also the variable name on the Mod Settings page (`reds`).
    pub field: &'static str,
    pub page: Page,
    pub group: &'static str,
    /// Optional `ModSettings.dependency` bool field on the same page.
    pub dependency: Option<&'static str>,
    pub label: &'static str,
    pub kind: Kind,
    pub help: &'static str,
}

static SETTINGS: RwLock<Option<Settings>> = RwLock::new(None);

/// The current settings (the defaults until the Mod Settings page sends some).
pub fn get() -> Settings {
    SETTINGS
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .cloned()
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
    let mut settings = lock.clone().unwrap_or_default();
    let errors = apply_to(&mut settings, text);
    *lock = Some(settings);
    errors
}

/// The settings needed before the page sends any, as Mod Settings saved them.
const SAVED_SWITCHES: [&str; 2] = ["general.enabled", "debug.enabled"];

/// Once, when the plugin loads. One that isn't saved keeps its default.
pub fn load_saved_switches() {
    apply(&saved_switches(&paths::mod_settings_ini()));
}

/// As `key=value` lines.
fn saved_switches(file: &Path) -> String {
    SCHEMA
        .iter()
        .filter(|setting| SAVED_SWITCHES.contains(&setting.key))
        .filter_map(|setting| {
            let location = Location {
                section: setting.page.class_name(),
                name: setting.field,
            };
            let value = saved_value(file, location)?;
            Some(format!("{}={value}\n", setting.key))
        })
        .collect()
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
            self.air_drag = false;
            self.uphill_assist = true;
            self.game_rumble = true;
            self.pad_buttons = false;
            self.hud_wheel = false;
            self.rev_lights = false;
            self.vr_enabled = false;
            self.telemetry_enabled = false;
        }
        self
    }

    /// The UDP telemetry export configuration resolved from the Telemetry/Data Out (Forza) settings.
    /// Returns `Err` if telemetry is enabled and `telemetry.target` cannot be parsed.
    pub fn telemetry_config(&self) -> Result<telemetry::Config, String> {
        let rate_hz = self.telemetry_rate_hz.clamp(10, 120) as u16;
        if !self.telemetry_enabled {
            return Ok(telemetry::Config {
                protocol: Protocol::Off,
                target: SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, forza::DEFAULT_PORT)),
                rate_hz,
            });
        }
        let protocol = match self.telemetry_protocol {
            0 => Protocol::ForzaDash,
            1 => Protocol::ForzaHorizon,
            _ => Protocol::ForzaDash,
        };
        let target = telemetry::parse_target(&self.telemetry_target)?;
        Ok(telemetry::Config {
            protocol,
            target,
            rate_hz,
        })
    }

    /// Every setting as `(key, value)` for troubleshooting captures, redacting non-loopback
    /// addresses in `telemetry.target` so LAN/remote IPs are not leaked.
    pub fn sanitized_entries(&self) -> Vec<(String, String)> {
        SCHEMA
            .iter()
            .zip(self.values())
            .map(|(def, val)| {
                let val = if def.key == "telemetry.target" {
                    redact_target(&val)
                } else {
                    val
                };
                (def.key.to_string(), val)
            })
            .collect()
    }

    /// The FFB effects switched on, as an `ffb::Category` bitmask.
    pub fn ffb_enabled(&self) -> u32 {
        use dryverpunk_core::ffb::Category as C;
        [
            (self.fx_aligning, C::Aligning),
            (self.fx_soft_lock, C::SoftLock),
            (self.fx_impact, C::Impact),
            (self.fx_spring, C::Spring),
            (self.fx_damper, C::Damper),
            (self.fx_friction, C::Friction),
            (self.fx_front_buzz, C::FrontBuzz),
            (self.fx_rear_rumble, C::RearRumble),
            (self.fx_wheelspin, C::Wheelspin),
            (self.fx_thump, C::Thump),
            (self.fx_road, C::Road),
            (self.fx_stall, C::Stall),
            (self.fx_engine, C::Engine),
            (self.fx_shift, C::Shift),
            (self.fx_limiter, C::Limiter),
            (self.fx_centering, C::Centering),
            (self.fx_brake, C::Brake),
            (self.fx_flat_tire, C::FlatTire),
        ]
        .iter()
        .filter(|(on, _)| *on)
        .fold(0, |mask, (_, c)| mask | c.bit())
    }
}

/// Keep loopback targets (`127.0.0.1`, `localhost`, `::1`, `:port`) verbatim and redact any
/// non-loopback IP/host to `<redacted>:<port>`.
fn redact_target(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    match telemetry::parse_target(trimmed) {
        Ok(addr) if addr.ip().is_loopback() => trimmed.to_string(),
        Ok(addr) => format!("<redacted>:{}", addr.port()),
        Err(_) => "<redacted>".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_master_switch_turns_every_feature_off() {
        let mut s = Settings {
            gearbox_manual: true,
            air_drag: true,
            uphill_assist: false,
            hud_wheel: true,
            rev_lights: true,
            telemetry_enabled: true,
            debug_telemetry_dump: true,
            ..Settings::default()
        };
        assert_eq!(s.clone().effective(), s);
        s.enabled = false;
        let e = s.clone().effective();
        assert!(!e.ffb_on && !e.gearbox_manual && !e.pad_buttons && !e.hud_wheel);
        assert!(!e.rev_lights && !e.vr_enabled);
        assert!(!e.telemetry_enabled);
        // The game's own physics.
        assert!(!e.air_drag && e.uphill_assist);
        // A debug tool: stays as set.
        assert!(e.debug_telemetry_dump);
        assert!(e.game_rumble);
        // The saved values stay.
        assert!(s.gearbox_manual && s.ffb_on && !s.game_rumble && s.vr_enabled);
        assert!(s.telemetry_enabled);
        assert!(s.debug_telemetry_dump);
    }

    #[test]
    fn the_saved_switches_are_read_from_their_pages() {
        let file = std::env::temp_dir().join(format!("dryverpunk-{}.ini", std::process::id()));
        std::fs::write(
            &file,
            "[OtherMod]\nenabled = true\n[DryverpunkAdvancedSettings]\ndebug = true\n\
             [DryverpunkSettings]\nffb_on = true\nenabled = false\n",
        )
        .unwrap();
        let text = saved_switches(&file);
        std::fs::remove_file(&file).unwrap();

        let mut s = Settings::default_for(false);
        assert_eq!(apply_to(&mut s, &text), "");
        assert!(!s.enabled && s.debug);
        assert_eq!(text.lines().count(), SAVED_SWITCHES.len());
        assert_eq!(saved_switches(&file), "");
    }

    #[test]
    fn binds_keep_their_text_on_one_line() {
        use crate::input::bind::{Bind, PROFILE, UNSET, WORDS};
        let mut s = Settings::default();
        assert_eq!(s.bind_upshift, PROFILE);
        assert_eq!(s.bind_handbrake_lever, UNSET);
        assert_eq!(Bind::parse(&s.bind_record, &WORDS), Bind::Key(0x75));
        apply_to(
            &mut s,
            "controls.upshift=D-input: Moza SGP (346E:0021) button 2\r\ndebug.record=Key: F9",
        );
        assert_eq!(s.bind_upshift, "D-input: Moza SGP (346E:0021) button 2");
        assert_eq!(Bind::parse(&s.bind_record, &WORDS), Bind::Key(0x78));
    }

    #[test]
    fn defaults() {
        let rel = Settings::default_for(false);
        assert_eq!(rel.ffb_gain, 0.8);
        assert_eq!(rel.steer_range_deg, 540.0);
        assert!(!rel.telemetry_enabled);
        assert_eq!(rel.telemetry_protocol, 0);
        assert!(!rel.debug);
        assert!(!rel.debug_telemetry_dump);

        let dbg = Settings::default_for(true);
        assert!(dbg.debug);
        assert!(dbg.debug_telemetry_dump);
        assert!(!dbg.telemetry_enabled);
        assert_eq!(Settings::default().debug, DEBUG_DEFAULTS);
    }

    #[test]
    fn sanitized_entries_redacts_non_loopback_targets() {
        let mut s = Settings::default_for(false);
        let entry = |s: &Settings| {
            s.sanitized_entries()
                .into_iter()
                .find(|(k, _)| k == "telemetry.target")
                .unwrap()
                .1
        };
        assert_eq!(entry(&s), "127.0.0.1:5300");
        s.telemetry_target = "192.168.1.42:5555".into();
        assert_eq!(entry(&s), "<redacted>:5555");
        s.telemetry_target = "localhost:5300".into();
        assert_eq!(entry(&s), "localhost:5300");
    }

    #[test]
    fn applies_clamps_and_reports() {
        let mut s = Settings::default();
        let errors = apply_to(
            &mut s,
            "ffb.gain=0,5\nsteer.range_deg=5000\nwheel.invert_force=1\ngearbox.shift_mode=paddles\nnope=1\ntelemetry.rate_hz=abc\n",
        );
        assert_eq!(s.ffb_gain, 0.5);
        assert_eq!(s.steer_range_deg, 3600.0);
        assert!(s.invert_force);
        assert_eq!(s.shift_mode, 1);
        assert_eq!(s.telemetry_rate_hz, 60);
        assert_eq!(errors.lines().count(), 2);
        assert!(errors.contains("nope"));
    }

    #[test]
    fn text_setting_parses_telemetry_target() {
        let mut s = Settings::default();
        assert_eq!(s.telemetry_target, "127.0.0.1:5300");
        assert_eq!(
            s.telemetry_config().expect("off ignores target").protocol,
            Protocol::Off
        );
        assert_eq!(
            apply_to(
                &mut s,
                "telemetry.enabled=1\ntelemetry.protocol=forza_horizon\ntelemetry.target=192.168.1.42:5555"
            ),
            ""
        );
        let cfg = s.telemetry_config().expect("valid target");
        assert_eq!(cfg.protocol, Protocol::ForzaHorizon);
        assert_eq!(cfg.target, "192.168.1.42:5555".parse().unwrap());
        apply_to(&mut s, "telemetry.target=not-an-ip");
        assert!(s.telemetry_config().is_err());
        apply_to(&mut s, "telemetry.enabled=0");
        assert_eq!(
            s.telemetry_config()
                .expect("disabled ignores bad target")
                .protocol,
            Protocol::Off
        );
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
            ("ffb.fx.brake", C::Brake),
            ("ffb.fx.flat_tire", C::FlatTire),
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
