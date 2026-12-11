// The H-shifter's handbrake gate, learned by the plugin (plugin/src/input/shifter_handbrake.rs).
// The plugin calls this when the lever went into a gate while "Learn handbrake gate" was on: it
// sets the gate on the Dryverpunk page, turns learning off and saves both in Mod Settings'
// user.ini. The page's listener then sends them to the plugin like any change.

@if(ModuleExists("ModSettingsModule"))
public func DryverpunkSettings_SaveHandbrakeGate(button: Int32) -> Bool {
    let found = 0;
    for category in ModSettings.GetCategories(n"Dryverpunk") {
        for configVar in ModSettings.GetVars(n"Dryverpunk", category) {
            let name = configVar.GetName();
            if Equals(name, n"shifter_handbrake_gate") {
                let gate = configVar as ModConfigVarInt32;
                if IsDefined(gate) {
                    // The page shows the setting 1 higher, so -1 (the profile's 4th gear) is 0.
                    gate.SetValue(button + 1);
                    found += 1;
                }
            } else {
                if Equals(name, n"shifter_handbrake_learn") {
                    let learn = configVar as ModConfigVarBool;
                    if IsDefined(learn) {
                        learn.SetValue(false);
                        found += 1;
                    }
                }
            }
        }
    }
    if found == 0 {
        return false;
    }
    ModSettings.AcceptChanges();
    return found == 2;
}

@if(!ModuleExists("ModSettingsModule"))
public func DryverpunkSettings_SaveHandbrakeGate(button: Int32) -> Bool {
    return false;
}
