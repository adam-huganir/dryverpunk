//! The Mod Settings page generator: only `task settings:reds` (a test) runs it.

use super::{Def, Kind, Page, SCHEMA, Settings};

/// Quote text as a redscript string literal.
fn reds_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `shift_mode` -> `ShiftMode`.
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

/// How far the Mod Settings page shifts an int setting up so its range starts at 0 (0 for
/// anything else).
fn int_offset(def: &Def) -> i32 {
    match def.kind {
        Kind::Int { min, .. } if min < 0 => -min,
        _ => 0,
    }
}

/// A slider step of about a hundredth of the range, rounded down to a power of ten.
fn slider_step(min: f32, max: f32) -> f32 {
    10f32.powi((max - min).log10().floor() as i32 - 2)
}

/// Emit one Codeware `ScriptableService` class for a single Mod Settings page (`Page::Main` or
/// `Page::Advanced`).
fn emit_page(lines: &mut Vec<String>, page: Page, defaults: &[String]) {
    let entries: Vec<(&Def, &String)> = SCHEMA
        .iter()
        .zip(defaults)
        .filter(|(d, _)| d.page == page)
        .collect();
    let mut groups: Vec<&str> = Vec::new();
    for (d, _) in &entries {
        if !groups.contains(&d.group) {
            groups.push(d.group);
        }
    }

    lines.push(String::new());
    lines.push(format!(
        "public class {} extends ScriptableService {{",
        page.class_name()
    ));
    for (i, &(d, default)) in entries.iter().enumerate() {
        let group = groups.iter().position(|g| *g == d.group).unwrap_or(0);
        let order = entries[..i]
            .iter()
            .filter(|(e, _)| e.group == d.group)
            .count();
        let mut prop = |name: &str, value: &str| {
            lines.push(format!(
                "  @runtimeProperty(\"ModSettings.{name}\", {})",
                reds_string(value)
            ));
        };
        prop("mod", page.mod_name());
        prop("category", d.group);
        prop("category.order", &group.to_string());
        prop("order", &order.to_string());
        if let Some(dep) = d.dependency {
            prop("dependency", dep);
        }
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
            Kind::Text { max_length } => {
                prop("maxLength", &max_length.to_string());
                ("String".to_string(), reds_string(default))
            }
            Kind::Bind { .. } => {
                prop("maxLength", &crate::input::bind::MAX_TEXT.to_string());
                ("String".to_string(), reds_string(default))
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
    for (d, _) in &entries {
        let value = match d.kind {
            Kind::Choice(_) => format!("ToString(EnumInt(this.{}))", d.field),
            Kind::Int { .. } if int_offset(d) != 0 => {
                format!("ToString(this.{} - {})", d.field, int_offset(d))
            }
            Kind::Text { .. } | Kind::Bind { .. } => format!("this.{}", d.field),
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
        ]
        .map(String::from),
    );
}

/// The Mod Settings pages (docs/using/settings.md#how-it-works): two redscript services
/// (`DryverpunkSettings` and `DryverpunkAdvancedSettings`), generated from `SCHEMA` into
/// `redscript/dryverpunk/settings.reds` (`task settings:reds`; a test checks it's current).
/// Mod Settings shows the fields in the game's menu and saves them in its `user.ini`; each
/// class sends its own values to the plugin (`Dryverpunk_SetNativeSettings`) at start and
/// after each change. Without Mod Settings installed they do nothing (the plugin keeps its
/// defaults).
fn reds() -> String {
    // Checked-in settings.reds always carries release defaults (`false` for debug settings);
    // `task deploy` flips the deployed copy to `true` for debug builds.
    let defaults = Settings::default_for(false).values();

    let mut lines: Vec<String> = vec![
        "// GENERATED from crates/plugin/src/settings/schema.rs by `task settings:reds`; don't edit."
            .into(),
        "// The Dryverpunk and Dryverpunk: Advanced pages in Mod Settings".into(),
        "// (docs/using/settings.md#how-it-works). Each field is one plugin setting; each".into(),
        "// service sends its values to the plugin at start and after each change. Without".into(),
        "// Mod Settings installed they do nothing.".into(),
        String::new(),
        "native func Dryverpunk_SetNativeSettings(text: String) -> String;".into(),
        "native func Dryverpunk_SettingsWarning() -> String;".into(),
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
    for page in Page::ALL {
        emit_page(&mut lines, page, &defaults);
    }
    lines.extend(
        [
            "",
            "// What a bind's row (bind_rows.reds) asks for while it listens, by its field name; \"\"",
            "// for a row that isn't a bind.",
            "public func DryverpunkBindPrompt(name: CName) -> String {",
        ]
        .map(String::from),
    );
    for d in SCHEMA {
        if let Kind::Bind { prompt, .. } = d.kind {
            lines.push(format!(
                "  if Equals(name, n\"{}\") {{ return {}; }}",
                d.field,
                reds_string(prompt)
            ));
        }
    }
    lines.extend(["  return \"\";", "}"].map(String::from));
    lines.extend(
        [
            "",
            "// Mod Settings may fill in the saved values only after a service registers, so",
            "// they're sent again once the player is attached (a save loaded), when they're in place.",
            "// Also shows the legacy-settings warning on the HUD once, in the session that backed up user.ini.",
            "public class DryverpunkSettingsResend extends ScriptableSystem {",
            "  private let warnedLegacy: Bool;",
            "",
            "  private func OnPlayerAttach(request: ref<PlayerAttachRequest>) -> Void {",
            "    let container = GameInstance.GetScriptableServiceContainer();",
            "    let main = container.GetService(n\"DryverpunkSettings\") as DryverpunkSettings;",
            "    if IsDefined(main) {",
            "      main.Resend();",
            "    }",
            "    let advanced = container.GetService(n\"DryverpunkAdvancedSettings\") as DryverpunkAdvancedSettings;",
            "    if IsDefined(advanced) {",
            "      advanced.Resend();",
            "    }",
            "    if !this.warnedLegacy {",
            "      let warning = Dryverpunk_SettingsWarning();",
            "      if StrLen(warning) > 0 {",
            "        this.warnedLegacy = true;",
            "        let bb = GameInstance.GetBlackboardSystem(this.GetGameInstance()).Get(GetAllBlackboardDefs().UI_Notifications);",
            "        if IsDefined(bb) {",
            "          let msg: SimpleScreenMessage;",
            "          msg.isShown = true;",
            "          msg.duration = 12.0;",
            "          msg.message = warning;",
            "          bb.SetVariant(GetAllBlackboardDefs().UI_Notifications.WarningMessage, ToVariant(msg), true);",
            "        }",
            "      }",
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

    /// Each bind's default is a bind its row takes, written as the plugin writes it.
    #[test]
    fn bind_defaults_fit_their_rows() {
        use crate::input::bind::{Bind, WORDS};
        let defaults = Settings::default().values();
        for (d, default) in SCHEMA.iter().zip(defaults) {
            if let Kind::Bind { accepts, .. } = d.kind {
                let bind = Bind::parse(&default, &WORDS);
                assert_eq!(bind.text(&WORDS), default, "{}", d.key);
                assert!(bind.fits(accepts), "{}", d.key);
            }
        }
    }

    /// `redscript/dryverpunk/settings.reds` matches `reds()`. With `DRYVERPUNK_WRITE_REDS`
    /// set (`task settings:reds`) it's rewritten first.
    #[test]
    fn settings_reds_is_current() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../redscript/dryverpunk/settings.reds"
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
    fn dependencies_target_bools_on_the_same_page() {
        for def in SCHEMA {
            let Some(parent_name) = def.dependency else {
                continue;
            };
            assert_ne!(
                parent_name, def.field,
                "{} cannot depend on itself",
                def.key
            );
            let parent = SCHEMA
                .iter()
                .find(|d| d.field == parent_name)
                .unwrap_or_else(|| {
                    panic!(
                        "{}: dependency `{parent_name}` is not a field in SCHEMA",
                        def.key
                    )
                });
            assert_eq!(
                parent.page, def.page,
                "{}: dependency `{parent_name}` must be on the same page",
                def.key
            );
            assert!(
                matches!(parent.kind, Kind::Bool),
                "{}: dependency `{parent_name}` must be a Bool setting",
                def.key
            );
            assert!(
                parent.dependency.is_none(),
                "{}: chained dependency `{parent_name}` -> `{:?}` is unsupported",
                def.key,
                parent.dependency
            );
        }
    }

    #[test]
    fn every_setting_is_sent_by_exactly_one_page() {
        let generated = reds();
        for def in SCHEMA {
            let needle = format!("text = text + \"{}=\"", def.key);
            assert_eq!(
                generated.matches(&needle).count(),
                1,
                "{} must be sent once",
                def.key
            );
        }
    }

    #[test]
    fn slider_steps() {
        assert_eq!(slider_step(0.0, 1.0), 0.01);
        assert_eq!(slider_step(0.0, 0.2), 0.001);
        assert_eq!(slider_step(90.0, 3600.0), 10.0);
    }
}
