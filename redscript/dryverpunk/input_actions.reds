// The game's own input actions while driving (handbrake, horn, lights, ...), passed to the
// plugin for `.drvp` dumps (crates/plugin/src/natives/input.rs). The game only calls a listener for
// input it received itself, so keys typed into an overlay (Steam, Discord, CET) never get here.

native func Dryverpunk_GameAction(index: Int32, down: Bool) -> Void;

// The actions reported, by index: bit `index` of `dump_format::game_action` (the names are the
// game's, from r6/config/inputContexts.xml). A plugin test checks this list against it.
public func DryverpunkGameActionNames() -> array<CName> {
    return [
        n"Handbrake",
        n"VehicleHorn",
        n"CycleLights",
        n"Exit",
        n"ToggleVehCamera",
        n"VehicleCameraReset",
        n"VehicleInverseCameraToggle",
        n"HoldAutodrive",
        n"EnterCombatMode",
        n"VehicleSiren",
        n"VehicleInsideWheel"
    ];
}

public class DryverpunkInputListener extends IScriptable {
    // Reports presses and releases; never consumes the action.
    protected cb func OnAction(action: ListenerAction, consumer: ListenerActionConsumer) -> Bool {
        let names = DryverpunkGameActionNames();
        let index = ArrayFindFirst(names, ListenerAction.GetName(action));
        if index < 0 {
            return false;
        }
        if ListenerAction.IsButtonJustPressed(action) {
            Dryverpunk_GameAction(index, true);
        } else if ListenerAction.IsButtonJustReleased(action) {
            Dryverpunk_GameAction(index, false);
        } else if Equals(ListenerAction.GetType(action), gameinputActionType.AXIS_CHANGE) {
            Dryverpunk_GameAction(index, ListenerAction.GetValue(action) > 0.5);
        }
        return false;
    }
}

// Listens to the allowlisted actions on the player while one is attached (a save loaded).
public class DryverpunkInputActions extends ScriptableSystem {
    private let listener: ref<DryverpunkInputListener>;
    private let player: wref<PlayerPuppet>;

    private func OnPlayerAttach(request: ref<PlayerAttachRequest>) -> Void {
        let player = request.owner as PlayerPuppet;
        if !IsDefined(player) {
            return;
        }
        this.Unregister();
        this.listener = new DryverpunkInputListener();
        this.player = player;
        for name in DryverpunkGameActionNames() {
            player.RegisterInputListener(this.listener, name);
        }
    }

    private func OnPlayerDetach(request: ref<PlayerDetachRequest>) -> Void {
        this.Unregister();
    }

    private func Unregister() {
        let player = this.player;
        if IsDefined(player) && IsDefined(this.listener) {
            player.UnregisterInputListener(this.listener);
        }
        this.player = null;
    }
}
