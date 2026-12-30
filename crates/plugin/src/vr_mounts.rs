//! Per-car mounts of the VR dash HUD (docs/using/vr-compatibility.md): where the panel sits
//! from the car's `steering_wheel` slot and how it's tilted. The table is
//! `crates/plugin/data/vr-dash-mounts.txt`, compiled in; a car not in it gets [`FALLBACK`], a
//! motorcycle [`BIKE_FALLBACK`].
//!
//! Debug builds add [`editor`]: numpad keys that move and tilt the current car's panel live and
//! save it back into that file in the source tree.

use std::collections::HashMap;
use std::sync::LazyLock;

use red4ext_rs::types::TweakDbId;

/// Where the panel sits: its centre from the `steering_wheel` slot along the car's axes (m),
/// fixed angles (deg) where set, else the automatic tilt toward the driver's eyes
/// (`crate::vr::auto_tilt`), and its size as a multiple of the 0.60 x 0.30 m quad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mount {
    pub right: f32,
    pub up: f32,
    pub fwd: f32,
    pub yaw: Option<f32>,
    pub pitch: Option<f32>,
    pub scale: f32,
}

/// The mount of a car not in the table, and of fields a line leaves out: the Herrera Outlaw's,
/// left of the wheel hub on the dash, tilted toward the driver.
pub const FALLBACK: Mount = Mount {
    right: -0.27,
    up: 0.13,
    fwd: 0.185,
    yaw: None,
    pitch: None,
    scale: 1.32,
};

/// The mount of a motorcycle not in the table: a motorcycle has no `steering_wheel` slot, so the
/// HUD measures from a point above the bars (`vr_dash.reds`), and this sits the panel just left of
/// it at the quad's own size.
pub const BIKE_FALLBACK: Mount = Mount {
    right: -0.25,
    up: 0.0,
    fwd: 0.0,
    yaw: None,
    pitch: None,
    scale: 1.0,
};

/// The mount of a vehicle not in the table.
fn fallback(bike: bool) -> Mount {
    if bike { BIKE_FALLBACK } else { FALLBACK }
}

/// Offsets beyond this (m) are a typo, not a dash.
const MAX_OFFSET: f32 = 1.5;
/// Fixed angles beyond this (deg) would show the panel edge-on or from behind.
const MAX_ANGLE: f32 = 89.0;
/// The panel's size range, as a multiple of the quad.
const MIN_SCALE: f32 = 0.25;
const MAX_SCALE: f32 = 3.0;

const TABLE_TEXT: &str = include_str!("../data/vr-dash-mounts.txt");

/// The table, by [`key`]. A bad file fails the plugin's tests, so here it just loads what parses.
static TABLE: LazyLock<HashMap<u64, Mount>> = LazyLock::new(|| {
    parse(TABLE_TEXT)
        .unwrap_or_default()
        .into_iter()
        .map(|(name, mount)| (key(TweakDbId::new(&name)), mount))
        .collect()
});

/// A record's hash and name length: the parts a name gives. A game record can also carry its
/// TweakDB offset, which a name doesn't.
fn key(record: TweakDbId) -> u64 {
    u64::from(record) & 0xFF_FFFF_FFFF
}

/// The mount for the vehicle with record `record` (`bike`: a motorcycle): the debug editor's while
/// it has one, else the table's, else [`fallback`].
pub fn mount_for(record: TweakDbId, bike: bool) -> Mount {
    let key = key(record);
    #[cfg(debug_assertions)]
    if let Some(mount) = editor::mount_for(key, bike) {
        return mount;
    }
    stored(key, bike)
}

/// The compiled-in mount for `key`, or [`fallback`].
fn stored(key: u64, bike: bool) -> Mount {
    TABLE.get(&key).copied().unwrap_or_else(|| fallback(bike))
}

/// Parses the table: `(record name, mount)` per car line, in file order. `#` starts a comment.
/// Errors name the line.
pub fn parse(text: &str) -> Result<Vec<(String, Mount)>, String> {
    let mut cars = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let n = index + 1;
        let line = line.split('#').next().unwrap_or("").trim();
        let mut words = line.split_whitespace();
        let Some(name) = words.next() else { continue };
        let mut mount = FALLBACK;
        for word in words {
            let (field, value) = word
                .split_once('=')
                .ok_or_else(|| format!("line {n}: `{word}` is not field=value"))?;
            let number = || {
                value
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| format!("line {n}: {field}={value} is not a number"))
            };
            let angle = || -> Result<Option<f32>, String> {
                if value == "auto" {
                    return Ok(None);
                }
                let v = number()?;
                if v.abs() > MAX_ANGLE {
                    return Err(format!(
                        "line {n}: {field}={value} is beyond +/-{MAX_ANGLE}"
                    ));
                }
                Ok(Some(v))
            };
            let offset = || -> Result<f32, String> {
                let v = number()?;
                if v.abs() > MAX_OFFSET {
                    return Err(format!(
                        "line {n}: {field}={value} is beyond +/-{MAX_OFFSET} m"
                    ));
                }
                Ok(v)
            };
            match field {
                "right" => mount.right = offset()?,
                "up" => mount.up = offset()?,
                "forward" => mount.fwd = offset()?,
                "yaw" => mount.yaw = angle()?,
                "pitch" => mount.pitch = angle()?,
                "scale" => {
                    let v = number()?;
                    if !(MIN_SCALE..=MAX_SCALE).contains(&v) {
                        return Err(format!(
                            "line {n}: scale={value} is outside {MIN_SCALE}..{MAX_SCALE}"
                        ));
                    }
                    mount.scale = v;
                }
                _ => return Err(format!("line {n}: unknown field `{field}`")),
            }
        }
        if cars.iter().any(|(other, _)| other == name) {
            return Err(format!("line {n}: {name} is listed twice"));
        }
        cars.push((name.to_owned(), mount));
    }
    Ok(cars)
}

/// One table line for `name`.
#[cfg(any(debug_assertions, test))]
pub fn format_line(name: &str, mount: &Mount) -> String {
    let angle = |a: Option<f32>| a.map_or_else(|| "auto".to_owned(), |a| format!("{a:.1}"));
    format!(
        "{name}  right={:.3} up={:.3} forward={:.3} yaw={} pitch={} scale={:.2}",
        mount.right,
        mount.up,
        mount.fwd,
        angle(mount.yaw),
        angle(mount.pitch),
        mount.scale
    )
}

/// `text` with `name`'s line set to `mount`: replaced where it is, else added at the end.
/// Comments and the other lines stay as they are.
#[cfg(any(debug_assertions, test))]
pub fn with_line(text: &str, name: &str, mount: &Mount) -> String {
    let line = format_line(name, mount);
    let mut out = String::with_capacity(text.len() + line.len() + 1);
    let mut replaced = false;
    for existing in text.lines() {
        let car = existing
            .split('#')
            .next()
            .unwrap_or("")
            .split_whitespace()
            .next();
        if car == Some(name) && !replaced {
            out.push_str(&line);
            replaced = true;
        } else {
            out.push_str(existing);
        }
        out.push('\n');
    }
    if !replaced {
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// The debug build's mount editor: numpad keys, read with the game's window in front, move and
/// tilt the current car's panel live; the readout shows on the panel; Num * saves it into
/// `crates/plugin/data/vr-dash-mounts.txt` in the source tree this build came from.
///
/// | Key | Action |
/// |---|---|
/// | Num / | Edit mode on/off |
/// | Num 4 / 6 | Left / right |
/// | Num 8 / 2 | Up / down |
/// | Num 9 / 3 | Forward / back |
/// | Num 7 / 1 | Yaw: face more left / right (from the automatic angle at first) |
/// | Num + / - | Pitch: face more up / down (from the automatic angle at first) |
/// | Page Up / Page Down | Panel larger / smaller |
/// | Num 5 | Step: 1 cm, 1 deg, 5 % size; 5 mm, 0.5 deg, 2 %; 1 mm, 0.1 deg, 1 % |
/// | Num 0 | This car back to the fallback mount, automatic tilt |
/// | Num . | Undo the edits since the last save |
/// | Num * | Save this car's line |
///
/// NumLock must be on: with it off, Windows sends the numpad as arrow and paging keys. Numpad
/// Enter can't be told from Enter by key state, so saving uses Num *.
#[cfg(debug_assertions)]
pub mod editor {
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use red4ext_rs::types::TweakDbId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        VIRTUAL_KEY, VK_ADD, VK_DECIMAL, VK_DIVIDE, VK_MULTIPLY, VK_NEXT, VK_NUMPAD0, VK_NUMPAD1,
        VK_NUMPAD2, VK_NUMPAD3, VK_NUMPAD4, VK_NUMPAD5, VK_NUMPAD6, VK_NUMPAD7, VK_NUMPAD8,
        VK_NUMPAD9, VK_PRIOR, VK_SUBTRACT,
    };

    use super::{
        MAX_ANGLE, MAX_OFFSET, MAX_SCALE, MIN_SCALE, Mount, fallback, key, stored, with_line,
    };
    use crate::game::types::Vector4;

    /// The table in the source tree: where saves go.
    const SOURCE_TABLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/data/vr-dash-mounts.txt");
    /// A held nudge key repeats after this...
    const REPEAT_DELAY: Duration = Duration::from_millis(300);
    /// ...then this often.
    const REPEAT_EVERY: Duration = Duration::from_millis(60);
    /// (m, deg, size) per press.
    const STEPS: [(f32, f32, f32, &str); 3] = [
        (0.01, 1.0, 0.05, "1cm 1deg 5%"),
        (0.005, 0.5, 0.02, "5mm 0.5deg 2%"),
        (0.001, 0.1, 0.01, "1mm 0.1deg 1%"),
    ];

    #[derive(Clone, Copy)]
    enum Action {
        Toggle,
        Right(f32),
        Up(f32),
        Fwd(f32),
        Yaw(f32),
        Pitch(f32),
        Scale(f32),
        Step,
        Reset,
        Revert,
        Save,
    }

    impl Action {
        fn repeats(self) -> bool {
            matches!(
                self,
                Self::Right(_)
                    | Self::Up(_)
                    | Self::Fwd(_)
                    | Self::Yaw(_)
                    | Self::Pitch(_)
                    | Self::Scale(_)
            )
        }
    }

    const KEYS: [(VIRTUAL_KEY, Action); 17] = [
        (VK_DIVIDE, Action::Toggle),
        (VK_NUMPAD4, Action::Right(-1.0)),
        (VK_NUMPAD6, Action::Right(1.0)),
        (VK_NUMPAD8, Action::Up(1.0)),
        (VK_NUMPAD2, Action::Up(-1.0)),
        (VK_NUMPAD9, Action::Fwd(1.0)),
        (VK_NUMPAD3, Action::Fwd(-1.0)),
        // Yaw turns the face toward the car's right as it grows: Num 7 faces it more left.
        (VK_NUMPAD7, Action::Yaw(-1.0)),
        (VK_NUMPAD1, Action::Yaw(1.0)),
        (VK_ADD, Action::Pitch(1.0)),
        (VK_SUBTRACT, Action::Pitch(-1.0)),
        (VK_PRIOR, Action::Scale(1.0)),
        (VK_NEXT, Action::Scale(-1.0)),
        (VK_NUMPAD5, Action::Step),
        (VK_NUMPAD0, Action::Reset),
        (VK_DECIMAL, Action::Revert),
        (VK_MULTIPLY, Action::Save),
    ];

    struct Editor {
        on: bool,
        step: usize,
        /// The car the HUD last asked about, by [`key`].
        car: Option<u64>,
        /// Whether that car is a motorcycle.
        bike: bool,
        /// Mounts being edited, by car.
        edits: BTreeMap<u64, Mount>,
        /// Mounts saved this session: the compiled-in table is older than the file now.
        saved: BTreeMap<u64, Mount>,
        /// When each held key fires next (`None`: not held).
        held: [Option<Instant>; KEYS.len()],
        message: String,
    }

    static EDITOR: Mutex<Editor> = Mutex::new(Editor {
        on: false,
        step: 0,
        car: None,
        bike: false,
        edits: BTreeMap::new(),
        saved: BTreeMap::new(),
        held: [None; KEYS.len()],
        message: String::new(),
    });

    fn editor() -> std::sync::MutexGuard<'static, Editor> {
        EDITOR.lock().unwrap_or_else(|e| e.into_inner())
    }

    impl Editor {
        fn stored(&self, car: u64) -> Mount {
            self.saved
                .get(&car)
                .copied()
                .unwrap_or_else(|| stored(car, self.bike))
        }

        fn current(&self, car: u64) -> Mount {
            self.edits
                .get(&car)
                .copied()
                .unwrap_or_else(|| self.stored(car))
        }
    }

    /// The mount being edited or saved this session for `car`, if any. Records `car` as the
    /// one the keys edit.
    pub(super) fn mount_for(car: u64, bike: bool) -> Option<Mount> {
        let mut ed = editor();
        ed.car = Some(car);
        ed.bike = bike;
        ed.edits.get(&car).or_else(|| ed.saved.get(&car)).copied()
    }

    /// Each tick: reads the keys (only with the game's window in front) and applies them.
    /// `adjust` is the Mod Settings fine adjustment (right, up, forward) on top of the mount,
    /// for seeding a fixed angle from the automatic one.
    pub fn poll(focused: bool, adjust: [f32; 3]) {
        let now = Instant::now();
        let mut ed = editor();
        let mut fired = Vec::new();
        for (i, (vk, action)) in KEYS.into_iter().enumerate() {
            // Only the toggle while edit mode is off: the numpad stays the game's.
            let down = focused && (ed.on || i == 0) && crate::window::down(vk);
            match (down, ed.held[i]) {
                (false, _) => ed.held[i] = None,
                (true, None) => {
                    fired.push(action);
                    ed.held[i] = Some(now + REPEAT_DELAY);
                }
                (true, Some(next)) if action.repeats() && now >= next => {
                    fired.push(action);
                    ed.held[i] = Some(now + REPEAT_EVERY);
                }
                (true, Some(_)) => {}
            }
        }
        for action in fired {
            apply(&mut ed, action, adjust);
        }
    }

    fn apply(ed: &mut Editor, action: Action, adjust: [f32; 3]) {
        if let Action::Toggle = action {
            ed.on = !ed.on;
            ed.message.clear();
            return;
        }
        if let Action::Step = action {
            ed.step = (ed.step + 1) % STEPS.len();
            return;
        }
        let Some(car) = ed.car else {
            ed.message = "no car: get in one".to_owned();
            return;
        };
        let (dist, deg, size, _) = STEPS[ed.step];
        let mut m = ed.current(car);
        let auto = || {
            crate::vr::auto_tilt(Vector4 {
                x: m.right + adjust[0],
                y: m.up + adjust[1],
                z: m.fwd + adjust[2],
                w: 0.0,
            })
        };
        let nudge = |v: f32, by: f32, max: f32| round((v + by).clamp(-max, max));
        match action {
            Action::Right(s) => m.right = nudge(m.right, s * dist, MAX_OFFSET),
            Action::Up(s) => m.up = nudge(m.up, s * dist, MAX_OFFSET),
            Action::Fwd(s) => m.fwd = nudge(m.fwd, s * dist, MAX_OFFSET),
            Action::Yaw(s) => {
                let from = m.yaw.unwrap_or_else(|| auto().0);
                m.yaw = Some(nudge(from, s * deg, MAX_ANGLE));
            }
            Action::Pitch(s) => {
                let from = m.pitch.unwrap_or_else(|| auto().1);
                m.pitch = Some(nudge(from, s * deg, MAX_ANGLE));
            }
            Action::Scale(s) => {
                m.scale = round((m.scale + s * size).clamp(MIN_SCALE, MAX_SCALE));
            }
            Action::Reset => m = fallback(ed.bike),
            Action::Revert => m = ed.stored(car),
            Action::Save => {
                ed.message = save(ed, car);
                return;
            }
            Action::Toggle | Action::Step => {}
        }
        ed.edits.insert(car, m);
        ed.message.clear();
    }

    /// To the table's precision, so what's saved is what's shown.
    fn round(v: f32) -> f32 {
        (v * 1000.0).round() / 1000.0
    }

    /// Writes `car`'s line into the source table. Returns the readout's message.
    fn save(ed: &mut Editor, car: u64) -> String {
        let (_, record) = crate::natives::car::vehicle_info();
        if record.is_empty() || key(TweakDbId::new(&record)) != car {
            return "not saved: no record name for this car from CET yet".to_owned();
        }
        let mount = ed.current(car);
        let result = std::fs::read_to_string(SOURCE_TABLE)
            .and_then(|text| std::fs::write(SOURCE_TABLE, with_line(&text, &record, &mount)));
        let env = <crate::Dryverpunk as red4ext_rs::PluginOps>::env();
        match result {
            Ok(()) => {
                ed.saved.insert(car, mount);
                ed.edits.remove(&car);
                crate::log::info!(
                    env,
                    "VR dash mount saved to {SOURCE_TABLE}: {}",
                    super::format_line(&record, &mount)
                );
                "saved".to_owned()
            }
            Err(e) => {
                crate::log::warn!(env, "VR dash mount not saved to {SOURCE_TABLE}: {e}");
                format!("not saved: {e}")
            }
        }
    }

    /// The readout on the panel while edit mode is on (empty while it's off).
    pub fn text() -> String {
        let ed = editor();
        if !ed.on {
            return String::new();
        }
        let Some(car) = ed.car else {
            return "DASH EDIT  no car".to_owned();
        };
        let m = ed.current(car);
        let (record, record_car) = {
            let (_, record) = crate::natives::car::vehicle_info();
            let matches = !record.is_empty() && key(TweakDbId::new(&record)) == car;
            (record, matches)
        };
        let name = if record_car { record.as_str() } else { "?" };
        let angle = |a: Option<f32>| a.map_or_else(|| "auto".to_owned(), |a| format!("{a:+.1}"));
        let state = if !ed.message.is_empty() {
            ed.message.clone()
        } else if m == ed.stored(car) {
            "saved".to_owned()
        } else {
            "UNSAVED".to_owned()
        };
        format!(
            "DASH EDIT  {name}\nR {:+.3}  U {:+.3}  F {:+.3}  YAW {}  PITCH {}  SIZE {:.2}\nSTEP {}  {state}",
            m.right,
            m.up,
            m.fwd,
            angle(m.yaw),
            angle(m.pitch),
            m.scale,
            STEPS[ed.step].3,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checked_in_table_parses() {
        let cars = parse(TABLE_TEXT).unwrap();
        for (name, _) in &cars {
            assert!(
                name.starts_with("Vehicle."),
                "{name} is not a vehicle record"
            );
        }
    }

    #[test]
    fn lines_round_trip() {
        let mount = Mount {
            right: -0.22,
            up: 0.041,
            fwd: 0.1,
            yaw: None,
            pitch: Some(-12.5),
            scale: 1.15,
        };
        let text = format_line("Vehicle.v_test", &mount);
        assert_eq!(
            text,
            "Vehicle.v_test  right=-0.220 up=0.041 forward=0.100 yaw=auto pitch=-12.5 scale=1.15"
        );
        assert_eq!(
            parse(&text).unwrap(),
            vec![("Vehicle.v_test".to_owned(), mount)]
        );
    }

    #[test]
    fn missing_fields_take_the_fallback() {
        let cars = parse("Vehicle.v_a up=0.1  # comment\n# only a comment\n\n").unwrap();
        assert_eq!(
            cars,
            vec![(
                "Vehicle.v_a".to_owned(),
                Mount {
                    up: 0.1,
                    ..FALLBACK
                }
            )]
        );
    }

    #[test]
    fn bad_lines_are_errors() {
        assert!(parse("Vehicle.v_a right=x").is_err());
        assert!(parse("Vehicle.v_a right=2.0").is_err());
        assert!(parse("Vehicle.v_a yaw=95").is_err());
        assert!(parse("Vehicle.v_a size=1").is_err());
        assert!(parse("Vehicle.v_a scale=5").is_err());
        assert!(parse("Vehicle.v_a right").is_err());
        assert!(parse("Vehicle.v_a\nVehicle.v_a").is_err());
    }

    #[test]
    fn saving_replaces_the_line_or_adds_one() {
        let text = "# header\nVehicle.v_a  right=0.000 # note\nVehicle.v_b\n";
        let m = Mount {
            right: 0.5,
            ..FALLBACK
        };
        let replaced = with_line(text, "Vehicle.v_a", &m);
        assert_eq!(
            replaced,
            format!(
                "# header\n{}\nVehicle.v_b\n",
                format_line("Vehicle.v_a", &m)
            )
        );
        let added = with_line(text, "Vehicle.v_c", &m);
        assert_eq!(added, format!("{text}{}\n", format_line("Vehicle.v_c", &m)));
        assert_eq!(parse(&added).unwrap().len(), 3);
    }

    #[test]
    fn unlisted_bikes_get_their_own_fallback() {
        let unlisted = key(TweakDbId::new("Vehicle.v_not_in_the_table"));
        assert_eq!(stored(unlisted, false), FALLBACK);
        assert_eq!(stored(unlisted, true), BIKE_FALLBACK);
        let apollo = key(TweakDbId::new(
            "Vehicle.v_sportbike3_brennan_apollo_player_02",
        ));
        assert_ne!(stored(apollo, true), BIKE_FALLBACK);
    }

    #[test]
    fn keys_ignore_the_tweakdb_offset() {
        let id = TweakDbId::new("Vehicle.v_sport1_quadra_turbo_player");
        assert_eq!(key(id.with_tdb_offset(1234)), key(id));
    }
}
