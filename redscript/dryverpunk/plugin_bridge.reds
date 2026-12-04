// What the HUD script tells the plugin each frame, because the plugin can't read script
// blackboards or the tire checks itself: whether the game's autodrive is on, and which tires
// are flat.

// The game's autodrive: the autodrive blackboard's AutoDriveEnabled (what the game's own HUD
// listens to; the vehicle blackboard's IsAutopilotOn doesn't change).
public func DryverpunkAutodriveOn(game: GameInstance) -> Bool {
    let board = GameInstance.GetBlackboardSystem(game).Get(GetAllBlackboardDefs().UI_AutodriveData);
    return IsDefined(board) && board.GetBool(GetAllBlackboardDefs().UI_AutodriveData.AutoDriveEnabled);
}

// The flat tires as a bitmask in the physics wheel order (front left, front right, rear right,
// rear left). Only the one tire GetFlatTireIndex names is known: the toggle event
// (vehicleToggleBrokenTireEvent) isn't visible to scripts, so more than one flat shows as
// one until another source is found. Assumes the tire numbering is the wheel order; the CSV's
// "flat tire mask" and "flat tire index" are there to check it.
public func DryverpunkFlatMask(game: GameInstance) -> Int32 {
    let wheeled = GetMountedVehicle(GetPlayer(game)) as WheeledObject;
    if !IsDefined(wheeled) { return 0; }
    if !VehicleComponent.HasFlatTire(game, wheeled.GetEntityID()) { return 0; }
    return DryverpunkBit(wheeled.GetFlatTireIndex());
}

// Every frame, even with the widgets off or out of the car: the plugin's force depends on it.
// Returns whether autodrive is on.
public func DryverpunkReportToPlugin(game: GameInstance) -> Bool {
    let autopilot = DryverpunkAutodriveOn(game);
    Dryverpunk_SetAutodrive(autopilot);
    Dryverpunk_SetFlatTires(DryverpunkFlatMask(game));
    return autopilot;
}
