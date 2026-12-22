// A short message on the HUD (the game's warning line) for `seconds`, from the plugin: a driving
// mod found on the player's car, cruise control and the limiter (plugin/src/tick/mod.rs).
// Returns false with no HUD to show it.
public func DryverpunkNotify(text: String, seconds: Float) -> Bool {
    let game = GetGameInstance();
    let bb = GameInstance.GetBlackboardSystem(game).Get(GetAllBlackboardDefs().UI_Notifications);
    if !IsDefined(bb) {
        return false;
    }
    let msg: SimpleScreenMessage;
    msg.isShown = true;
    msg.duration = seconds;
    msg.message = text;
    bb.SetVariant(GetAllBlackboardDefs().UI_Notifications.WarningMessage, ToVariant(msg), true);
    return true;
}
