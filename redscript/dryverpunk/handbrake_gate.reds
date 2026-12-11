// The H-shifter's handbrake gate row on the Dryverpunk page (plugin/src/input/shifter_handbrake.rs),
// set from the lever like a key binding: click the row and it listens; the plugin reads the wheel
// and puts the next wheel button pressed into the row (DryverpunkSettings_HandbrakeGateCaptured),
// where Apply saves it with the rest of the page. Click again to stop listening.
//
// The row is Mod Settings' Int row (ModStngsSelectorControllerInt). The game's script compiler only
// takes the game's own classes in @wrapMethod and @addMethod, so this hooks the row's game base
// classes, SettingsSelectorController (Setup) and SettingsSelectorControllerRange (the value
// text), and acts only for the gate's setting.

native func Dryverpunk_ListenHandbrakeGate(on: Bool) -> Void;

// The row that listens, if one does: the plugin's call puts the button there.
public class DryverpunkHandbrakeGateRow extends ScriptableService {
    public let row: wref<SettingsSelectorControllerRange>;

    public static func Get() -> ref<DryverpunkHandbrakeGateRow> {
        return GameInstance.GetScriptableServiceContainer().GetService(n"DryverpunkHandbrakeGateRow") as DryverpunkHandbrakeGateRow;
    }

    public static func Listening(row: ref<SettingsSelectorControllerRange>) -> Bool {
        let holder = DryverpunkHandbrakeGateRow.Get();
        return IsDefined(holder) && IsDefined(holder.row) && holder.row == row;
    }

    // Start (or with false, stop) listening on `row`, and tell the plugin.
    public static func Listen(row: ref<SettingsSelectorControllerRange>, on: Bool) -> Void {
        let holder = DryverpunkHandbrakeGateRow.Get();
        if IsDefined(holder) {
            if on {
                holder.row = row;
            } else {
                holder.row = null;
            }
        }
        Dryverpunk_ListenHandbrakeGate(on);
    }
}

@if(ModuleExists("ModSettingsModule"))
@addMethod(SettingsSelectorController)
private func DryverpunkIsGateRow() -> Bool {
    let configVar = this.m_SettingsEntry as ModConfigVarInt32;
    return IsDefined(configVar) && Equals(configVar.GetName(), n"shifter_handbrake_gate");
}

// The Int row's Setup reaches this through super.Setup; the callback is the Range method below.
@if(ModuleExists("ModSettingsModule"))
@wrapMethod(SettingsSelectorController)
public func Setup(entry: ref<ConfigVar>, isPreGame: Bool) -> Void {
    wrappedMethod(entry, isPreGame);
    if this.DryverpunkIsGateRow() {
        this.RegisterToCallback(n"OnRelease", this, n"OnDryverpunkGateRelease");
    }
}

@if(ModuleExists("ModSettingsModule"))
@addMethod(SettingsSelectorControllerRange)
protected cb func OnDryverpunkGateRelease(e: ref<inkPointerEvent>) -> Bool {
    if e.IsAction(n"click") {
        let on = !DryverpunkHandbrakeGateRow.Listening(this);
        DryverpunkHandbrakeGateRow.Listen(this, on);
        if on {
            inkTextRef.SetText(this.m_ValueText, "Move the H-shifter into the gate");
        } else {
            this.Refresh();
        }
    }
    return false;
}

// The captured gate, already 1 higher as the page shows it: set, and the row reads it back
// (the Int row's OnUpdateValue), marked changed for Apply like a drag of its slider.
@if(ModuleExists("ModSettingsModule"))
@addMethod(SettingsSelectorControllerRange)
public func DryverpunkSetGate(value: Int32) -> Void {
    let configVar = this.m_SettingsEntry as ModConfigVarInt32;
    if IsDefined(configVar) {
        configVar.SetValue(value);
    }
    this.OnUpdateValue();
    this.Refresh();
}

// Called by the plugin with the wheel button pressed while the row listened. False if the row
// is gone (the page closed).
@if(ModuleExists("ModSettingsModule"))
public func DryverpunkSettings_HandbrakeGateCaptured(button: Int32) -> Bool {
    let holder = DryverpunkHandbrakeGateRow.Get();
    if !IsDefined(holder) {
        return false;
    }
    let row = holder.row;
    holder.row = null;
    if !IsDefined(row) {
        return false;
    }
    // The page shows the setting 1 higher, so -1 (the profile's 4th gear) is 0.
    row.DryverpunkSetGate(button + 1);
    return true;
}

@if(!ModuleExists("ModSettingsModule"))
public func DryverpunkSettings_HandbrakeGateCaptured(button: Int32) -> Bool {
    return false;
}
