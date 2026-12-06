// GENERATED from plugin/src/settings/schema.rs by `task settings:reds`; don't edit.
// The Dryverpunk and Dryverpunk: Advanced pages in Mod Settings
// (docs/using/settings.md#how-it-works). Each field is one plugin setting; each
// service sends its values to the plugin at start and after each change. Without
// Mod Settings installed they do nothing.

native func Dryverpunk_SetNativeSettings(text: String) -> String;
native func Dryverpunk_SettingsWarning() -> String;

enum DryverpunkShiftMode {
    shifter = 0,
    paddles = 1,
    both = 2,
}

enum DryverpunkTelemetryProtocol {
    forza_dash = 0,
    forza_horizon = 1,
}

enum DryverpunkFfbDeviceRate {
    low_250 = 0,
    normal_500 = 1,
    high_1000 = 2,
}

public class DryverpunkSettings extends ScriptableService {
    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "General")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Enable Dryverpunk")
    @runtimeProperty("ModSettings.description", "Master switch. Off, Dryverpunk does nothing to the game: no force feedback, no wheel input (the game's own controls apply), no wheel buttons, no manual gearbox (the automatic is unblocked), no HUD, no rev lights, no handbrake lever or separate pedals, and no UDP telemetry. Your other settings are kept.")
    public let enabled: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Driving")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Enable force feedback")
    @runtimeProperty("ModSettings.description", "Off, no force goes to the wheel at all (every effect, the centering and the engine buzz), while the wheel still steers and the pedals work. The same as the FFB on/off button, but saved.")
    public let ffb_on: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Driving")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.dependency", "ffb_on")
    @runtimeProperty("ModSettings.displayName", "Master gain")
    @runtimeProperty("ModSettings.description", "Scales the force from the FFB model (not the soft-lock wall or impact jolts).")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "1")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_gain: Float = 0.8;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Driving")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.displayName", "Steering range, degrees lock to lock")
    @runtimeProperty("ModSettings.description", "Wheel rotation that turns the car's wheels from full left to full right. The soft-lock wall sits at its ends.")
    @runtimeProperty("ModSettings.min", "90")
    @runtimeProperty("ModSettings.max", "3600")
    @runtimeProperty("ModSettings.step", "10")
    public let steer_range_deg: Float = 540.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Driving")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.displayName", "Rev lights (experimental)")
    @runtimeProperty("ModSettings.description", "The wheel's rev LEDs follow the RPM, lit through the Logitech driver (G HUB must be running), and blink at the shift point. Turn off if the rim drifts, sticks off center or runs into its stop by itself.")
    public let rev_lights_experimental: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Transmission")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Manual gearbox")
    @runtimeProperty("ModSettings.description", "The H-shifter's or the paddles' gear is written into the transmission and the game's automatic is blocked (the CET mod sets the game option Vehicle/BlockChangeGear; the plugin's gearbox only runs once that worked).")
    public let gearbox_manual: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Transmission")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.dependency", "gearbox_manual")
    @runtimeProperty("ModSettings.displayName", "Shift with")
    @runtimeProperty("ModSettings.description", "Manual gearbox only. Paddles step R, N, 1, 2, ... (R only near a stop) and need no clutch. Both: moving the H-shifter sets the gear, and the paddles go on from there. With H-shifter only, the paddles are the pad's bumpers.")
    public let shift_mode: DryverpunkShiftMode = DryverpunkShiftMode.both;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Transmission")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.dependency", "gearbox_manual")
    @runtimeProperty("ModSettings.displayName", "Strict clutch")
    @runtimeProperty("ModSettings.description", "No automatic clutch: braking to a stop in gear without the clutch stalls (until you press the clutch, pick neutral or let go of the brake), and a gear stalls below its full minimum speed instead of the stall share of it.")
    public let strict_clutch: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "HUD")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Show the HUD")
    @runtimeProperty("ModSettings.description", "In-game panel while driving, in the bottom right of the screen left of the weapon panel: the top row (the game's autodrive wheel icon turning with the rim, the indicator lights and the gear) and the sections below.")
    public let hud_wheel: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "HUD")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.dependency", "hud_wheel")
    @runtimeProperty("ModSettings.displayName", "Widget scale")
    @runtimeProperty("ModSettings.description", "Size of the in-game widgets.")
    @runtimeProperty("ModSettings.min", "0.5")
    @runtimeProperty("ModSettings.max", "2")
    @runtimeProperty("ModSettings.step", "0.01")
    public let hud_scale: Float = 0.75;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "HUD")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.dependency", "hud_wheel")
    @runtimeProperty("ModSettings.displayName", "Tachometer")
    @runtimeProperty("ModSettings.description", "The HUD's RPM bars, under the top row.")
    public let hud_tach: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "HUD")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.dependency", "hud_wheel")
    @runtimeProperty("ModSettings.displayName", "Pedals")
    @runtimeProperty("ModSettings.description", "The HUD's clutch, brake and throttle meters.")
    public let hud_pedals: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "HUD")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "4")
    @runtimeProperty("ModSettings.dependency", "hud_wheel")
    @runtimeProperty("ModSettings.displayName", "Force feedback cue")
    @runtimeProperty("ModSettings.description", "The HUD's name of the vibration cue playing.")
    public let hud_cue: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Wheel preferences")
    @runtimeProperty("ModSettings.category.order", "4")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Clutch pedal brakes")
    @runtimeProperty("ModSettings.description", "The clutch pedal brakes too (the harder-pressed of the two counts), for pedal sets where the clutch is the softer pedal. The manual gearbox then sees no clutch.")
    public let clutch_as_brake: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Wheel preferences")
    @runtimeProperty("ModSettings.category.order", "4")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "Wheel buttons as pad buttons")
    @runtimeProperty("ModSettings.description", "The wheel's buttons and D-pad reach the game as Xbox controller 0's buttons, so the game's gamepad controls apply: A handbrake, X horn, B exit (hold), D-pad dialogue choices, and so on.")
    public let pad_buttons: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Wheel preferences")
    @runtimeProperty("ModSettings.category.order", "4")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.displayName", "Pass the game's controller rumble")
    @runtimeProperty("ModSettings.description", "Off: the game's rumble for Xbox controller 0 is dropped. The G923 (Xbox edition) can receive it and turn the rim by itself while driving. Turn on only to feel rumble on a separate gamepad.")
    public let game_rumble: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Keys")
    @runtimeProperty("ModSettings.category.order", "5")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Force feedback on/off")
    @runtimeProperty("ModSettings.description", "Each press turns force feedback off or back on: the kill switch, like the wheel's FFB on/off button. Default Pause.")
    public let key_ffb_kill: EInputKey = EInputKey.IK_Pause;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Keys")
    @runtimeProperty("ModSettings.category.order", "5")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "Manual gearbox on/off")
    @runtimeProperty("ModSettings.description", "Each press turns the manual gearbox (Transmission group) on or off, like the wheel's gearbox button. The Mod Settings page doesn't follow it: the next change on the page sends the page's value again. Unbound by default.")
    public let key_gearbox_toggle: EInputKey = EInputKey.IK_None;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "VR")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "CyberpunkVR Port compatibility")
    @runtimeProperty("ModSettings.description", "Auto-detect CyberpunkVR Port and apply VR compatibility: unfocused-window handling, VR menu safety gate, and live steering-curve conflict suppression.")
    public let vr_enabled: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "VR")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.dependency", "vr_enabled")
    @runtimeProperty("ModSettings.displayName", "Match VR cabin wheel lock (325 deg)")
    @runtimeProperty("ModSettings.description", "While VR is active on a car, override Steering range to 325 degrees lock to lock (+/-162.5 deg) and invert CyberpunkVR Port's cabin wheel cubic curve so the in-game steering wheel matches your physical wheel 1:1.")
    public let vr_match_cabin_lock: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "VR")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.dependency", "vr_enabled")
    @runtimeProperty("ModSettings.displayName", "Hide Dryverpunk HUD in VR")
    @runtimeProperty("ModSettings.description", "Automatically hide the Dryverpunk HUD widgets while VR stereo is active.")
    public let vr_hide_hud: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "VR")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.dependency", "vr_enabled")
    @runtimeProperty("ModSettings.displayName", "Mount HUD on car dash in VR")
    @runtimeProperty("ModSettings.description", "While VR is active, show the Dryverpunk HUD as a 3D panel on the car's dash (via CyberpunkVR Port), placed for each car (a default spot for cars Dryverpunk has no mount for), so it rides with the car inside your field of view instead of off the screen edge.")
    public let vr_hud_dash: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "VR")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "4")
    @runtimeProperty("ModSettings.dependency", "vr_enabled")
    @runtimeProperty("ModSettings.displayName", "VR dash HUD: left / right (m)")
    @runtimeProperty("ModSettings.description", "Moves the VR dash HUD from the car's mount, in meters (positive = right).")
    @runtimeProperty("ModSettings.min", "-0.8")
    @runtimeProperty("ModSettings.max", "0.8")
    @runtimeProperty("ModSettings.step", "0.01")
    public let vr_hud_right: Float = 0.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "VR")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "5")
    @runtimeProperty("ModSettings.dependency", "vr_enabled")
    @runtimeProperty("ModSettings.displayName", "VR dash HUD: down / up (m)")
    @runtimeProperty("ModSettings.description", "Moves the VR dash HUD from the car's mount, in meters (positive = up).")
    @runtimeProperty("ModSettings.min", "-0.5")
    @runtimeProperty("ModSettings.max", "0.6")
    @runtimeProperty("ModSettings.step", "0.01")
    public let vr_hud_up: Float = 0.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "VR")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "6")
    @runtimeProperty("ModSettings.dependency", "vr_enabled")
    @runtimeProperty("ModSettings.displayName", "VR dash HUD: back / forward (m)")
    @runtimeProperty("ModSettings.description", "Moves the VR dash HUD from the car's mount, in meters (positive = forward, toward the windshield).")
    @runtimeProperty("ModSettings.min", "-0.3")
    @runtimeProperty("ModSettings.max", "1")
    @runtimeProperty("ModSettings.step", "0.01")
    public let vr_hud_forward: Float = 0.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Telemetry out")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Enable UDP telemetry")
    @runtimeProperty("ModSettings.description", "Stream live vehicle telemetry over UDP to external dashboard apps (Stryder-IT SIM Dashboard, SimHub) or debug receivers.")
    public let telemetry_enabled: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Telemetry out")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.dependency", "telemetry_enabled")
    @runtimeProperty("ModSettings.displayName", "UDP telemetry protocol")
    @runtimeProperty("ModSettings.description", "forza_dash sends the 311-byte Forza Motorsport Car Dash packet; forza_horizon sends the 324-byte Forza Horizon 4/5 packet.")
    public let telemetry_protocol: DryverpunkTelemetryProtocol = DryverpunkTelemetryProtocol.forza_dash;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Telemetry out")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.dependency", "telemetry_enabled")
    @runtimeProperty("ModSettings.displayName", "Target address (IP:port)")
    @runtimeProperty("ModSettings.description", "Destination IPv4 address and UDP port, e.g. 127.0.0.1:5300 (same PC) or 192.168.1.42:5555 (phone, tablet or second PC on LAN). Also accepts localhost:port, a bare IP (defaults to port 5300) or :port (defaults to 127.0.0.1).")
    @runtimeProperty("ModSettings.maxLength", "64")
    public let telemetry_target: String = "127.0.0.1:5300";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Telemetry out")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.dependency", "telemetry_enabled")
    @runtimeProperty("ModSettings.displayName", "Send rate (Hz)")
    @runtimeProperty("ModSettings.description", "Maximum telemetry packets per second (10-120; Forza games send around 60 Hz).")
    @runtimeProperty("ModSettings.min", "10")
    @runtimeProperty("ModSettings.max", "120")
    @runtimeProperty("ModSettings.step", "1")
    public let telemetry_rate_hz: Int32 = 60;

    // Whether Mod Settings is there and this registered with it.
    private let registered: Bool;

    private cb func OnInitialize() {
        this.registered = DryverpunkSettings_Register(this);
        this.Resend();
    }

    // Send every value again (DryverpunkSettingsResend), if Mod Settings is there.
    public func Resend() {
        if this.registered {
            this.Send();
        }
    }

    private cb func OnUninitialize() {
        DryverpunkSettings_Unregister(this);
    }

    public cb func OnModSettingsChange() -> Void {
        this.Send();
    }

    private func Send() {
        let text = "";
        text = text + "general.enabled=" + ToString(this.enabled) + "\n";
        text = text + "ffb.enabled=" + ToString(this.ffb_on) + "\n";
        text = text + "ffb.gain=" + ToString(this.ffb_gain) + "\n";
        text = text + "steer.range_deg=" + ToString(this.steer_range_deg) + "\n";
        text = text + "wheel.rev_lights_experimental=" + ToString(this.rev_lights_experimental) + "\n";
        text = text + "gearbox.manual=" + ToString(this.gearbox_manual) + "\n";
        text = text + "gearbox.shift_mode=" + ToString(EnumInt(this.shift_mode)) + "\n";
        text = text + "gearbox.strict_clutch=" + ToString(this.strict_clutch) + "\n";
        text = text + "hud.wheel=" + ToString(this.hud_wheel) + "\n";
        text = text + "hud.scale=" + ToString(this.hud_scale) + "\n";
        text = text + "hud.tach=" + ToString(this.hud_tach) + "\n";
        text = text + "hud.pedals=" + ToString(this.hud_pedals) + "\n";
        text = text + "hud.cue=" + ToString(this.hud_cue) + "\n";
        text = text + "wheel.clutch_as_brake=" + ToString(this.clutch_as_brake) + "\n";
        text = text + "input.pad_buttons=" + ToString(this.pad_buttons) + "\n";
        text = text + "input.game_rumble=" + ToString(this.game_rumble) + "\n";
        text = text + "keys.ffb_kill=" + ToString(EnumInt(this.key_ffb_kill)) + "\n";
        text = text + "keys.gearbox_toggle=" + ToString(EnumInt(this.key_gearbox_toggle)) + "\n";
        text = text + "vr.enabled=" + ToString(this.vr_enabled) + "\n";
        text = text + "vr.match_cabin_lock=" + ToString(this.vr_match_cabin_lock) + "\n";
        text = text + "vr.hide_hud=" + ToString(this.vr_hide_hud) + "\n";
        text = text + "vr.hud_dash=" + ToString(this.vr_hud_dash) + "\n";
        text = text + "vr.hud_right=" + ToString(this.vr_hud_right) + "\n";
        text = text + "vr.hud_up=" + ToString(this.vr_hud_up) + "\n";
        text = text + "vr.hud_forward=" + ToString(this.vr_hud_forward) + "\n";
        text = text + "telemetry.enabled=" + ToString(this.telemetry_enabled) + "\n";
        text = text + "telemetry.protocol=" + ToString(EnumInt(this.telemetry_protocol)) + "\n";
        text = text + "telemetry.target=" + this.telemetry_target + "\n";
        text = text + "telemetry.rate_hz=" + ToString(this.telemetry_rate_hz) + "\n";
        // Errors are in the plugin's log.
        Dryverpunk_SetNativeSettings(text);
    }
}

public class DryverpunkAdvancedSettings extends ScriptableService {
    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Minimum force")
    @runtimeProperty("ModSettings.description", "Lifts small forces past the wheel's weak zone near center (0 = off). It ramps in through center, so raising it doesn't add a step on the straight.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "0.2")
    @runtimeProperty("ModSettings.step", "0.001")
    public let ffb_min_force: Float = 0.04;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "Steering weight by car mass (0 = off)")
    @runtimeProperty("ModSettings.description", "Heavier cars steer heavier: the cornering weight, centering, damper and friction scale with the car's mass against a 1,500 kg car. At 0.5 a 1,930 kg car is about 13% heavier and a 960 kg one 20% lighter; limited to 0.7-1.4 times. Not on motorcycles.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "1")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_mass_weight: Float = 0.5;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.displayName", "Grip from the tires: light from, degrees (0 = off)")
    @runtimeProperty("ModSettings.description", "The steering keeps its full weight until the front tires' own slip angle passes this (where they grip hardest), then goes light, so each car goes light at its own limit. Lower goes light sooner. 0 uses lateral g against one fixed limit for every car instead.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "30")
    @runtimeProperty("ModSettings.step", "0.1")
    public let ffb_tire_peak_deg: Float = 12.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.displayName", "Grip from the tires: lightest at, degrees")
    @runtimeProperty("ModSettings.description", "Front tire slip angle at which the steering is at its lightest (30% of its weight). Keep it above the angle it goes light from.")
    @runtimeProperty("ModSettings.min", "1")
    @runtimeProperty("ModSettings.max", "45")
    @runtimeProperty("ModSettings.step", "0.1")
    public let ffb_tire_fade_deg: Float = 22.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "4")
    @runtimeProperty("ModSettings.displayName", "Grip window per car (experimental)")
    @runtimeProperty("ModSettings.description", "Divides the two tire grip angles by the car's own tire curve scale (TweakDB slipAngleCurveScale, within half to twice), so a car with quick tires goes light at a smaller slip angle. The plugin log's car: line shows the scale and the window. Not confirmed in game yet.")
    public let ffb_tire_per_car: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "5")
    @runtimeProperty("ModSettings.displayName", "Road thump (curbs, potholes, landings)")
    @runtimeProperty("ModSettings.description", "A thud when the front suspension moves fast or its damper force jumps: curbs, potholes, joints, landings. 0 = off.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "3")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_road_feel: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "6")
    @runtimeProperty("ModSettings.displayName", "Road texture by surface")
    @runtimeProperty("ModSettings.description", "A fine buzz while rolling, by the surface under the front wheels (light on asphalt, strong on dirt and sand), one ripple per half meter of road. 0 = off (only the light floor per surface is left).")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "3")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_texture_feel: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "7")
    @runtimeProperty("ModSettings.displayName", "Counter-steer pull in a slide")
    @runtimeProperty("ModSettings.description", "When the rear slides, the rim is pulled toward the angle where the front wheels point the way the car is going, and goes quiet once you have caught the slide. 0 = off.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "3")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_counter_feel: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "8")
    @runtimeProperty("ModSettings.displayName", "Torque steer (front- and all-wheel drive)")
    @runtimeProperty("ModSettings.description", "A pull under throttle when the two front wheels drive unevenly (one spinning more than the other). Rear-drive cars have none. 0 = off.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "3")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_torque_steer_feel: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "9")
    @runtimeProperty("ModSettings.displayName", "Driving into water")
    @runtimeProperty("ModSettings.description", "A dull thump when the car hits water, stronger with speed and from a drop; then the rim goes light, with some drag while the car still moves, and one short shudder as the engine dies. 0 = off (in water the wheel is just quiet).")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "3")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_water_feel: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "ABS")
    @runtimeProperty("ModSettings.description", "Optional. While braking, when a wheel is close to locking the brake is let go until it turns again, then comes back a little lower and climbs to find the limit, with a pulse in the rim while it works. Needs the wheels' own speeds (game 2.5).")
    public let abs_enabled: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "ABS: wheel slip that counts as locking")
    @runtimeProperty("ModSettings.description", "How much slower than the road a braked wheel turns before the ABS lets the brake go: 0 is rolling, 1 is locked. Lower works earlier and more often.")
    @runtimeProperty("ModSettings.min", "0.1")
    @runtimeProperty("ModSettings.max", "0.9")
    @runtimeProperty("ModSettings.step", "0.001")
    public let abs_slip: Float = 0.4;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.displayName", "ABS: pulse in the rim (0 = off)")
    @runtimeProperty("ModSettings.description", "The strength of the pulse while the ABS works.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "3")
    @runtimeProperty("ModSettings.step", "0.01")
    public let abs_vibration: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.displayName", "Brake pedal: full braking at")
    @runtimeProperty("ModSettings.description", "The share of the brake pedal's travel that gives full braking. 1 = the pedal as it reads. Lower it (0.8 to 0.85) for pedals with a hard stop near the end of their travel, which otherwise never reach full braking.")
    @runtimeProperty("ModSettings.min", "0.5")
    @runtimeProperty("ModSettings.max", "1")
    @runtimeProperty("ModSettings.step", "0.001")
    public let brake_full_at: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "10")
    @runtimeProperty("ModSettings.displayName", "Brake buzz and lock-up pulse (0 = off)")
    @runtimeProperty("ModSettings.description", "A buzz as the front tires start to slip under the brake, growing toward the lock, and a slower pulse once a front wheel is close to locked. From each front wheel's own speed against the road. 1 is the designed level.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "3")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_brake_feel: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "11")
    @runtimeProperty("ModSettings.displayName", "Steering weight follows the front load (0 = off)")
    @runtimeProperty("ModSettings.description", "The steering gets heavier in a dip and under braking, and lighter (and quieter) over a crest, from the load on the front tires and the body's own weight. 1 is the designed level.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "2")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_load_feel: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "12")
    @runtimeProperty("ModSettings.displayName", "Suspension swell (0 = off)")
    @runtimeProperty("ModSettings.description", "A slow, soft back-and-forth when the front suspension is pressed down (a dip, a compression, a landing), felt with the wheel straight. 1 is the designed level.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "3")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_heave_feel: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "13")
    @runtimeProperty("ModSettings.displayName", "Flat tire wobble and pull (0 = off)")
    @runtimeProperty("ModSettings.description", "With a flat tire: one soft wobble per turn of the wheel, and the steering pulls toward a flat front tire. 1 is the designed level.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "3")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_flat_feel: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "14")
    @runtimeProperty("ModSettings.displayName", "Wall rasp and pull (0 = off)")
    @runtimeProperty("ModSettings.description", "Grinding along a wall or another car: a rasp, a pull toward it, and the steering doesn't go light from the front slip it causes. 1 is the designed level.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "3")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_grind_feel: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "15")
    @runtimeProperty("ModSettings.displayName", "High-speed centering (0 = off)")
    @runtimeProperty("ModSettings.description", "A pull back to center from the wheel's position above 10 m/s (full by 20 m/s); 1 = the designed level.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "2")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_centering: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "16")
    @runtimeProperty("ModSettings.displayName", "High-speed damper (0 = off)")
    @runtimeProperty("ModSettings.description", "Drag against how fast the wheel turns, above 10 m/s (full by 20 m/s), so a released wheel settles at center instead of swinging past it; 1 = the designed level. Raise it if the wheel still swings, lower it if steering feels sluggish.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "3")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_centering_damper: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "17")
    @runtimeProperty("ModSettings.displayName", "Engine buzz strength (0 = off)")
    @runtimeProperty("ModSettings.description", "A faint vibration that rises in strength and pitch with RPM; 1 = the designed level. Plays when no other cue does, or over a lighter road texture. The Engine buzz switch below also turns it off.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "2")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_engine_buzz: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "18")
    @runtimeProperty("ModSettings.displayName", "Gear shift kick (0 = off)")
    @runtimeProperty("ModSettings.description", "A short pulse on each gear change while moving; 1 = the designed level.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "2")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_shift_kick: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "19")
    @runtimeProperty("ModSettings.displayName", "Wheel update rate")
    @runtimeProperty("ModSettings.description", "Updates per second: how often the plugin reads the wheel and sends it the force, apart from the game's frame rate. 500 is the default; 250 for slower machines (still several times the frame rate). The plugin log shows how busy the wheel thread is.")
    public let ffb_device_rate: DryverpunkFfbDeviceRate = DryverpunkFfbDeviceRate.normal_500;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "4")
    @runtimeProperty("ModSettings.displayName", "Steering curve (1 = linear)")
    @runtimeProperty("ModSettings.description", "Applies scaled^(1/curve): 1 is linear (the default, since Dryverpunk turns off useAlternativeTurnUpdate's squared steering branch); above 1 turns more near center. Ignored on cars while Match VR cabin wheel lock is active in VR.")
    @runtimeProperty("ModSettings.min", "1")
    @runtimeProperty("ModSettings.max", "3")
    @runtimeProperty("ModSettings.step", "0.01")
    public let steer_curve: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "5")
    @runtimeProperty("ModSettings.displayName", "Full steering lock at speed")
    @runtimeProperty("ModSettings.description", "On, the car's wheels keep their full steering lock at every speed: the game's speed curve that cuts the lock as speed rises is cancelled by raising the car's maxWheelTurnDeg. Off (the default while a game crash linked to it is open), the game's own taper applies and Dryverpunk leaves maxWheelTurnDeg alone.")
    public let steer_linear_lock: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "6")
    @runtimeProperty("ModSettings.displayName", "Clutch pedal counts as in past")
    @runtimeProperty("ModSettings.description", "Clutch pedal travel (0..1) past which the gear is disengaged.")
    @runtimeProperty("ModSettings.min", "0.05")
    @runtimeProperty("ModSettings.max", "0.95")
    @runtimeProperty("ModSettings.step", "0.001")
    public let clutch_bite: Float = 0.5;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "7")
    @runtimeProperty("ModSettings.displayName", "Stall share of the gear's minimum speed")
    @runtimeProperty("ModSettings.description", "Without strict clutch, a gear stalls below this share of its minimum speed.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "1")
    @runtimeProperty("ModSettings.step", "0.01")
    public let stall_share: Float = 0.5;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "8")
    @runtimeProperty("ModSettings.displayName", "Rev matching")
    @runtimeProperty("ModSettings.description", "Manual gearbox: when a gear engages while moving, the engine is set to the speed that gear needs at the car's speed, and the throttle is cut while the engine is still over it (clutch in with a gear selected, and for a moment after it engages). Off, the game takes the gear at the engine's speed and spins the wheels up to it.")
    public let rev_match: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "9")
    @runtimeProperty("ModSettings.displayName", "Rev matching: longest throttle cut (ms)")
    @runtimeProperty("ModSettings.description", "The longest the throttle stays cut after a gear engages, in milliseconds, while the engine is still over the gear's speed. Shorter pulls again sooner but can spin the wheels; the throttle comes back over 0.1 s.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "500")
    @runtimeProperty("ModSettings.step", "1")
    public let rev_match_ms: Int32 = 150;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "10")
    @runtimeProperty("ModSettings.displayName", "Refuse gears that would over-rev")
    @runtimeProperty("ModSettings.description", "Manual gearbox: a gear isn't taken above 1.25 times its top speed (1st at motorway speed), and a downshift not above 0.97 times it (it would land on the limiter). The H-shifter's gear stays out and a paddle downshift waits until the car is slow enough. Never the top gear.")
    public let over_rev_guard: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "11")
    @runtimeProperty("ModSettings.displayName", "Free revving with the clutch in")
    @runtimeProperty("ModSettings.description", "Manual gearbox, with rev matching on: while rolling with the clutch pedal in or in neutral, the engine follows the throttle between idle and the limiter (so you can blip it before a downshift). Off, the game keeps the engine tied to the wheels. Experimental.")
    public let free_rev: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "12")
    @runtimeProperty("ModSettings.displayName", "H-shifter needs the clutch")
    @runtimeProperty("ModSettings.description", "Manual gearbox: a gear picked with the H-shifter only goes in if the clutch pedal is pressed past its bite point. Without it the rim buzzes and the gearbox stays in neutral until you press the clutch. The paddles never need the clutch. Only for wheels with a clutch pedal.")
    public let clutch_to_shift: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "13")
    @runtimeProperty("ModSettings.displayName", "Paddle shift gap (ms)")
    @runtimeProperty("ModSettings.description", "How long a paddle shift holds the gear out, in milliseconds. 0: straight from gear to gear, like the game's automatic. With the throttle held the engine revs up in the gap.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "300")
    @runtimeProperty("ModSettings.step", "1")
    public let paddle_dip_ms: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Aligning torque (cornering weight)")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time.")
    public let fx_aligning: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "Soft lock wall")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time.")
    public let fx_soft_lock: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.displayName", "Impact jolt")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time.")
    public let fx_impact: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.displayName", "Centering spring")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time.")
    public let fx_spring: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "4")
    @runtimeProperty("ModSettings.displayName", "Damper")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time.")
    public let fx_damper: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "5")
    @runtimeProperty("ModSettings.displayName", "Friction")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time.")
    public let fx_friction: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "6")
    @runtimeProperty("ModSettings.displayName", "Front grip buzz")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time.")
    public let fx_front_buzz: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "7")
    @runtimeProperty("ModSettings.displayName", "Rear slide rumble")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time.")
    public let fx_rear_rumble: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "8")
    @runtimeProperty("ModSettings.displayName", "Wheelspin buzz")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time.")
    public let fx_wheelspin: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "9")
    @runtimeProperty("ModSettings.displayName", "Impact thump")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time.")
    public let fx_thump: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "10")
    @runtimeProperty("ModSettings.displayName", "Road texture")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time.")
    public let fx_road: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "11")
    @runtimeProperty("ModSettings.displayName", "Stall shudder")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time.")
    public let fx_stall: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "12")
    @runtimeProperty("ModSettings.displayName", "Engine buzz")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time.")
    public let fx_engine: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "13")
    @runtimeProperty("ModSettings.displayName", "Gear shift kick")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time.")
    public let fx_shift: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "14")
    @runtimeProperty("ModSettings.displayName", "Rev limiter shudder")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time.")
    public let fx_limiter: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "15")
    @runtimeProperty("ModSettings.displayName", "High-speed centering")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time.")
    public let fx_centering: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Rotation, degrees lock to lock (0 = profile)")
    @runtimeProperty("ModSettings.description", "The wheel's full rotation as its driver reports it (G HUB's operating range). Below 90 uses the wheel profile's value.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "3600")
    @runtimeProperty("ModSettings.step", "10")
    public let wheel_rotation_deg: Float = 0.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "Invert force direction")
    @runtimeProperty("ModSettings.description", "Flip the profile's force sign: use it if the wheel pushes away from center instead of self-centering.")
    public let invert_force: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.displayName", "Steering axis (0 = profile)")
    @runtimeProperty("ModSettings.description", "In order from the lowest value: the wheel profile's axis, then X, Y, Z, Rx, Ry, Rz, slider 0, slider 1. On this page every number is 1 higher than in the plugin log.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "8")
    @runtimeProperty("ModSettings.step", "1")
    public let steer_axis: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.displayName", "Throttle axis (0 = profile)")
    @runtimeProperty("ModSettings.description", "In order from the lowest value: the wheel profile's axis, then X, Y, Z, Rx, Ry, Rz, slider 0, slider 1. On this page every number is 1 higher than in the plugin log.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "8")
    @runtimeProperty("ModSettings.step", "1")
    public let throttle_axis: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "4")
    @runtimeProperty("ModSettings.displayName", "Brake axis (0 = profile)")
    @runtimeProperty("ModSettings.description", "In order from the lowest value: the wheel profile's axis, then X, Y, Z, Rx, Ry, Rz, slider 0, slider 1. On this page every number is 1 higher than in the plugin log.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "8")
    @runtimeProperty("ModSettings.step", "1")
    public let brake_axis: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "5")
    @runtimeProperty("ModSettings.displayName", "Clutch axis (0 = profile)")
    @runtimeProperty("ModSettings.description", "In order from the lowest value: the wheel profile's axis, then X, Y, Z, Rx, Ry, Rz, slider 0, slider 1. On this page every number is 1 higher than in the plugin log.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "8")
    @runtimeProperty("ModSettings.step", "1")
    public let clutch_axis: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "6")
    @runtimeProperty("ModSettings.displayName", "Invert pedals")
    @runtimeProperty("ModSettings.description", "Flip the profile's pedal direction (for pedals that read low when released).")
    public let invert_pedals: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "7")
    @runtimeProperty("ModSettings.displayName", "Invert throttle")
    @runtimeProperty("ModSettings.description", "Flip the throttle only, on top of Invert pedals.")
    public let invert_throttle: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "8")
    @runtimeProperty("ModSettings.displayName", "Invert brake")
    @runtimeProperty("ModSettings.description", "Flip the brake only, on top of Invert pedals.")
    public let invert_brake: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "9")
    @runtimeProperty("ModSettings.displayName", "Invert clutch")
    @runtimeProperty("ModSettings.description", "Flip the clutch only, on top of Invert pedals.")
    public let invert_clutch: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "10")
    @runtimeProperty("ModSettings.displayName", "Shifter reverse button (0 = profile)")
    @runtimeProperty("ModSettings.description", "The H-shifter's reverse button. Button numbers as the plugin log shows them. On this page every number is 1 higher than in the plugin log.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "128")
    @runtimeProperty("ModSettings.step", "1")
    public let shifter_reverse_button: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "11")
    @runtimeProperty("ModSettings.displayName", "Shifter 1st gear button (0 = profile)")
    @runtimeProperty("ModSettings.description", "The H-shifter's 1st gear button; gears 2-6 are the next five buttons. -1 uses the profile's, or the button after reverse for a wheel whose profile has no shifter. On this page every number is 1 higher than in the plugin log.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "123")
    @runtimeProperty("ModSettings.step", "1")
    public let shifter_first_gear_button: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "12")
    @runtimeProperty("ModSettings.displayName", "Handbrake button (0 = profile)")
    @runtimeProperty("ModSettings.description", "The wheel button that holds the game's handbrake (the pad's A button). On this page every number is 1 higher than in the plugin log.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "128")
    @runtimeProperty("ModSettings.step", "1")
    public let handbrake_button: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "13")
    @runtimeProperty("ModSettings.displayName", "Upshift paddle button (0 = profile)")
    @runtimeProperty("ModSettings.description", "Shifts up with the manual gearbox (Transmission: Shift with), otherwise the pad's right bumper. On this page every number is 1 higher than in the plugin log.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "128")
    @runtimeProperty("ModSettings.step", "1")
    public let upshift_button: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "14")
    @runtimeProperty("ModSettings.displayName", "Downshift paddle button (0 = profile)")
    @runtimeProperty("ModSettings.description", "Shifts down with the manual gearbox (Transmission: Shift with), otherwise the pad's left bumper. On this page every number is 1 higher than in the plugin log.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "128")
    @runtimeProperty("ModSettings.step", "1")
    public let downshift_button: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "15")
    @runtimeProperty("ModSettings.displayName", "FFB on/off button (0 = profile)")
    @runtimeProperty("ModSettings.description", "Each press turns force feedback off or back on (the kill switch, like its key in the Keys group on the Dryverpunk page). The G923's + button. On this page every number is 1 higher than in the plugin log.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "128")
    @runtimeProperty("ModSettings.step", "1")
    public let ffb_toggle_button: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "16")
    @runtimeProperty("ModSettings.displayName", "Manual gearbox on/off button (0 = profile)")
    @runtimeProperty("ModSettings.description", "Each press turns the manual gearbox (Transmission group on the Dryverpunk page) on or off. The Mod Settings page doesn't follow it: the next change on the page sends the page's value again. The G923's - button. On this page every number is 1 higher than in the plugin log.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "128")
    @runtimeProperty("ModSettings.step", "1")
    public let gearbox_toggle_button: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Separate pedals")
    @runtimeProperty("ModSettings.category.order", "4")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Pedals on their own device")
    @runtimeProperty("ModSettings.description", "Read throttle, brake and clutch from a separate USB pedal set instead of the wheel. The Custom wheel overrides axis settings then pick the pedal device's axes (by default X, Y, Z), and the pedals count as released at the low end (Invert pedals flips it). The plugin log lists every game controller with its VID and PID.")
    public let pedals_enabled: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Separate pedals")
    @runtimeProperty("ModSettings.category.order", "4")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.dependency", "pedals_enabled")
    @runtimeProperty("ModSettings.displayName", "Device VID (0 = find by name)")
    @runtimeProperty("ModSettings.description", "The pedals' USB vendor ID as a decimal number (the log shows it). 0 picks the first controller without force feedback whose name contains \"pedal\".")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "65535")
    @runtimeProperty("ModSettings.step", "1")
    public let pedals_vid: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Separate pedals")
    @runtimeProperty("ModSettings.category.order", "4")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.dependency", "pedals_enabled")
    @runtimeProperty("ModSettings.displayName", "Device PID (0 = any)")
    @runtimeProperty("ModSettings.description", "The pedals' USB product ID as a decimal number (the log shows it).")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "65535")
    @runtimeProperty("ModSettings.step", "1")
    public let pedals_pid: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "External handbrake")
    @runtimeProperty("ModSettings.category.order", "5")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "External handbrake")
    @runtimeProperty("ModSettings.description", "Read a standalone USB handbrake lever as the game's handbrake, as well as the wheel's handbrake button. The plugin log lists every game controller with its VID and PID.")
    public let lever_enabled: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "External handbrake")
    @runtimeProperty("ModSettings.category.order", "5")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.dependency", "lever_enabled")
    @runtimeProperty("ModSettings.displayName", "Device VID (0 = find by name)")
    @runtimeProperty("ModSettings.description", "The lever's USB vendor ID as a decimal number (the log shows it). 0 picks the first controller whose name contains \"handbrake\".")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "65535")
    @runtimeProperty("ModSettings.step", "1")
    public let lever_vid: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "External handbrake")
    @runtimeProperty("ModSettings.category.order", "5")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.dependency", "lever_enabled")
    @runtimeProperty("ModSettings.displayName", "Device PID (0 = any)")
    @runtimeProperty("ModSettings.description", "The lever's USB product ID as a decimal number (the log shows it).")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "65535")
    @runtimeProperty("ModSettings.step", "1")
    public let lever_pid: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "External handbrake")
    @runtimeProperty("ModSettings.category.order", "5")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.dependency", "lever_enabled")
    @runtimeProperty("ModSettings.displayName", "Axis (0 = button)")
    @runtimeProperty("ModSettings.description", "In order from the lowest value: a button instead (the setting below, for levers in button mode), then X, Y, Z, Rx, Ry, Rz, slider 0, slider 1. On this page every number is 1 higher than in the plugin log.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "8")
    @runtimeProperty("ModSettings.step", "1")
    public let lever_axis: Int32 = 1;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "External handbrake")
    @runtimeProperty("ModSettings.category.order", "5")
    @runtimeProperty("ModSettings.order", "4")
    @runtimeProperty("ModSettings.dependency", "lever_enabled")
    @runtimeProperty("ModSettings.displayName", "Button (when axis is -1)")
    @runtimeProperty("ModSettings.description", "The lever's button, for levers in button mode.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "127")
    @runtimeProperty("ModSettings.step", "1")
    public let lever_button: Int32 = 0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "External handbrake")
    @runtimeProperty("ModSettings.category.order", "5")
    @runtimeProperty("ModSettings.order", "5")
    @runtimeProperty("ModSettings.dependency", "lever_enabled")
    @runtimeProperty("ModSettings.displayName", "On past")
    @runtimeProperty("ModSettings.description", "Lever travel (0..1) past which the handbrake is on; it turns off 0.1 lower, so a lever at the line doesn't flicker.")
    @runtimeProperty("ModSettings.min", "0.05")
    @runtimeProperty("ModSettings.max", "0.95")
    @runtimeProperty("ModSettings.step", "0.001")
    public let lever_on_at: Float = 0.3;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "External handbrake")
    @runtimeProperty("ModSettings.category.order", "5")
    @runtimeProperty("ModSettings.order", "6")
    @runtimeProperty("ModSettings.dependency", "lever_enabled")
    @runtimeProperty("ModSettings.displayName", "Invert lever")
    @runtimeProperty("ModSettings.description", "For levers that read high when released.")
    public let lever_invert: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "VR overrides")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Keep active when desktop window is unfocused")
    @runtimeProperty("ModSettings.description", "In VR, keep wheel steering, pedals, gearbox, buttons and FFB active while the headset is rendering even if the game's desktop mirror window loses focus. Keyboard keys (Keys group on the Dryverpunk page) still need the desktop window in front.")
    public let vr_allow_unfocused: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "VR overrides")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "Suppress VR steering overrides")
    @runtimeProperty("ModSettings.description", "Disable CyberpunkVR Port's live steering-curve physics override while the wheel is active and hold steering at center so VR hand-grab input does not fight the wheel. Restored automatically when disabled or unloaded.")
    public let vr_suppress_hand_steering: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Debug")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Debug tools")
    @runtimeProperty("ModSettings.description", "Developer tools: recording (the Record key below, F6 by default: the CSV and the memory scan together), the memory scan and poke, the method dump, drive model and export telemetry in the CET Dryverpunk window (shown while the CET overlay is open), and the triage and wheel preset files. Off, none of them run or write files.")
    public let debug: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Debug")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "Drive log")
    @runtimeProperty("ModSettings.description", "Writes what the car and the force feedback are doing into the plugin log (red4ext/logs/dryverpunk_plugin-*.log): the car on entering it, a line twice a second while driving, each wheel every two seconds, and gear changes, flat tires, wall contact, jumps and wheel lock as they happen. For reading a drive back afterwards; works without Debug tools.")
    public let drive_log: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Debug")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.dependency", "debug")
    @runtimeProperty("ModSettings.displayName", "Record telemetry binary per drive")
    @runtimeProperty("ModSettings.description", "Only with Debug tools on above. Automatically saves a compact binary troubleshooting capture (telemetry-<unix>.drvp in the CET mod folder) while driving and closes it on vehicle exit (paused time, menus and overlays aren't recorded). Includes game/mod versions, generic PC specs, controller list, settings, raw DirectInput/XInput inputs, all 16 FFB effect channels, and allowlisted driving/menu keys (only while actively driving with the game focused).")
    public let debug_telemetry_dump: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Debug")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.dependency", "debug")
    @runtimeProperty("ModSettings.displayName", "Record (debug tools)")
    @runtimeProperty("ModSettings.description", "Starts or stops recording: the telemetry CSV and the memory scan together. Only with Debug tools on above. Default F6.")
    public let key_record: EInputKey = EInputKey.IK_F6;

    // Whether Mod Settings is there and this registered with it.
    private let registered: Bool;

    private cb func OnInitialize() {
        this.registered = DryverpunkSettings_Register(this);
        this.Resend();
    }

    // Send every value again (DryverpunkSettingsResend), if Mod Settings is there.
    public func Resend() {
        if this.registered {
            this.Send();
        }
    }

    private cb func OnUninitialize() {
        DryverpunkSettings_Unregister(this);
    }

    public cb func OnModSettingsChange() -> Void {
        this.Send();
    }

    private func Send() {
        let text = "";
        text = text + "ffb.min_force=" + ToString(this.ffb_min_force) + "\n";
        text = text + "ffb.mass_weight=" + ToString(this.ffb_mass_weight) + "\n";
        text = text + "ffb.tire_peak_deg=" + ToString(this.ffb_tire_peak_deg) + "\n";
        text = text + "ffb.tire_fade_deg=" + ToString(this.ffb_tire_fade_deg) + "\n";
        text = text + "ffb.tire_per_car=" + ToString(this.ffb_tire_per_car) + "\n";
        text = text + "ffb.road_feel=" + ToString(this.ffb_road_feel) + "\n";
        text = text + "ffb.texture_feel=" + ToString(this.ffb_texture_feel) + "\n";
        text = text + "ffb.counter_feel=" + ToString(this.ffb_counter_feel) + "\n";
        text = text + "ffb.torque_steer_feel=" + ToString(this.ffb_torque_steer_feel) + "\n";
        text = text + "ffb.water_feel=" + ToString(this.ffb_water_feel) + "\n";
        text = text + "abs.enabled=" + ToString(this.abs_enabled) + "\n";
        text = text + "abs.slip=" + ToString(this.abs_slip) + "\n";
        text = text + "abs.vibration=" + ToString(this.abs_vibration) + "\n";
        text = text + "pedals.brake_full_at=" + ToString(this.brake_full_at) + "\n";
        text = text + "ffb.brake_feel=" + ToString(this.ffb_brake_feel) + "\n";
        text = text + "ffb.load_feel=" + ToString(this.ffb_load_feel) + "\n";
        text = text + "ffb.heave_feel=" + ToString(this.ffb_heave_feel) + "\n";
        text = text + "ffb.flat_feel=" + ToString(this.ffb_flat_feel) + "\n";
        text = text + "ffb.grind_feel=" + ToString(this.ffb_grind_feel) + "\n";
        text = text + "ffb.centering=" + ToString(this.ffb_centering) + "\n";
        text = text + "ffb.centering_damper=" + ToString(this.ffb_centering_damper) + "\n";
        text = text + "ffb.engine_buzz=" + ToString(this.ffb_engine_buzz) + "\n";
        text = text + "ffb.shift_kick=" + ToString(this.ffb_shift_kick) + "\n";
        text = text + "ffb.device_rate=" + ToString(EnumInt(this.ffb_device_rate)) + "\n";
        text = text + "steer.curve=" + ToString(this.steer_curve) + "\n";
        text = text + "steer.linear_lock=" + ToString(this.steer_linear_lock) + "\n";
        text = text + "gearbox.clutch_bite=" + ToString(this.clutch_bite) + "\n";
        text = text + "gearbox.stall_share=" + ToString(this.stall_share) + "\n";
        text = text + "gearbox.rev_match=" + ToString(this.rev_match) + "\n";
        text = text + "gearbox.rev_match_ms=" + ToString(this.rev_match_ms) + "\n";
        text = text + "gearbox.over_rev_guard=" + ToString(this.over_rev_guard) + "\n";
        text = text + "gearbox.free_rev=" + ToString(this.free_rev) + "\n";
        text = text + "gearbox.clutch_to_shift=" + ToString(this.clutch_to_shift) + "\n";
        text = text + "gearbox.paddle_dip_ms=" + ToString(this.paddle_dip_ms) + "\n";
        text = text + "ffb.fx.aligning=" + ToString(this.fx_aligning) + "\n";
        text = text + "ffb.fx.soft_lock=" + ToString(this.fx_soft_lock) + "\n";
        text = text + "ffb.fx.impact=" + ToString(this.fx_impact) + "\n";
        text = text + "ffb.fx.spring=" + ToString(this.fx_spring) + "\n";
        text = text + "ffb.fx.damper=" + ToString(this.fx_damper) + "\n";
        text = text + "ffb.fx.friction=" + ToString(this.fx_friction) + "\n";
        text = text + "ffb.fx.front_buzz=" + ToString(this.fx_front_buzz) + "\n";
        text = text + "ffb.fx.rear_rumble=" + ToString(this.fx_rear_rumble) + "\n";
        text = text + "ffb.fx.wheelspin=" + ToString(this.fx_wheelspin) + "\n";
        text = text + "ffb.fx.thump=" + ToString(this.fx_thump) + "\n";
        text = text + "ffb.fx.road=" + ToString(this.fx_road) + "\n";
        text = text + "ffb.fx.stall=" + ToString(this.fx_stall) + "\n";
        text = text + "ffb.fx.engine=" + ToString(this.fx_engine) + "\n";
        text = text + "ffb.fx.shift=" + ToString(this.fx_shift) + "\n";
        text = text + "ffb.fx.limiter=" + ToString(this.fx_limiter) + "\n";
        text = text + "ffb.fx.centering=" + ToString(this.fx_centering) + "\n";
        text = text + "wheel.rotation_deg=" + ToString(this.wheel_rotation_deg) + "\n";
        text = text + "wheel.invert_force=" + ToString(this.invert_force) + "\n";
        text = text + "wheel.steer_axis=" + ToString(this.steer_axis - 1) + "\n";
        text = text + "wheel.throttle_axis=" + ToString(this.throttle_axis - 1) + "\n";
        text = text + "wheel.brake_axis=" + ToString(this.brake_axis - 1) + "\n";
        text = text + "wheel.clutch_axis=" + ToString(this.clutch_axis - 1) + "\n";
        text = text + "wheel.invert_pedals=" + ToString(this.invert_pedals) + "\n";
        text = text + "wheel.invert_throttle=" + ToString(this.invert_throttle) + "\n";
        text = text + "wheel.invert_brake=" + ToString(this.invert_brake) + "\n";
        text = text + "wheel.invert_clutch=" + ToString(this.invert_clutch) + "\n";
        text = text + "wheel.shifter_reverse_button=" + ToString(this.shifter_reverse_button - 1) + "\n";
        text = text + "wheel.shifter_first_gear_button=" + ToString(this.shifter_first_gear_button - 1) + "\n";
        text = text + "wheel.handbrake_button=" + ToString(this.handbrake_button - 1) + "\n";
        text = text + "wheel.upshift_button=" + ToString(this.upshift_button - 1) + "\n";
        text = text + "wheel.downshift_button=" + ToString(this.downshift_button - 1) + "\n";
        text = text + "wheel.ffb_toggle_button=" + ToString(this.ffb_toggle_button - 1) + "\n";
        text = text + "wheel.gearbox_toggle_button=" + ToString(this.gearbox_toggle_button - 1) + "\n";
        text = text + "pedals.enabled=" + ToString(this.pedals_enabled) + "\n";
        text = text + "pedals.vid=" + ToString(this.pedals_vid) + "\n";
        text = text + "pedals.pid=" + ToString(this.pedals_pid) + "\n";
        text = text + "handbrake.enabled=" + ToString(this.lever_enabled) + "\n";
        text = text + "handbrake.vid=" + ToString(this.lever_vid) + "\n";
        text = text + "handbrake.pid=" + ToString(this.lever_pid) + "\n";
        text = text + "handbrake.axis=" + ToString(this.lever_axis - 1) + "\n";
        text = text + "handbrake.button=" + ToString(this.lever_button) + "\n";
        text = text + "handbrake.on_at=" + ToString(this.lever_on_at) + "\n";
        text = text + "handbrake.invert=" + ToString(this.lever_invert) + "\n";
        text = text + "vr.allow_unfocused=" + ToString(this.vr_allow_unfocused) + "\n";
        text = text + "vr.suppress_hand_steering=" + ToString(this.vr_suppress_hand_steering) + "\n";
        text = text + "debug.enabled=" + ToString(this.debug) + "\n";
        text = text + "debug.drive_log=" + ToString(this.drive_log) + "\n";
        text = text + "debug.telemetry_dump=" + ToString(this.debug_telemetry_dump) + "\n";
        text = text + "keys.record=" + ToString(EnumInt(this.key_record)) + "\n";
        // Errors are in the plugin's log.
        Dryverpunk_SetNativeSettings(text);
    }
}

// Mod Settings may fill in the saved values only after a service registers, so
// they're sent again once the player is attached (a save loaded), when they're in place.
// Also shows the legacy-settings warning on the HUD once, in the session that backed up user.ini.
public class DryverpunkSettingsResend extends ScriptableSystem {
    private let warnedLegacy: Bool;

    private func OnPlayerAttach(request: ref<PlayerAttachRequest>) -> Void {
        let container = GameInstance.GetScriptableServiceContainer();
        let main = container.GetService(n"DryverpunkSettings") as DryverpunkSettings;
        if IsDefined(main) {
            main.Resend();
        }
        let advanced = container.GetService(n"DryverpunkAdvancedSettings") as DryverpunkAdvancedSettings;
        if IsDefined(advanced) {
            advanced.Resend();
        }
        if !this.warnedLegacy {
            let warning = Dryverpunk_SettingsWarning();
            if StrLen(warning) > 0 {
                this.warnedLegacy = true;
                let bb = GameInstance.GetBlackboardSystem(this.GetGameInstance()).Get(GetAllBlackboardDefs().UI_Notifications);
                if IsDefined(bb) {
                    let msg: SimpleScreenMessage;
                    msg.isShown = true;
                    msg.duration = 12.0;
                    msg.message = warning;
                    bb.SetVariant(GetAllBlackboardDefs().UI_Notifications.WarningMessage, ToVariant(msg), true);
                }
            }
        }
    }
}

@if(ModuleExists("ModSettingsModule"))
func DryverpunkSettings_Register(self: ref<IScriptable>) -> Bool {
    ModSettings.RegisterListenerToClass(self);
    ModSettings.RegisterListenerToModifications(self);
    return true;
}

@if(!ModuleExists("ModSettingsModule"))
func DryverpunkSettings_Register(self: ref<IScriptable>) -> Bool {
    return false;
}

@if(ModuleExists("ModSettingsModule"))
func DryverpunkSettings_Unregister(self: ref<IScriptable>) {
    ModSettings.UnregisterListenerToClass(self);
    ModSettings.UnregisterListenerToModifications(self);
}

@if(!ModuleExists("ModSettingsModule"))
func DryverpunkSettings_Unregister(self: ref<IScriptable>) {}
