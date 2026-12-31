// The Vehicle binds (crates/plugin/src/tick/mod.rs, `Probe::vehicle_actions`): the plugin calls
// `DryverpunkVehicle_Act` when a bind is pressed or released, and the car the player drives
// is acted on directly, with no pad button in between.
//
// `vehicleELightType` in scripts is a plain list (Head 0, Brake 1, LeftBlinker 2,
// RightBlinker 3, Reverse 4, Interior 5, Utility 6, Default 7, Blinkers 8), so lights are
// always named, never built from numbers.

// The controllers live on `VehicleComponent`, which keeps them private.
@addMethod(VehicleComponent)
public func DryverpunkLights() -> ref<vehicleController> {
    return this.GetVehicleController();
}

@addMethod(VehicleComponent)
public func DryverpunkLightsPS() -> ref<vehicleControllerPS> {
    return this.GetVehicleControllerPS();
}

// The game keeps its crystal dome toggle private.
@addMethod(VehicleComponent)
public func DryverpunkToggleCrystalDome(on: Bool) {
    this.ToggleCrystalDome(on);
}

// A spoiler moved by its bind stays where it was put: the game's own speed rule (deploy and
// retract at set speeds) is skipped for that car until the player leaves it.
@addField(VehicleComponent)
public let dryverpunkManualSpoiler: Bool;

@wrapMethod(VehicleComponent)
protected final func OnVehicleSpeedChange(speed: Float) -> Void {
    if !this.dryverpunkManualSpoiler {
        wrappedMethod(speed);
        return;
    }
    let hasSpoiler = this.m_hasSpoiler;
    this.m_hasSpoiler = false;
    wrappedMethod(speed);
    this.m_hasSpoiler = hasSpoiler;
}

// The blinkers flash by themselves only for the game's own scripted cars, so a timer flashes
// them: each tick turns the lit ones off or on again. A tick of a chain already replaced (the
// blinker switched or stopped since) does nothing, so only one chain runs.
public class DryverpunkBlinkTick extends DelayCallback {
    public let system: wref<DryverpunkVehicleLights>;
    public let chain: Int32;

    public func Call() -> Void {
        if IsDefined(this.system) {
            this.system.Blink(this.chain);
        }
    }
}

// The light toggles Dryverpunk turned on: the game keeps no player state for them.
public class DryverpunkVehicleLights extends ScriptableSystem {
    // Half a flash: about 1.4 flashes a second, as a car's.
    private let halfPeriod: Float = 0.35;
    private let car: wref<VehicleObject>;
    private let interior: Bool;
    private let utility: Bool;
    // 0 none, 1 left, 2 right, 3 hazards.
    private let blinker: Int32;
    private let lit: Bool;
    // The blink chain running; a new one replaces it.
    private let chain: Int32;
    // The car whose horn the Horn bind turned on, to turn it off on release even once the
    // player has left it.
    private let hornCar: wref<VehicleObject>;
    // The headlight flash: the car, and the mode to go back to on release.
    private let flashCar: wref<VehicleObject>;
    private let flashFrom: vehicleELightMode;

    // Moving to another car turns the toggled lights off on the one left, so a car's lights
    // and these toggles always agree (another car's start off).
    public func Use(car: wref<VehicleObject>) {
        if !IsDefined(this.car) || NotEquals(this.car.GetEntityID(), car.GetEntityID()) {
            this.StopBlinker();
            let controller = this.Controller();
            if IsDefined(controller) {
                if this.interior {
                    controller.ToggleLights(false, vehicleELightType.Interior);
                }
                if this.utility {
                    controller.ToggleLights(false, vehicleELightType.Utility);
                }
            }
            if IsDefined(this.car) {
                this.car.GetVehicleComponent().dryverpunkManualSpoiler = false;
            }
            this.car = car;
            this.interior = false;
            this.utility = false;
        }
    }

    public func HornOn(car: wref<VehicleObject>) {
        this.HornOff();
        this.hornCar = car;
        car.ToggleHorn(true);
    }

    public func HornOff() {
        if IsDefined(this.hornCar) {
            this.hornCar.ToggleHorn(false);
        }
        this.hornCar = null;
    }

    // High beams while the bind is held, then back to the mode before.
    public func FlashOn(car: wref<VehicleObject>) {
        this.FlashOff();
        let ps = car.GetVehicleComponent().DryverpunkLightsPS();
        this.flashCar = car;
        this.flashFrom = ps.GetHeadLightMode();
        ps.SetHeadLightMode(vehicleELightMode.HighBeams);
    }

    public func FlashOff() {
        if IsDefined(this.flashCar) {
            this.flashCar.GetVehicleComponent().DryverpunkLightsPS().SetHeadLightMode(this.flashFrom);
        }
        this.flashCar = null;
    }

    // Turns a left or right blinker off once the wheel has come back from a turn (the plugin's
    // self-cancelling blinker); the hazards stay on. Returns the one flashing now.
    public func CancelBlinker() -> Int32 {
        if this.blinker == 1 || this.blinker == 2 {
            this.StopBlinker();
        }
        return this.blinker;
    }

    public func FlipInterior() -> Bool {
        this.interior = !this.interior;
        this.Controller().ToggleLights(this.interior, vehicleELightType.Interior);
        return this.interior;
    }

    public func FlipUtility() -> Bool {
        this.utility = !this.utility;
        this.Controller().ToggleLights(this.utility, vehicleELightType.Utility);
        return this.utility;
    }

    // Sets blinker `which` (1 left, 2 right, 3 hazards) flashing, or stops it if it's the
    // one flashing. Returns the one flashing now.
    public func FlipBlinker(which: Int32) -> Int32 {
        let was = this.blinker;
        this.StopBlinker();
        if was != which {
            this.blinker = which;
            this.lit = false;
            this.Blink(this.chain);
        }
        return this.blinker;
    }

    // One half flash of chain `chain`, then its next is queued, while the player still drives
    // the car.
    public func Blink(chain: Int32) {
        if chain != this.chain || this.blinker == 0 {
            return;
        }
        if !this.Driving() {
            this.StopBlinker();
            return;
        }
        this.lit = !this.lit;
        this.SetBlinkers(this.lit);
        let tick = new DryverpunkBlinkTick();
        tick.system = this;
        tick.chain = chain;
        GameInstance.GetDelaySystem(this.GetGameInstance()).DelayCallback(tick, this.halfPeriod);
    }

    private func StopBlinker() {
        if this.blinker != 0 && IsDefined(this.car) {
            this.SetBlinkers(false);
        }
        this.blinker = 0;
        this.lit = false;
        // Any tick still queued now belongs to a finished chain.
        this.chain += 1;
    }

    private func SetBlinkers(on: Bool) {
        let controller = this.Controller();
        if !IsDefined(controller) {
            return;
        }
        let left = this.blinker == 1 || this.blinker == 3;
        let right = this.blinker == 2 || this.blinker == 3;
        controller.ToggleLights(on && left, vehicleELightType.LeftBlinker);
        controller.ToggleLights(on && right, vehicleELightType.RightBlinker);
    }

    private func Controller() -> ref<vehicleController> {
        if !IsDefined(this.car) {
            return null;
        }
        return this.car.GetVehicleComponent().DryverpunkLights();
    }

    private func Driving() -> Bool {
        let game = this.GetGameInstance();
        let player = GetPlayer(game);
        let vehicle: wref<VehicleObject>;
        return IsDefined(player) && IsDefined(this.car)
            && VehicleComponent.GetVehicle(game, player, vehicle)
            && Equals(vehicle.GetEntityID(), this.car.GetEntityID());
    }
}

func DryverpunkHeadlightName(mode: vehicleELightMode) -> String {
    switch mode {
        case vehicleELightMode.Off:
            return "off";
        case vehicleELightMode.On:
            return "on";
        case vehicleELightMode.HighBeams:
            return "high beams";
    }
    return "unknown";
}

// Cycles the headlights until they're in `mode` (at most three steps: off, on, high beams).
func DryverpunkHeadlightsTo(ps: ref<vehicleControllerPS>, mode: vehicleELightMode) {
    let steps = 0;
    while NotEquals(ps.GetHeadLightMode(), mode) && steps < 3 {
        ps.CycleHeadLightMode(true);
        steps += 1;
    }
}

func DryverpunkOnOff(on: Bool) -> String {
    return on ? "on" : "off";
}

// Called by the plugin on a Vehicle bind's press (`down`) and release. Returns what it did,
// for the plugin log, or "" with no car driven.
public func DryverpunkVehicle_Act(action: String, down: Bool) -> String {
    let game = GetGameInstance();
    let lights = GameInstance.GetScriptableSystemsContainer(game).Get(n"DryverpunkVehicleLights") as DryverpunkVehicleLights;
    // The horn sounds while held, and stops on the car it started on.
    if Equals(action, "horn") && !down {
        lights.HornOff();
        return "off";
    }
    let player = GetPlayer(game);
    let vehicle: wref<VehicleObject>;
    if !IsDefined(player) || !VehicleComponent.GetVehicle(game, player, vehicle)
        || !VehicleComponent.IsDriver(game, player) {
        return "";
    }
    if Equals(action, "horn") {
        lights.HornOn(vehicle);
        return "on";
    }
    if Equals(action, "flash") {
        if down {
            lights.FlashOn(vehicle);
            return "high beams";
        }
        lights.FlashOff();
        return "back";
    }
    if !down {
        return "released";
    }
    let ps = vehicle.GetVehicleComponent().DryverpunkLightsPS();
    lights.Use(vehicle);
    let component = vehicle.GetVehicleComponent();
    let bike = IsDefined(vehicle as BikeObject);
    switch action {
        case "blinker_cancel":
            return "blinker " + ToString(lights.CancelBlinker());
        case "radio_volume_up":
            return DryverpunkRadioVolume(game, true);
        case "radio_volume_down":
            return DryverpunkRadioVolume(game, false);
        case "crystal_coat":
            return DryverpunkCrystalCoat(player, component, false);
        case "crystal_coat_toggle":
            return DryverpunkCrystalCoat(player, component, true);
        case "door":
            if bike {
                return "no doors on a bike";
            }
            return DryverpunkDoors(game, vehicle, true);
        case "doors":
            if bike {
                return "no doors on a bike";
            }
            return DryverpunkDoors(game, vehicle, false);
        case "window":
            return DryverpunkWindows(game, vehicle, true);
        case "windows":
            return DryverpunkWindows(game, vehicle, false);
        case "hood":
            if bike {
                return "no hood on a bike";
            }
            return DryverpunkHoodOrTrunk(vehicle, n"hood", EVehicleDoor.hood);
        case "trunk":
            if bike {
                return "no trunk on a bike";
            }
            return DryverpunkHoodOrTrunk(vehicle, n"trunk", EVehicleDoor.trunk);
        case "spoiler":
            return DryverpunkSpoiler(vehicle, component);
        case "crystal_dome":
            if !vehicle.GetRecord().IsArmoredVehicle() {
                return "no crystal dome";
            }
            component.DryverpunkToggleCrystalDome(!component.GetPS().GetCrystalDomeState());
            return "crystal dome " + DryverpunkOnOff(!component.GetPS().GetCrystalDomeState());
        case "police_lights":
            return DryverpunkSiren(component, true);
        case "siren":
            return DryverpunkSiren(component, false);
        case "engine":
            vehicle.TurnEngineOn(!vehicle.IsEngineTurnedOn());
            return "engine " + DryverpunkOnOff(vehicle.IsEngineTurnedOn());
        // The manual gearbox's stall (`Probe::follow_engine`): the game's engine off until the
        // plugin's is started again.
        case "engine_off":
            vehicle.TurnEngineOn(false);
            return "engine " + DryverpunkOnOff(vehicle.IsEngineTurnedOn());
        case "engine_on":
            vehicle.TurnEngineOn(true);
            return "engine " + DryverpunkOnOff(vehicle.IsEngineTurnedOn());
        case "headlights":
            ps.CycleHeadLightMode(true);
            return "headlights " + DryverpunkHeadlightName(ps.GetHeadLightMode());
        case "high_beams":
            if Equals(ps.GetHeadLightMode(), vehicleELightMode.HighBeams) {
                DryverpunkHeadlightsTo(ps, vehicleELightMode.On);
            } else {
                DryverpunkHeadlightsTo(ps, vehicleELightMode.HighBeams);
            }
            return "headlights " + DryverpunkHeadlightName(ps.GetHeadLightMode());
        case "blinker_left":
            return "blinker " + ToString(lights.FlipBlinker(1));
        case "blinker_right":
            return "blinker " + ToString(lights.FlipBlinker(2));
        case "hazards":
            return "blinker " + ToString(lights.FlipBlinker(3));
        case "interior_light":
            return "interior " + DryverpunkOnOff(lights.FlipInterior());
        case "utility_light":
            return "utility " + DryverpunkOnOff(lights.FlipUtility());
        case "radio":
            vehicle.ToggleRadioReceiver(!vehicle.IsRadioReceiverActive());
            return "radio " + DryverpunkOnOff(vehicle.IsRadioReceiverActive());
        case "radio_next":
            vehicle.NextRadioReceiverStation();
            return "station " + NameToString(vehicle.GetRadioReceiverStationName());
    }
    return "unknown action";
}

// Steps the car radio's volume: the audio setting the game's radio popup steps
// (`RadioVolumeSettingsController.ChangeValue`), by its step and within its range.
func DryverpunkRadioVolume(game: GameInstance, up: Bool) -> String {
    let volume = GameInstance.GetSettingsSystem(game).GetVar(n"/audio/volume", n"CarRadioVolume") as ConfigVarInt;
    if !IsDefined(volume) {
        return "radio volume unavailable";
    }
    let step = up ? volume.GetStepValue() : -volume.GetStepValue();
    volume.SetValue(Clamp(volume.GetValue() + step, volume.GetMinValue(), volume.GetMaxValue()));
    return "radio volume " + ToString(volume.GetValue()) + "%";
}

// Opens the Crystal Coat picker, as the game's D-pad left hold does
// (`VehicleVisualCustomizationDecisions`), or with `toggle` turns the car's paint on or off,
// opening the picker if it has none yet. Where the game wouldn't open it, it shows the game's
// own notice instead.
func DryverpunkCrystalCoat(player: ref<PlayerPuppet>, component: ref<VehicleComponent>, toggle: Bool) -> String {
    let ps = component.GetPS();
    if !component.GetIsVehicleVisualCustomizationEnabled() {
        component.VisualCustomizationBlockedNotification("LocKey#96137");
        return "crystal coat unavailable on this car";
    }
    if ps.GetIsVehicleVisualCustomizationBlockedByDamage() {
        component.VisualCustomizationBlockedNotification(GetLocalizedText("LocKey#96051"), SimpleMessageType.Negative);
        return "crystal coat unavailable: damaged";
    }
    if !component.GetVisualCustomizationUpToDate() {
        component.VisualCustomizationBlockedNotification(GetLocalizedText("LocKey#97102"), SimpleMessageType.TwintoneNegative);
        return "crystal coat unavailable: needs the update";
    }
    if player.IsInCombat() || StatusEffectSystem.ObjectHasStatusEffect(player, t"BaseStatusEffect.DriverCombat") {
        return "crystal coat unavailable in combat";
    }
    if toggle {
        let on = !ps.GetIsVehicleVisualCustomizationActive();
        if !on || VehicleVisualCustomizationTemplate.IsValid(ps.GetVehicleVisualCustomizationTemplate()) {
            let evt = new SwitchVehicleVisualCustomizationStateEvent();
            evt.on = on;
            component.GetVehicle().QueueEvent(evt);
            return "crystal coat " + DryverpunkOnOff(on);
        }
    }
    let open = new QuickSlotButtonHoldStartEvent();
    open.dPadItemDirection = EDPadSlot.VehicleVisualCustomization;
    player.QueueEvent(open);
    return "crystal coat picker";
}

// The door of a seat slot, for its state.
func DryverpunkSeatDoor(slot: CName) -> EVehicleDoor {
    if Equals(slot, n"seat_front_left") {
        return EVehicleDoor.seat_front_left;
    }
    if Equals(slot, n"seat_front_right") {
        return EVehicleDoor.seat_front_right;
    }
    if Equals(slot, n"seat_back_left") {
        return EVehicleDoor.seat_back_left;
    }
    if Equals(slot, n"seat_back_right") {
        return EVehicleDoor.seat_back_right;
    }
    return EVehicleDoor.invalid;
}

// The seat slots of the car's doors: the driver's alone, or all four. The car's own seat list
// (`VehicleComponent.GetSeats`) reads its record through `VehicleComponent.GetVehicleRecord`,
// which crashed the game when called from here, so every car gets the four slots; a two-door
// car ignores the back ones.
func DryverpunkDoorSlots(game: GameInstance, vehicle: wref<VehicleObject>, own: Bool) -> array<MountingSlotId> {
    let slots: array<MountingSlotId>;
    ArrayPush(slots, VehicleComponent.GetDriverSlotID());
    if own {
        return slots;
    }
    let names = [n"seat_front_right", n"seat_back_left", n"seat_back_right"];
    for name in names {
        let slot: MountingSlotId;
        slot.id = name;
        ArrayPush(slots, slot);
    }
    return slots;
}

// Opens the driver's door (`own`) or every door, or closes them if one is open.
func DryverpunkDoors(game: GameInstance, vehicle: wref<VehicleObject>, own: Bool) -> String {
    let ps = vehicle.GetVehicleComponent().GetPS();
    let slots = DryverpunkDoorSlots(game, vehicle, own);
    let anyOpen = false;
    for slot in slots {
        anyOpen = anyOpen || Equals(ps.GetDoorState(DryverpunkSeatDoor(slot.id)), VehicleDoorState.Open);
    }
    for slot in slots {
        if anyOpen {
            VehicleComponent.CloseDoor(vehicle, slot);
        } else {
            VehicleComponent.OpenDoor(vehicle, slot);
        }
    }
    return (own ? "door " : "doors ") + (anyOpen ? "closing" : "opening");
}

// Rolls the driver's window (`own`) or every window down, or up if one is down. Reading the
// car's data package (`VehicleComponent.GetVehicleDataPackage`) from here crashed the game,
// so there is no "windows roll down" check: a car without windows that move ignores it.
func DryverpunkWindows(game: GameInstance, vehicle: wref<VehicleObject>, own: Bool) -> String {
    let ps = vehicle.GetVehicleComponent().GetPS();
    let slots = DryverpunkDoorSlots(game, vehicle, own);
    let anyOpen = false;
    for slot in slots {
        anyOpen = anyOpen || Equals(ps.GetWindowState(DryverpunkSeatDoor(slot.id)), EVehicleWindowState.Open);
    }
    for slot in slots {
        VehicleComponent.ToggleVehicleWindow(game, vehicle, slot, !anyOpen);
    }
    return (own ? "window " : "windows ") + (anyOpen ? "up" : "down");
}

func DryverpunkHoodOrTrunk(vehicle: wref<VehicleObject>, name: CName, door: EVehicleDoor) -> String {
    let state = vehicle.GetVehicleComponent().GetPS().GetDoorState(door);
    if Equals(state, VehicleDoorState.Detached) {
        return NameToString(name) + " gone";
    }
    let slot: MountingSlotId;
    slot.id = name;
    if Equals(state, VehicleDoorState.Open) {
        VehicleComponent.CloseDoor(vehicle, slot);
        return NameToString(name) + " closing";
    }
    VehicleComponent.OpenDoor(vehicle, slot);
    return NameToString(name) + " opening";
}

// Deploys or retracts the spoiler the way the game does at speed, on cars that have one.
func DryverpunkSpoiler(vehicle: wref<VehicleObject>, component: ref<VehicleComponent>) -> String {
    if !component.m_hasSpoiler {
        return "no spoiler";
    }
    let deploy = !component.m_spoilerDeployed;
    let feature = new AnimFeature_PartData();
    feature.state = deploy ? 1 : 3;
    feature.duration = 0.75;
    AnimationControllerComponent.ApplyFeatureToReplicate(vehicle, n"spoiler", feature);
    component.m_spoilerDeployed = deploy;
    component.dryverpunkManualSpoiler = true;
    return deploy ? "spoiler up" : "spoiler down";
}

// The police lights (`lights`) or the siren on or off, on cars that have them. The siren
// turns the lights on with it; the lights off take the siren with them.
func DryverpunkSiren(component: ref<VehicleComponent>, lights: Bool) -> String {
    if !component.m_useAuxiliary {
        return "no police lights";
    }
    let ps = component.GetPS();
    let lit = ps.GetSirenLightsState();
    let sound = ps.GetSirenSoundsState();
    if lights {
        lit = !lit;
        sound = sound && lit;
    } else {
        sound = !sound;
        lit = lit || sound;
    }
    component.ToggleLightsAndSirens(lit, sound);
    return "police lights " + DryverpunkOnOff(lit) + ", siren " + DryverpunkOnOff(sound);
}

// Enhanced Vehicle System replaces many of the same controls (docs/using/input-mappings.md).
@if(ModuleExists("Hgyi56.Enhanced_Vehicle_System"))
public func DryverpunkVehicle_EvsLoaded() -> Bool {
    return true;
}

@if(!ModuleExists("Hgyi56.Enhanced_Vehicle_System"))
public func DryverpunkVehicle_EvsLoaded() -> Bool {
    return false;
}

// What the game's HUD multiplies the car's speed (m/s) by for its dash, in mph (car_hud.swift,
// OnSpeedValueChanged).
public func DryverpunkVehicle_DashMultiplier(speed: Float) -> Float {
    return GameInstance.GetStatsDataSystem(GetGameInstance()).GetValueFromCurve(n"vehicle_ui", speed, n"speed_to_multiplier");
}

// The game's speedometer setting (car_hud.swift, SetMeasurementUnits: 1 is mph).
public func DryverpunkVehicle_SpeedometerInMph() -> Bool {
    let settings = GameInstance.GetSettingsSystem(GetGameInstance());
    let units = settings.GetVar(n"/interface", n"SpeedometerUnits") as ConfigVarListString;
    return IsDefined(units) && units.GetIndex() == 1;
}

// Switches the game's autodrive off, as its own HUD does for a pad's pedals (autodrive.swift,
// OnAction). Not on a Delamain ride. Returns whether it was on.
public func DryverpunkVehicle_StopAutodrive() -> Bool {
    let systems = GameInstance.GetScriptableSystemsContainer(GetGameInstance());
    let autodrive = systems.Get(n"AutoDriveSystem") as AutoDriveSystem;
    if !IsDefined(autodrive) || !autodrive.GetAutodriveEnabled() || autodrive.GetAutodriveIsDelamain() {
        return false;
    }
    autodrive.QueueRequest(new DisableAutoDriveRequest());
    return true;
}

// Ends the braking autodrive stops the car with, as the game does for a pad's pedals
// (autoDriveSystem.swift, OnAction).
public func DryverpunkVehicle_EndForcedBraking() -> Bool {
    let vehicle = GetMountedVehicle(GetPlayer(GetGameInstance()));
    if !IsDefined(vehicle) { return false; }
    vehicle.ForceBrakesUntilStoppedOrFor(0.0);
    return true;
}

// Autodrive brakes the car to a stop where it ends by itself, and is off before the car stands.
@wrapMethod(AutoDriveSystem)
private final func StopPlayerVehicle() -> Void {
    wrappedMethod();
    if !this.GetAutodriveIsDelamain() {
        Dryverpunk_AutodriveStops();
    }
}
