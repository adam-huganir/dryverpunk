//! The scripts' copies of the `Dryverpunk_Hud` and `Dryverpunk_Ffb` indices match the plugin's
//! [`Hud`](super::hud::Hud) and `FfbValue` enums: the redscript `DryverpunkHudValue` enum
//! (`natives.reds`) and the CET mod's `Plugin.HUD` and `Plugin.FFB` tables (`plugin_bridge.lua`).
//! The input listener's action list (`input_actions.reds`) matches `telemetry::frame::game_action`.

const HUD_RS: &str = include_str!("hud.rs");
const TELEMETRY_RS: &str = include_str!("telemetry.rs");
const NATIVES_REDS: &str = include_str!("../../../../redscript/dryverpunk/natives.reds");
const HUD_LAYOUT_REDS: &str = include_str!("../../../../redscript/dryverpunk/hud_layout.reds");
const INPUT_ACTIONS_REDS: &str =
    include_str!("../../../../redscript/dryverpunk/input_actions.reds");
const BRIDGE_LUA: &str = include_str!("../../../../cet/dryverpunk/plugin_bridge.lua");

/// The lines between `start` and the next line that is only `end`.
fn block<'a>(text: &'a str, start: &str, end: &str) -> Vec<&'a str> {
    let from = text
        .find(start)
        .unwrap_or_else(|| panic!("`{start}` not found"));
    text[from + start.len()..]
        .lines()
        .take_while(|line| line.trim() != end)
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//") && !line.starts_with("--"))
        .collect()
}

/// A Rust enum's variant names, in order (unit variants, one per line).
fn rust_variants(source: &str, start: &str) -> Vec<String> {
    block(source, start, "}")
        .into_iter()
        .filter_map(|line| line.strip_suffix(','))
        .map(String::from)
        .collect()
}

/// `name = index,` entries.
fn assignments(source: &str, start: &str, end: &str) -> Vec<(String, usize)> {
    block(source, start, end)
        .into_iter()
        .map(|line| {
            let (name, index) = line
                .trim_end_matches(',')
                .split_once('=')
                .unwrap_or_else(|| panic!("not `name = index`: {line}"));
            let index = index.trim().parse().expect("an index");
            (name.trim().to_string(), index)
        })
        .collect()
}

fn snake_case(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

fn numbered(names: &[String], rename: fn(&str) -> String) -> Vec<(String, usize)> {
    names
        .iter()
        .enumerate()
        .map(|(i, name)| (rename(name), i))
        .collect()
}

#[test]
fn hud_indices_match_the_scripts() {
    let hud = rust_variants(HUD_RS, "pub enum Hud {");
    assert!(hud.len() > 20, "parsed {hud:?}");
    assert_eq!(
        assignments(NATIVES_REDS, "enum DryverpunkHudValue {", "}"),
        numbered(&hud, str::to_string),
        "natives.reds DryverpunkHudValue"
    );
    assert_eq!(
        assignments(BRIDGE_LUA, "Plugin.HUD = {", "}"),
        numbered(&hud, snake_case),
        "plugin_bridge.lua Plugin.HUD"
    );
}

/// The HUD's names for the vibration cues (`hud_layout.reds`), by `ffb::Cue` number.
#[test]
fn the_hud_names_every_cue() {
    let names = block(
        HUD_LAYOUT_REDS,
        "func DryverpunkCueName(cue: Int32) -> String {",
        "}",
    );
    // The first is `Cue::None`, shown as "-".
    for (cue, name) in dryverpunk_core::ffb::Cue::NAMES.iter().enumerate().skip(1) {
        let case = format!("case {cue}: return");
        assert!(
            names.iter().any(|line| line.starts_with(&case)),
            "{name} has no `{case}`"
        );
    }
}

#[test]
fn ffb_indices_match_the_scripts() {
    let ffb = rust_variants(TELEMETRY_RS, "enum FfbValue {");
    assert!(ffb.len() > 20, "parsed {ffb:?}");
    assert_eq!(
        assignments(BRIDGE_LUA, "Plugin.FFB = {", "}"),
        numbered(&ffb, snake_case),
        "plugin_bridge.lua Plugin.FFB"
    );
}

#[test]
fn game_actions_match_the_script() {
    use dryverpunk_input::telemetry::frame::game_action;

    let names: Vec<String> = block(INPUT_ACTIONS_REDS, "return [", "];")
        .into_iter()
        .map(|line| {
            line.trim_end_matches(',')
                .strip_prefix("n\"")
                .and_then(|l| l.strip_suffix('"'))
                .unwrap_or_else(|| panic!("not `n\"Name\"`: {line}"))
                .to_string()
        })
        .collect();
    assert_eq!(names, game_action::GAME_ACTIONS, "input_actions.reds");
    assert_eq!(
        game_action::GAME_MASK,
        (1u16 << game_action::GAME_ACTIONS.len()) - 1
    );
}
