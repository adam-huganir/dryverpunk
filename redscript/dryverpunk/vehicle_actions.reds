// The Vehicle binds (plugin/src/tick/mod.rs, `Probe::vehicle_actions`): the plugin calls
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
    if !down {
        return "released";
    }
    let ps = vehicle.GetVehicleComponent().DryverpunkLightsPS();
    lights.Use(vehicle);
    switch action {
        case "engine":
            vehicle.TurnEngineOn(!vehicle.IsEngineTurnedOn());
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
