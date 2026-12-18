// A short message on the HUD (the game's warning line), from the plugin: a driving mod found on
// the player's car (plugin/src/tick/mod.rs, other_mods). Returns false with no HUD to show it.
public func DryverpunkNotify(text: String) -> Bool {
    let game = GetGameInstance();
    let bb = GameInstance.GetBlackboardSystem(game).Get(GetAllBlackboardDefs().UI_Notifications);
    if !IsDefined(bb) {
        return false;
    }
    let msg: SimpleScreenMessage;
    msg.isShown = true;
    msg.duration = 12.0;
    msg.message = text;
    bb.SetVariant(GetAllBlackboardDefs().UI_Notifications.WarningMessage, ToVariant(msg), true);
    return true;
}
