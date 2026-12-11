// The H-shifter handbrake gate's row on the Dryverpunk page (plugin/src/input/handbrake_bind.rs),
// set like a key binding: click the row and it listens, its label asking for the gate; the plugin
// writes the next H-shifter gate the lever goes into into the row
// (DryverpunkSettings_HandbrakeBindCaptured), where Apply saves it with the rest of the page. Click
// again to stop listening. A middle click on the row unsets it (the plugin sees the button while the
// pointer is over the row: DryverpunkSettings_HandbrakeBindUnset).
//
// The row is Mod Settings' text row: the game's SettingsSelectorController with a
// ModStngsTextRowController attached, which starts typing on a click that isn't handled yet. The
// input still takes the keyboard, so listening and writing a bind take it away again. The
// game's script compiler only takes the game's own classes in @wrapMethod and @addMethod, so this
// hooks SettingsSelectorController, which sets up first: its click handler runs before the typing
// one and marks the click handled.

native func Dryverpunk_ListenHandbrakeBind(on: Bool) -> Void;
native func Dryverpunk_HoverHandbrakeBind(on: Bool) -> Void;

// The row that listens and the row under the pointer, if any: the plugin's calls write there.
public class DryverpunkHandbrakeBindRow extends ScriptableService {
    public let listening: wref<SettingsSelectorController>;
    public let hovered: wref<SettingsSelectorController>;
    // The listening row's label, put back when it stops.
    public let label: String;

    public static func Get() -> ref<DryverpunkHandbrakeBindRow> {
        return GameInstance.GetScriptableServiceContainer().GetService(n"DryverpunkHandbrakeBindRow") as DryverpunkHandbrakeBindRow;
    }
}

@if(ModuleExists("ModSettingsModule"))
@addMethod(SettingsSelectorController)
private func DryverpunkIsBindRow() -> Bool {
    let configVar = this.m_SettingsEntry as ModConfigVarString;
    return IsDefined(configVar) && Equals(configVar.GetName(), n"handbrake_bind");
}

@if(ModuleExists("ModSettingsModule"))
@addMethod(SettingsSelectorController)
private func DryverpunkBindWidget(path: CName) -> ref<inkWidget> {
    let root = this.GetRootWidget() as inkCompoundWidget;
    if !IsDefined(root) {
        return null;
    }
    return root.GetWidgetByPath(inkWidgetPath.Build(path));
}

@if(ModuleExists("ModSettingsModule"))
@wrapMethod(SettingsSelectorController)
public func Setup(entry: ref<ConfigVar>, isPreGame: Bool) -> Void {
    wrappedMethod(entry, isPreGame);
    if !this.DryverpunkIsBindRow() {
        return;
    }
    // Clicks go to the box, not the text input, so this row's handler sees them first.
    let input = this.DryverpunkBindWidget(n"layout/container/text_input");
    if IsDefined(input) {
        input.SetInteractive(false);
    }
    let box = this.DryverpunkBindWidget(n"layout/container");
    if IsDefined(box) {
        box.RegisterToCallback(n"OnRelease", this, n"OnDryverpunkBindRelease");
    }
    // The label too: the row's root isn't interactive on a text row, so a click there went nowhere.
    this.GetRootWidget().SetInteractive(true);
    this.RegisterToCallback(n"OnRelease", this, n"OnDryverpunkBindRelease");
    this.RegisterToCallback(n"OnHoverOver", this, n"OnDryverpunkBindHoverOver");
    this.RegisterToCallback(n"OnHoverOut", this, n"OnDryverpunkBindHoverOut");
}

// The page closing takes the row down: stop listening and forget the pointer, so the gate pulls
// again at once and a later middle click unsets nothing.
@if(ModuleExists("ModSettingsModule"))
@addMethod(SettingsSelectorController)
protected cb func OnUninitialize() -> Bool {
    let holder = DryverpunkHandbrakeBindRow.Get();
    if IsDefined(holder) {
        if holder.listening == this {
            holder.listening = null;
            Dryverpunk_ListenHandbrakeBind(false);
        }
        if holder.hovered == this {
            holder.hovered = null;
            Dryverpunk_HoverHandbrakeBind(false);
        }
    }
    return false;
}

// End any typing into the row and take the keyboard from its input, so a key pressed to bind
// isn't also typed into the text.
@if(ModuleExists("ModSettingsModule"))
@addMethod(SettingsSelectorController)
public func DryverpunkStopTyping() -> Void {
    let typing = this.GetRootWidget().GetControllerByType(n"ModStngsTextRowController") as ModStngsTextRowController;
    if IsDefined(typing) && typing.IsEditing() {
        typing.EndEdit(false);
    }
    let input = this.DryverpunkBindWidget(n"layout/container/text_input") as inkTextInput;
    if IsDefined(input) {
        input.RequestUnfocus();
    }
}

// Ask for the gate in the row's label while listening, or put the label back. (The text row
// hides its own placeholder, and the box keeps showing the gate set now.)
@if(ModuleExists("ModSettingsModule"))
@addMethod(SettingsSelectorController)
public func DryverpunkShowListening(on: Bool) -> Void {
    let holder = DryverpunkHandbrakeBindRow.Get();
    if !IsDefined(holder) {
        return;
    }
    if on {
        holder.label = inkTextRef.GetText(this.m_LabelText);
        inkTextRef.SetText(this.m_LabelText, "Move the H-shifter into the gate");
    } else if NotEquals(holder.label, "") {
        inkTextRef.SetText(this.m_LabelText, holder.label);
    }
}

@if(ModuleExists("ModSettingsModule"))
@addMethod(SettingsSelectorController)
protected cb func OnDryverpunkBindRelease(e: ref<inkPointerEvent>) -> Bool {
    if e.IsHandled() || !(e.IsAction(n"click") || e.IsAction(n"tap")) {
        return false;
    }
    e.Handle();
    this.DryverpunkStopTyping();
    let holder = DryverpunkHandbrakeBindRow.Get();
    if !IsDefined(holder) {
        return false;
    }
    let on = !IsDefined(holder.listening) || holder.listening != this;
    if on {
        if IsDefined(holder.listening) {
            holder.listening.DryverpunkShowListening(false);
        }
        holder.listening = this;
    } else {
        holder.listening = null;
    }
    this.DryverpunkShowListening(on);
    Dryverpunk_ListenHandbrakeBind(on);
    return true;
}

@if(ModuleExists("ModSettingsModule"))
@addMethod(SettingsSelectorController)
protected cb func OnDryverpunkBindHoverOver(e: ref<inkPointerEvent>) -> Bool {
    let holder = DryverpunkHandbrakeBindRow.Get();
    if IsDefined(holder) {
        holder.hovered = this;
    }
    Dryverpunk_HoverHandbrakeBind(true);
    return false;
}

@if(ModuleExists("ModSettingsModule"))
@addMethod(SettingsSelectorController)
protected cb func OnDryverpunkBindHoverOut(e: ref<inkPointerEvent>) -> Bool {
    let holder = DryverpunkHandbrakeBindRow.Get();
    if IsDefined(holder) && holder.hovered == this {
        holder.hovered = null;
    }
    Dryverpunk_HoverHandbrakeBind(false);
    return false;
}

// A bind's text into the row, as if typed there: the row shows as changed until Apply.
@if(ModuleExists("ModSettingsModule"))
@addMethod(SettingsSelectorController)
public func DryverpunkSetBind(text: String) -> Void {
    let configVar = this.m_SettingsEntry as ModConfigVarString;
    if IsDefined(configVar) {
        configVar.SetValue(text);
    }
    this.DryverpunkStopTyping();
    this.DryverpunkShowListening(false);
    // Mod Settings' Refresh wrap puts the setting's text in the row's input.
    this.Refresh();
}

// Called by the plugin with the input pressed while the row listened. False if the row is gone
// (the page closed).
@if(ModuleExists("ModSettingsModule"))
public func DryverpunkSettings_HandbrakeBindCaptured(text: String) -> Bool {
    let holder = DryverpunkHandbrakeBindRow.Get();
    if !IsDefined(holder) {
        return false;
    }
    let row = holder.listening;
    holder.listening = null;
    if !IsDefined(row) {
        return false;
    }
    row.DryverpunkSetBind(text);
    return true;
}

// Called by the plugin on a middle click with the pointer over the row: back to the default
// (unset). Stops listening too.
@if(ModuleExists("ModSettingsModule"))
public func DryverpunkSettings_HandbrakeBindUnset() -> Bool {
    let holder = DryverpunkHandbrakeBindRow.Get();
    if !IsDefined(holder) {
        return false;
    }
    if IsDefined(holder.listening) {
        holder.listening.DryverpunkShowListening(false);
        holder.listening = null;
    }
    let row = holder.hovered;
    if !IsDefined(row) {
        return false;
    }
    let configVar = row.m_SettingsEntry as ModConfigVarString;
    if IsDefined(configVar) {
        row.DryverpunkSetBind(configVar.GetDefaultValue());
    }
    return true;
}

// Called by the plugin when the row stopped listening on its timeout: the label comes back.
@if(ModuleExists("ModSettingsModule"))
public func DryverpunkSettings_HandbrakeBindStopped() -> Bool {
    let holder = DryverpunkHandbrakeBindRow.Get();
    if !IsDefined(holder) || !IsDefined(holder.listening) {
        return false;
    }
    holder.listening.DryverpunkShowListening(false);
    holder.listening = null;
    return true;
}

@if(!ModuleExists("ModSettingsModule"))
public func DryverpunkSettings_HandbrakeBindStopped() -> Bool {
    return false;
}

@if(!ModuleExists("ModSettingsModule"))
public func DryverpunkSettings_HandbrakeBindCaptured(text: String) -> Bool {
    return false;
}

@if(!ModuleExists("ModSettingsModule"))
public func DryverpunkSettings_HandbrakeBindUnset() -> Bool {
    return false;
}
