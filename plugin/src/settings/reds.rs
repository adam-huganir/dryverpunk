//! The Mod Settings page generator: only `task settings:reds` (a test) runs it.

use super::{Def, Kind, SCHEMA, Settings};

/// Quote text as a redscript string literal.
fn reds_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `input_mode` -> `InputMode`.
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

/// A slider step of about a hundredth of the range, rounded down to a power of ten.
fn slider_step(min: f32, max: f32) -> f32 {
    10f32.powi((max - min).log10().floor() as i32 - 2)
}

/// The Mod Settings page (docs/using/settings.md#how-it-works): a redscript class with one
/// annotated field per setting, generated from `SCHEMA` into
/// `redscript/dryverpunk/settings.reds` (`task settings:reds`; a test checks it's current).
/// Mod Settings shows the fields in the game's menu and saves them in its `user.ini`; the
/// class sends every value to the plugin (`Dryverpunk_SetNativeSettings`) at start and after
/// each change. Without Mod Settings installed it does nothing (the plugin keeps its
/// defaults).
fn reds() -> String {
    let defaults = Settings::default().values();
    let mut groups: Vec<&str> = Vec::new();
    for d in SCHEMA {
        if !groups.contains(&d.group) {
            groups.push(d.group);
        }
    }

    let mut lines: Vec<String> = vec![
        "// GENERATED from plugin/src/settings/schema.rs by `task settings:reds`; don't edit."
            .into(),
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
            Kind::Text { max_length } => {
                prop("maxLength", &max_length.to_string());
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
    for d in SCHEMA {
        let value = match d.kind {
            Kind::Choice(_) | Kind::Key => format!("ToString(EnumInt(this.{}))", d.field),
            Kind::Int { .. } if int_offset(d) != 0 => {
                format!("ToString(this.{} - {})", d.field, int_offset(d))
            }
            Kind::Text { .. } => format!("this.{}", d.field),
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
    fn slider_steps() {
        assert_eq!(slider_step(0.0, 1.0), 0.01);
        assert_eq!(slider_step(0.0, 0.2), 0.001);
        assert_eq!(slider_step(90.0, 3600.0), 10.0);
    }
}
