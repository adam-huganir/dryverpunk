// GENERATED from crates/plugin/src/settings/schema.rs by `task settings:reds`; don't edit.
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
    @runtimeProperty("ModSettings.displayName", "Rev lights (Logitech only)")
    @runtimeProperty("ModSettings.description", "Logitech wheels only. The wheel's rev LEDs follow the RPM, lit through the Logitech driver (G HUB must be running), and blink at the shift point. Turn off if the rim drifts, sticks off center or runs into its stop by itself.")
    public let rev_lights: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Transmission")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Manual gearbox")
    @runtimeProperty("ModSettings.description", "The H-shifter's or the paddles' gear is written into the transmission and the game's automatic is blocked for the player's car only (NPC cars keep shifting normally).")
    public let gearbox_manual: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Transmission")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "PRND automatic")
    @runtimeProperty("ModSettings.description", "With the manual gearbox off: the game's automatic picks the forward gears and you select P, R, N or D (Shift with). The brake never drives the car backward: it stops the car and keeps it stopped. D and R creep with the brake released, R drives backward on the throttle, N gives the throttle nothing, P holds the car with the handbrake. R and P only near a stop. The manual gearbox wins when both are on.")
    public let gearbox_prnd: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Transmission")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.displayName", "Shift with")
    @runtimeProperty("ModSettings.description", "Manual gearbox or PRND automatic. Manual: the paddles (and a sequential shifter) step R, N, 1, 2, ... (R only near a stop) and need no clutch. PRND: they step P, R, N, D (up toward D; P and R only near a stop), and the H-shifter's R gate is R, neutral N and any other gate D. Both: moving the H-shifter sets the gear, and the paddles go on from there. With H-shifter only, the paddles are the pad's bumpers.")
    public let shift_mode: DryverpunkShiftMode = DryverpunkShiftMode.both;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Transmission")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.dependency", "gearbox_manual")
    @runtimeProperty("ModSettings.displayName", "Strict clutch")
    @runtimeProperty("ModSettings.description", "No clutch assists. No automatic clutch: braking to a stop in gear without the clutch stalls, and so does moving the H-shifter into a gear without it (unless the engine is within 5% of the speed that gear needs). Rev matching's clutch assists are off too: no throttle lift between gears, no revving up or wait as a gear comes in, no throttle cut after it, and with the clutch down the engine is yours. A gear goes in the moment the clutch comes up. Only for the H-shifter: the paddles work like a dual-clutch gearbox and keep every assist. A stalled engine starts again with the clutch in or neutral and Engine start (Controls).")
    public let strict_clutch: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Transmission")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "4")
    @runtimeProperty("ModSettings.dependency", "gearbox_manual")
    @runtimeProperty("ModSettings.displayName", "Hill start assist")
    @runtimeProperty("ModSettings.description", "Stopped uphill with a gear selected and the clutch in, the car stays put for 2 seconds after you let go of the brake, or until the clutch starts to pull. Not in neutral, not downhill and not from the handbrake. Off, the car rolls back as soon as the brake is let go.")
    public let hill_start: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Transmission")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "5")
    @runtimeProperty("ModSettings.dependency", "gearbox_manual")
    @runtimeProperty("ModSettings.displayName", "Throttle starts a stalled engine")
    @runtimeProperty("ModSettings.description", "Off: a stalled engine starts only on the Engine start input or a push start. On: the throttle starts it too (past half with strict clutch; otherwise 1.5 s after the stall). With no start input bound at all, the throttle always starts it.")
    public let throttle_start: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Transmission")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "6")
    @runtimeProperty("ModSettings.displayName", "Parking brake")
    @runtimeProperty("ModSettings.description", "Hold the handbrake for a second while the car stands and it stays on after you let go, like a car's electric parking brake. Press the handbrake again to let it go, or just pull away: in gear, clutch up, on the throttle. While moving, the handbrake only holds while pressed.")
    public let park_brake: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Transmission")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "7")
    @runtimeProperty("ModSettings.displayName", "H-shifter handbrake gate")
    @runtimeProperty("ModSettings.description", "Use the H-shifter as a handbrake lever: one gate holds the game's handbrake while driving and out of menus, and neutral or any other gate releases it. Click the row, then move the lever into the gate; Apply to keep it. Click again to stop listening; middle click on it unsets it. While it's set, the H-shifter chooses no gears: with the manual gearbox the paddles shift, whatever Shift with says.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let handbrake_gate: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Car physics")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Air drag from the car's size (experimental)")
    @runtimeProperty("ModSettings.description", "Your car's air drag comes from its body's width and height, as a real car's does, and its tires get rolling resistance. The game's air drag is about six times a sports car's. Cars coast further and are faster at speed. Experimental.")
    public let air_drag: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "HUD")
    @runtimeProperty("ModSettings.category.order", "4")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Show the HUD")
    @runtimeProperty("ModSettings.description", "In-game panel while driving, in the bottom right of the screen left of the weapon panel: the top row (the game's autodrive wheel icon turning with the rim, the indicator lights and the gear) and the sections below.")
    public let hud_wheel: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "HUD")
    @runtimeProperty("ModSettings.category.order", "4")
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
    @runtimeProperty("ModSettings.category.order", "4")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.dependency", "hud_wheel")
    @runtimeProperty("ModSettings.displayName", "Tachometer")
    @runtimeProperty("ModSettings.description", "The HUD's RPM bars, under the top row.")
    public let hud_tach: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "HUD")
    @runtimeProperty("ModSettings.category.order", "4")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.dependency", "hud_wheel")
    @runtimeProperty("ModSettings.displayName", "Pedals")
    @runtimeProperty("ModSettings.description", "The HUD's clutch, brake and throttle meters.")
    public let hud_pedals: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "HUD")
    @runtimeProperty("ModSettings.category.order", "4")
    @runtimeProperty("ModSettings.order", "4")
    @runtimeProperty("ModSettings.dependency", "hud_wheel")
    @runtimeProperty("ModSettings.displayName", "Force feedback cue")
    @runtimeProperty("ModSettings.description", "The HUD's name of the vibration cue playing.")
    public let hud_cue: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Wheel preferences")
    @runtimeProperty("ModSettings.category.order", "5")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Clutch pedal brakes")
    @runtimeProperty("ModSettings.description", "The clutch pedal brakes too (the harder-pressed of the two counts), for pedal sets where the clutch is the softer pedal. The manual gearbox then sees no clutch.")
    public let clutch_as_brake: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Wheel preferences")
    @runtimeProperty("ModSettings.category.order", "5")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "Wheel buttons as pad buttons")
    @runtimeProperty("ModSettings.description", "The Game actions binds (the wheel's A, B, X, Y, D-pad, ... by default) reach the game as Xbox controller 0's buttons, so the game's gamepad controls apply: X horn, B exit (hold), D-pad left lights, and so on. Off: only the handbrake still goes through.")
    public let pad_buttons: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Wheel preferences")
    @runtimeProperty("ModSettings.category.order", "5")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.displayName", "Pass the game's controller rumble")
    @runtimeProperty("ModSettings.description", "Off: the game's rumble for Xbox controller 0 is dropped. The G923 (Xbox edition) can receive it and turn the rim by itself while driving. Turn on only to feel rumble on a separate gamepad.")
    public let game_rumble: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Controls")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Force feedback on/off")
    @runtimeProperty("ModSettings.description", "Each press turns force feedback off or back on, like Pause (the kill switch, always on). A wheel button, a button or POV direction on any controller, or a key. Profile: the wheel profile's button (the G923's +). Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_ffb_toggle: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Controls")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "Manual gearbox on/off")
    @runtimeProperty("ModSettings.description", "Each press turns the manual gearbox (Transmission group) on or off. The Mod Settings page doesn't follow it: the next change on the page sends the page's value again. Profile: the wheel profile's button (the G923's -). Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_gearbox_toggle: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Controls")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.displayName", "HUD on/off")
    @runtimeProperty("ModSettings.description", "Each press shows or hides Dryverpunk's HUD (HUD: Show the HUD). A wheel button, a button or POV direction on any controller, or a key. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_hud_toggle: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Controls")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.displayName", "Cruise control")
    @runtimeProperty("ModSettings.description", "One button. Hold it for half a second: cruise holds the speed you have now, with the throttle only. Tap it: back to the last set speed, or off if cruise is on. The brake, clutch, handbrake, neutral, a stall or an impact switch it off. Unset by default. Click the row, then tap the input (the hold is built in, so don't hold it while binding); Apply to keep it. Click again to stop listening; middle click on it unsets it.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_cruise: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Controls")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "4")
    @runtimeProperty("ModSettings.displayName", "Cruise speed +")
    @runtimeProperty("ModSettings.description", "The cruise speed up by its step per press, 5 km/h at a time while held. Unset by default. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer).")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_cruise_up: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Controls")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "5")
    @runtimeProperty("ModSettings.displayName", "Cruise speed -")
    @runtimeProperty("ModSettings.description", "The cruise speed down by its step per press, 5 km/h at a time while held. Unset by default. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer).")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_cruise_down: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Controls")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "6")
    @runtimeProperty("ModSettings.displayName", "Strict clutch on/off")
    @runtimeProperty("ModSettings.description", "Each press turns Strict clutch (Transmission) on or off, while the manual gearbox is on. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_strict_clutch_toggle: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Controls")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "7")
    @runtimeProperty("ModSettings.displayName", "Handbrake")
    @runtimeProperty("ModSettings.description", "Holds the game's handbrake (the pad's A button), as well as an external handbrake lever and the H-shifter handbrake gate. Profile: the wheel profile's button. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_handbrake: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Controls")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "8")
    @runtimeProperty("ModSettings.displayName", "Upshift paddle")
    @runtimeProperty("ModSettings.description", "Shifts up with the manual gearbox, or toward D with the PRND automatic (Transmission: Shift with), otherwise the pad's right bumper. Profile: the wheel profile's paddle. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_upshift: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Controls")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "9")
    @runtimeProperty("ModSettings.displayName", "Downshift paddle")
    @runtimeProperty("ModSettings.description", "Shifts down with the manual gearbox, or toward P with the PRND automatic (Transmission: Shift with), otherwise the pad's left bumper. Profile: the wheel profile's paddle. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_downshift: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Controls")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "10")
    @runtimeProperty("ModSettings.displayName", "Engine start")
    @runtimeProperty("ModSettings.description", "Manual gearbox, the ignition: a press starts the engine (clutch in or neutral) after a stall; held 0.7 s, it switches the engine off. So does the game's Engine bind. Profile: the dial press on the G29 and G923. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_engine_start: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Controls")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "11")
    @runtimeProperty("ModSettings.displayName", "Sequential shifter up")
    @runtimeProperty("ModSettings.description", "A sequential shifter on its own USB device (or any button): shifts up with the manual gearbox (toward D with the PRND automatic), like the upshift paddle, which keeps working. Click the row, then shift up; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Middle click on it unsets it.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_seq_up: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Controls")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "12")
    @runtimeProperty("ModSettings.displayName", "Sequential shifter down")
    @runtimeProperty("ModSettings.description", "A sequential shifter on its own USB device (or any button): shifts down with the manual gearbox (toward P with the PRND automatic), like the downshift paddle, which keeps working. Click the row, then shift down; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Middle click on it unsets it.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_seq_down: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Controls")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "13")
    @runtimeProperty("ModSettings.displayName", "Modifier (shift layer)")
    @runtimeProperty("ModSettings.description", "While it's held, other inputs do their modified action: bind one by holding the modifier, then pressing the input, on its row. Inputs with no modified action act as usual. Tapped alone, the modifier does what its own input is bound to, on release. A wheel button, a button or POV direction on any controller, or a key. Click the row, then press the input; Apply to keep it. Click Apply before binding other rows with it: until then they don't see it as the modifier. Middle click on it unsets it.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_modifier: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Controls")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "14")
    @runtimeProperty("ModSettings.displayName", "Hold time (ms)")
    @runtimeProperty("ModSettings.description", "How long an input is held before its hold action acts, and before a row listening takes it as a hold. An input with a hold action does its plain action on release instead of on press.")
    @runtimeProperty("ModSettings.min", "200")
    @runtimeProperty("ModSettings.max", "1000")
    @runtimeProperty("ModSettings.step", "1")
    public let hold_ms: Int32 = 400;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Controls")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "15")
    @runtimeProperty("ModSettings.displayName", "Double-tap window (ms)")
    @runtimeProperty("ModSettings.description", "How soon after the first press the second must come for a double tap. An input with a double-tap action does its plain action once this has passed, or at once when another bound input is pressed; held past it, the plain action stays on until release.")
    @runtimeProperty("ModSettings.min", "150")
    @runtimeProperty("ModSettings.max", "600")
    @runtimeProperty("ModSettings.step", "1")
    public let double_tap_ms: Int32 = 250;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Engine on/off")
    @runtimeProperty("ModSettings.description", "Turns the engine of the car you drive off, or on again. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_engine: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "Horn")
    @runtimeProperty("ModSettings.description", "Sounds the horn while held, straight on the car (not the pad's X). Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_horn: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.displayName", "Headlights")
    @runtimeProperty("ModSettings.description", "Each press steps the headlights off, on, high beams, as the game's lights button does. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_headlights: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.displayName", "High beams on/off")
    @runtimeProperty("ModSettings.description", "Switches between high beams and normal headlights. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_high_beams: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "4")
    @runtimeProperty("ModSettings.displayName", "Left blinker")
    @runtimeProperty("ModSettings.description", "Each press turns the left blinker on or off (the game has no blinker control of its own). Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_blinker_left: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "5")
    @runtimeProperty("ModSettings.displayName", "Right blinker")
    @runtimeProperty("ModSettings.description", "Each press turns the right blinker on or off. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_blinker_right: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "6")
    @runtimeProperty("ModSettings.displayName", "Hazard lights")
    @runtimeProperty("ModSettings.description", "Each press turns both blinkers on or off. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_hazards: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "7")
    @runtimeProperty("ModSettings.displayName", "Interior light")
    @runtimeProperty("ModSettings.description", "Each press turns the cabin light on or off. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_interior_light: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "8")
    @runtimeProperty("ModSettings.displayName", "Utility light")
    @runtimeProperty("ModSettings.description", "Each press turns the car's utility light on or off, on cars that have one. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_utility_light: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "9")
    @runtimeProperty("ModSettings.displayName", "Radio on/off")
    @runtimeProperty("ModSettings.description", "Turns the car radio on or off, straight on the car (not the pad's RB). Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_radio: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "10")
    @runtimeProperty("ModSettings.displayName", "Next radio station")
    @runtimeProperty("ModSettings.description", "Each press tunes the car radio to the next station. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_radio_next: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "11")
    @runtimeProperty("ModSettings.displayName", "Radio volume up")
    @runtimeProperty("ModSettings.description", "Each press turns the car radio up one step, the setting the game's radio menu changes (Audio: Car radio volume). Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_radio_volume_up: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "12")
    @runtimeProperty("ModSettings.displayName", "Radio volume down")
    @runtimeProperty("ModSettings.description", "Each press turns the car radio down one step, the setting the game's radio menu changes (Audio: Car radio volume). Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_radio_volume_down: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "13")
    @runtimeProperty("ModSettings.displayName", "Headlight flash")
    @runtimeProperty("ModSettings.description", "High beams while held, then back to the headlights as they were: a flash to signal. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_flash: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "14")
    @runtimeProperty("ModSettings.displayName", "Driver's door")
    @runtimeProperty("ModSettings.description", "Opens the driver's door, or closes it. The game closes open doors by itself once the car is going fast enough. Not on bikes. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_door: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "15")
    @runtimeProperty("ModSettings.displayName", "All doors")
    @runtimeProperty("ModSettings.description", "Opens every door, or closes them all if one is open. Not on bikes. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_doors: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "16")
    @runtimeProperty("ModSettings.displayName", "Driver's window")
    @runtimeProperty("ModSettings.description", "Rolls the driver's window down, or up, on cars whose windows roll down. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_window: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "17")
    @runtimeProperty("ModSettings.displayName", "All windows")
    @runtimeProperty("ModSettings.description", "Rolls every window down, or up if one is down, on cars whose windows roll down. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_windows: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "18")
    @runtimeProperty("ModSettings.displayName", "Hood")
    @runtimeProperty("ModSettings.description", "Opens the hood, or closes it. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_hood: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "19")
    @runtimeProperty("ModSettings.displayName", "Trunk")
    @runtimeProperty("ModSettings.description", "Opens the trunk, or closes it. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_trunk: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "20")
    @runtimeProperty("ModSettings.displayName", "Spoiler")
    @runtimeProperty("ModSettings.description", "Deploys the spoiler or retracts it, on cars that have one. Once moved by this bind, it stays where it was put instead of following the car's speed, until you leave the car. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_spoiler: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "21")
    @runtimeProperty("ModSettings.displayName", "Crystal dome")
    @runtimeProperty("ModSettings.description", "Turns the crystal dome (the screens over the windows on armored cars) on or off, on cars that have one. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_crystal_dome: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "22")
    @runtimeProperty("ModSettings.displayName", "Crystal Coat picker")
    @runtimeProperty("ModSettings.description", "Opens the Crystal Coat paint picker, as holding the game's D-pad left does, on cars that have Crystal Coat. Elsewhere, the game's notice says why not. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_crystal_coat: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "23")
    @runtimeProperty("ModSettings.displayName", "Crystal Coat on/off")
    @runtimeProperty("ModSettings.description", "Turns the car's Crystal Coat paint on or off; with no paint chosen yet, opens the picker. Only on cars that have Crystal Coat. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_crystal_coat_toggle: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "24")
    @runtimeProperty("ModSettings.displayName", "Police lights")
    @runtimeProperty("ModSettings.description", "Turns the police lights on or off, on police cars. Off also stops the siren. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_police_lights: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "25")
    @runtimeProperty("ModSettings.displayName", "Siren")
    @runtimeProperty("ModSettings.description", "Turns the siren on or off, on police cars. The siren turns the police lights on with it. Acts on the car you're driving, while driving and out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_siren: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "26")
    @runtimeProperty("ModSettings.displayName", "Look left")
    @runtimeProperty("ModSettings.description", "Turns your view 90 degrees to the left while held, and back to straight ahead on release. With Look up also held it is 45 degrees, with Look back 135. Acts while you drive in first person, out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_look_left: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "27")
    @runtimeProperty("ModSettings.displayName", "Look right")
    @runtimeProperty("ModSettings.description", "Turns your view 90 degrees to the right while held, and back to straight ahead on release. With Look up also held it is 45 degrees, with Look back 135. Acts while you drive in first person, out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_look_right: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "28")
    @runtimeProperty("ModSettings.displayName", "Look up")
    @runtimeProperty("ModSettings.description", "Tilts your view up 25 degrees while held (traffic lights), and back on release. Held with Look left or Look right it makes that a 45 degree glance. Acts while you drive in first person, out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_look_up: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "29")
    @runtimeProperty("ModSettings.displayName", "Look back")
    @runtimeProperty("ModSettings.description", "Turns your view straight back while held, and back to straight ahead on release. Held with Look left or Look right it looks over that shoulder (135 degrees). Acts while you drive in first person, out of menus. Unset by default: wheel buttons reach the game as pad buttons (Game actions), so unset or move the Game actions row for a button bound here. Click the row, then press the input; Apply to keep it.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_vehicle_look_back: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "30")
    @runtimeProperty("ModSettings.displayName", "Blinkers cancel themselves")
    @runtimeProperty("ModSettings.description", "A left or right blinker turned on by its bind goes off by itself once the wheel has turned its way and come back toward center, as in a real car. The hazards never do.")
    public let blinker_cancel: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "31")
    @runtimeProperty("ModSettings.dependency", "blinker_cancel")
    @runtimeProperty("ModSettings.displayName", "Blinker cancel: turn, degrees")
    @runtimeProperty("ModSettings.description", "How far the wheel (at the rim) has to turn the blinker's way before coming back cancels it.")
    @runtimeProperty("ModSettings.min", "30")
    @runtimeProperty("ModSettings.max", "360")
    @runtimeProperty("ModSettings.step", "1")
    public let blinker_cancel_deg: Float = 90.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Vehicle")
    @runtimeProperty("ModSettings.category.order", "7")
    @runtimeProperty("ModSettings.order", "32")
    @runtimeProperty("ModSettings.dependency", "blinker_cancel")
    @runtimeProperty("ModSettings.displayName", "Blinker cancel: back to, degrees")
    @runtimeProperty("ModSettings.description", "How close to center the wheel (at the rim) has to come back for the blinker to cancel.")
    @runtimeProperty("ModSettings.min", "5")
    @runtimeProperty("ModSettings.max", "90")
    @runtimeProperty("ModSettings.step", "0.1")
    public let blinker_center_deg: Float = 20.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Game actions")
    @runtimeProperty("ModSettings.category.order", "8")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "A button (handbrake in the car; confirm)")
    @runtimeProperty("ModSettings.description", "Pad A: the handbrake in the car (also the Handbrake row), confirm and dialogue choice 3 elsewhere. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_pad_a: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Game actions")
    @runtimeProperty("ModSettings.category.order", "8")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "B button (exit the car, held; back)")
    @runtimeProperty("ModSettings.description", "Pad B: exit the vehicle (hold) in the car, back / cancel in menus. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_pad_b: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Game actions")
    @runtimeProperty("ModSettings.category.order", "8")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.displayName", "X button (horn in the car; reload, dialogue)")
    @runtimeProperty("ModSettings.description", "Pad X: the game's horn in the car (or bind Horn under Vehicle), reload and dialogue choice 1 elsewhere. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_pad_x: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Game actions")
    @runtimeProperty("ModSettings.category.order", "8")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.displayName", "Y button (draw a weapon in the car)")
    @runtimeProperty("ModSettings.description", "Pad Y: draw a weapon (driver combat) in the car, the weapon wheel elsewhere. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_pad_y: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Game actions")
    @runtimeProperty("ModSettings.category.order", "8")
    @runtimeProperty("ModSettings.order", "4")
    @runtimeProperty("ModSettings.displayName", "RB (radio in the car; next tab)")
    @runtimeProperty("ModSettings.description", "Pad RB: the game's radio in the car (or bind Radio under Vehicle; also the upshift paddle while the paddles don't shift gears), next tab in menus. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_pad_rb: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Game actions")
    @runtimeProperty("ModSettings.category.order", "8")
    @runtimeProperty("ModSettings.order", "5")
    @runtimeProperty("ModSettings.displayName", "LB (aim in the car; previous tab)")
    @runtimeProperty("ModSettings.description", "Pad LB: aim in driver combat (also the downshift paddle while the paddles don't shift gears), previous tab in menus. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_pad_lb: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Game actions")
    @runtimeProperty("ModSettings.category.order", "8")
    @runtimeProperty("ModSettings.order", "6")
    @runtimeProperty("ModSettings.displayName", "Left stick press (autodrive, camera reset)")
    @runtimeProperty("ModSettings.description", "Pad left stick press: autodrive and the camera reset in the car. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_pad_ls: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Game actions")
    @runtimeProperty("ModSettings.category.order", "8")
    @runtimeProperty("ModSettings.order", "7")
    @runtimeProperty("ModSettings.displayName", "Right stick press (reverse camera)")
    @runtimeProperty("ModSettings.description", "Pad right stick press: the reverse camera in the car. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_pad_rs: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Game actions")
    @runtimeProperty("ModSettings.category.order", "8")
    @runtimeProperty("ModSettings.order", "8")
    @runtimeProperty("ModSettings.displayName", "Menu button (map, hub)")
    @runtimeProperty("ModSettings.description", "Pad Menu (Start): the hub menu and map. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_pad_menu: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Game actions")
    @runtimeProperty("ModSettings.category.order", "8")
    @runtimeProperty("ModSettings.order", "9")
    @runtimeProperty("ModSettings.displayName", "View button (pause menu)")
    @runtimeProperty("ModSettings.description", "Pad View (Back): the pause menu. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_pad_view: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Game actions")
    @runtimeProperty("ModSettings.category.order", "8")
    @runtimeProperty("ModSettings.order", "10")
    @runtimeProperty("ModSettings.displayName", "D-pad left (lights, siren in the car)")
    @runtimeProperty("ModSettings.description", "Pad D-pad left: the game's lights cycle (or siren) in the car (or bind Headlights under Vehicle), and menus. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_pad_dpad_left: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Game actions")
    @runtimeProperty("ModSettings.category.order", "8")
    @runtimeProperty("ModSettings.order", "11")
    @runtimeProperty("ModSettings.displayName", "D-pad right (camera in the car)")
    @runtimeProperty("ModSettings.description", "Pad D-pad right: the camera view in the car, and menus. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_pad_dpad_right: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Game actions")
    @runtimeProperty("ModSettings.category.order", "8")
    @runtimeProperty("ModSettings.order", "12")
    @runtimeProperty("ModSettings.displayName", "D-pad up (healing item)")
    @runtimeProperty("ModSettings.description", "Pad D-pad up: a healing item, dialogue choices and menus. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_pad_dpad_up: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Game actions")
    @runtimeProperty("ModSettings.category.order", "8")
    @runtimeProperty("ModSettings.order", "13")
    @runtimeProperty("ModSettings.displayName", "D-pad down (phone)")
    @runtimeProperty("ModSettings.description", "Pad D-pad down: the phone (answer / reject), dialogue choices and menus. Reaches the game as Xbox controller 0's button, so the game decides what it does where; needs Wheel buttons as pad buttons on. Profile: the wheel's own button for it. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_pad_dpad_down: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "VR")
    @runtimeProperty("ModSettings.category.order", "9")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "CyberpunkVR Port compatibility")
    @runtimeProperty("ModSettings.description", "Auto-detect CyberpunkVR Port and apply VR compatibility: unfocused-window handling, VR menu safety gate, and live steering-curve conflict suppression.")
    public let vr_enabled: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "VR")
    @runtimeProperty("ModSettings.category.order", "9")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.dependency", "vr_enabled")
    @runtimeProperty("ModSettings.displayName", "Match VR cabin wheel lock (325 deg)")
    @runtimeProperty("ModSettings.description", "While VR is active on a car, override Steering range to 325 degrees lock to lock (+/-162.5 deg) and invert CyberpunkVR Port's cabin wheel cubic curve so the in-game steering wheel matches your physical wheel 1:1.")
    public let vr_match_cabin_lock: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "VR")
    @runtimeProperty("ModSettings.category.order", "9")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.dependency", "vr_enabled")
    @runtimeProperty("ModSettings.displayName", "Hide Dryverpunk HUD in VR")
    @runtimeProperty("ModSettings.description", "Automatically hide the Dryverpunk HUD widgets while VR stereo is active.")
    public let vr_hide_hud: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "VR")
    @runtimeProperty("ModSettings.category.order", "9")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.dependency", "vr_enabled")
    @runtimeProperty("ModSettings.displayName", "Mount HUD on car dash in VR")
    @runtimeProperty("ModSettings.description", "While VR is active, show the Dryverpunk HUD as a 3D panel on the car's dash (via CyberpunkVR Port), placed for each car (a default spot for cars Dryverpunk has no mount for), so it rides with the car inside your field of view instead of off the screen edge.")
    public let vr_hud_dash: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "VR")
    @runtimeProperty("ModSettings.category.order", "9")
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
    @runtimeProperty("ModSettings.category.order", "9")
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
    @runtimeProperty("ModSettings.category.order", "9")
    @runtimeProperty("ModSettings.order", "6")
    @runtimeProperty("ModSettings.dependency", "vr_enabled")
    @runtimeProperty("ModSettings.displayName", "VR dash HUD: back / forward (m)")
    @runtimeProperty("ModSettings.description", "Moves the VR dash HUD from the car's mount, in meters (positive = forward, toward the windshield).")
    @runtimeProperty("ModSettings.min", "-0.3")
    @runtimeProperty("ModSettings.max", "1")
    @runtimeProperty("ModSettings.step", "0.01")
    public let vr_hud_forward: Float = 0.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Telemetry/Data Out (Forza)")
    @runtimeProperty("ModSettings.category.order", "10")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Enable UDP telemetry")
    @runtimeProperty("ModSettings.description", "Stream live vehicle telemetry over UDP to external dashboard apps (Stryder-IT SIM Dashboard, SimHub) or debug receivers.")
    public let telemetry_enabled: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Telemetry/Data Out (Forza)")
    @runtimeProperty("ModSettings.category.order", "10")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.dependency", "telemetry_enabled")
    @runtimeProperty("ModSettings.displayName", "UDP telemetry protocol")
    @runtimeProperty("ModSettings.description", "forza_dash sends the 311-byte Forza Motorsport Car Dash packet; forza_horizon sends the 324-byte Forza Horizon 4/5 packet.")
    public let telemetry_protocol: DryverpunkTelemetryProtocol = DryverpunkTelemetryProtocol.forza_dash;

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Telemetry/Data Out (Forza)")
    @runtimeProperty("ModSettings.category.order", "10")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.dependency", "telemetry_enabled")
    @runtimeProperty("ModSettings.displayName", "Target address (IP:port)")
    @runtimeProperty("ModSettings.description", "Destination IP address and UDP port, e.g. 127.0.0.1:5300 (same PC) or 192.168.1.42:5555 (phone, tablet or second PC on LAN). Also accepts localhost:port, a bare IP (defaults to port 5300) or :port (defaults to 127.0.0.1).")
    @runtimeProperty("ModSettings.maxLength", "64")
    public let telemetry_target: String = "127.0.0.1:5300";

    @runtimeProperty("ModSettings.mod", "Dryverpunk")
    @runtimeProperty("ModSettings.category", "Telemetry/Data Out (Forza)")
    @runtimeProperty("ModSettings.category.order", "10")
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
        text = text + "wheel.rev_lights=" + ToString(this.rev_lights) + "\n";
        text = text + "gearbox.manual=" + ToString(this.gearbox_manual) + "\n";
        text = text + "gearbox.prnd=" + ToString(this.gearbox_prnd) + "\n";
        text = text + "gearbox.shift_mode=" + ToString(EnumInt(this.shift_mode)) + "\n";
        text = text + "gearbox.strict_clutch=" + ToString(this.strict_clutch) + "\n";
        text = text + "gearbox.hill_start=" + ToString(this.hill_start) + "\n";
        text = text + "gearbox.throttle_start=" + ToString(this.throttle_start) + "\n";
        text = text + "handbrake.park=" + ToString(this.park_brake) + "\n";
        text = text + "handbrake.gate=" + this.handbrake_gate + "\n";
        text = text + "physics.air_drag=" + ToString(this.air_drag) + "\n";
        text = text + "hud.wheel=" + ToString(this.hud_wheel) + "\n";
        text = text + "hud.scale=" + ToString(this.hud_scale) + "\n";
        text = text + "hud.tach=" + ToString(this.hud_tach) + "\n";
        text = text + "hud.pedals=" + ToString(this.hud_pedals) + "\n";
        text = text + "hud.cue=" + ToString(this.hud_cue) + "\n";
        text = text + "wheel.clutch_as_brake=" + ToString(this.clutch_as_brake) + "\n";
        text = text + "input.pad_buttons=" + ToString(this.pad_buttons) + "\n";
        text = text + "input.game_rumble=" + ToString(this.game_rumble) + "\n";
        text = text + "controls.ffb_toggle=" + this.bind_ffb_toggle + "\n";
        text = text + "controls.gearbox_toggle=" + this.bind_gearbox_toggle + "\n";
        text = text + "controls.hud_toggle=" + this.bind_hud_toggle + "\n";
        text = text + "cruise.toggle=" + this.bind_cruise + "\n";
        text = text + "cruise.up=" + this.bind_cruise_up + "\n";
        text = text + "cruise.down=" + this.bind_cruise_down + "\n";
        text = text + "controls.strict_clutch_toggle=" + this.bind_strict_clutch_toggle + "\n";
        text = text + "controls.handbrake=" + this.bind_handbrake + "\n";
        text = text + "controls.upshift=" + this.bind_upshift + "\n";
        text = text + "controls.downshift=" + this.bind_downshift + "\n";
        text = text + "controls.engine_start=" + this.bind_engine_start + "\n";
        text = text + "controls.seq_up=" + this.bind_seq_up + "\n";
        text = text + "controls.seq_down=" + this.bind_seq_down + "\n";
        text = text + "controls.modifier=" + this.bind_modifier + "\n";
        text = text + "controls.hold_ms=" + ToString(this.hold_ms) + "\n";
        text = text + "controls.double_tap_ms=" + ToString(this.double_tap_ms) + "\n";
        text = text + "vehicle.engine=" + this.bind_vehicle_engine + "\n";
        text = text + "vehicle.horn=" + this.bind_vehicle_horn + "\n";
        text = text + "vehicle.headlights=" + this.bind_vehicle_headlights + "\n";
        text = text + "vehicle.high_beams=" + this.bind_vehicle_high_beams + "\n";
        text = text + "vehicle.blinker_left=" + this.bind_vehicle_blinker_left + "\n";
        text = text + "vehicle.blinker_right=" + this.bind_vehicle_blinker_right + "\n";
        text = text + "vehicle.hazards=" + this.bind_vehicle_hazards + "\n";
        text = text + "vehicle.interior_light=" + this.bind_vehicle_interior_light + "\n";
        text = text + "vehicle.utility_light=" + this.bind_vehicle_utility_light + "\n";
        text = text + "vehicle.radio=" + this.bind_vehicle_radio + "\n";
        text = text + "vehicle.radio_next=" + this.bind_vehicle_radio_next + "\n";
        text = text + "vehicle.radio_volume_up=" + this.bind_vehicle_radio_volume_up + "\n";
        text = text + "vehicle.radio_volume_down=" + this.bind_vehicle_radio_volume_down + "\n";
        text = text + "vehicle.flash=" + this.bind_vehicle_flash + "\n";
        text = text + "vehicle.door=" + this.bind_vehicle_door + "\n";
        text = text + "vehicle.doors=" + this.bind_vehicle_doors + "\n";
        text = text + "vehicle.window=" + this.bind_vehicle_window + "\n";
        text = text + "vehicle.windows=" + this.bind_vehicle_windows + "\n";
        text = text + "vehicle.hood=" + this.bind_vehicle_hood + "\n";
        text = text + "vehicle.trunk=" + this.bind_vehicle_trunk + "\n";
        text = text + "vehicle.spoiler=" + this.bind_vehicle_spoiler + "\n";
        text = text + "vehicle.crystal_dome=" + this.bind_vehicle_crystal_dome + "\n";
        text = text + "vehicle.crystal_coat=" + this.bind_vehicle_crystal_coat + "\n";
        text = text + "vehicle.crystal_coat_toggle=" + this.bind_vehicle_crystal_coat_toggle + "\n";
        text = text + "vehicle.police_lights=" + this.bind_vehicle_police_lights + "\n";
        text = text + "vehicle.siren=" + this.bind_vehicle_siren + "\n";
        text = text + "vehicle.look_left=" + this.bind_vehicle_look_left + "\n";
        text = text + "vehicle.look_right=" + this.bind_vehicle_look_right + "\n";
        text = text + "vehicle.look_up=" + this.bind_vehicle_look_up + "\n";
        text = text + "vehicle.look_back=" + this.bind_vehicle_look_back + "\n";
        text = text + "vehicle.blinker_cancel=" + ToString(this.blinker_cancel) + "\n";
        text = text + "vehicle.blinker_cancel_deg=" + ToString(this.blinker_cancel_deg) + "\n";
        text = text + "vehicle.blinker_center_deg=" + ToString(this.blinker_center_deg) + "\n";
        text = text + "pad.a=" + this.bind_pad_a + "\n";
        text = text + "pad.b=" + this.bind_pad_b + "\n";
        text = text + "pad.x=" + this.bind_pad_x + "\n";
        text = text + "pad.y=" + this.bind_pad_y + "\n";
        text = text + "pad.rb=" + this.bind_pad_rb + "\n";
        text = text + "pad.lb=" + this.bind_pad_lb + "\n";
        text = text + "pad.ls=" + this.bind_pad_ls + "\n";
        text = text + "pad.rs=" + this.bind_pad_rs + "\n";
        text = text + "pad.menu=" + this.bind_pad_menu + "\n";
        text = text + "pad.view=" + this.bind_pad_view + "\n";
        text = text + "pad.dpad_left=" + this.bind_pad_dpad_left + "\n";
        text = text + "pad.dpad_right=" + this.bind_pad_dpad_right + "\n";
        text = text + "pad.dpad_up=" + this.bind_pad_dpad_up + "\n";
        text = text + "pad.dpad_down=" + this.bind_pad_dpad_down + "\n";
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
    @runtimeProperty("ModSettings.displayName", "Parking weight (0 = off)")
    @runtimeProperty("ModSettings.description", "How heavy the steering is when stopped: the wheel's friction and damper at a standstill, fading to their driving level by 5 m/s (friction) and 10 m/s (damper); 1 = the designed level. Some wheel drivers scale these effects too (Moza Pit House's game friction and damper).")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "3")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_parking_weight: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "Soft-lock wall strength")
    @runtimeProperty("ModSettings.description", "The wall's force at the car's full lock, as a share of the wheel's full force (not scaled by Master gain). Lower it on a strong direct-drive base. The Soft lock switch below turns the wall off.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "1")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_soft_lock: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.displayName", "Steering weight by car mass (0 = off)")
    @runtimeProperty("ModSettings.description", "Heavier cars steer heavier: the cornering weight, centering, damper and friction scale with the car's mass against a 1,500 kg car. At 0.5 a 1,930 kg car is about 13% heavier and a 960 kg one 20% lighter; limited to 0.7-1.4 times. Not on motorcycles.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "1")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_mass_weight: Float = 0.5;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.displayName", "Grip from the tires: light from, degrees")
    @runtimeProperty("ModSettings.description", "The steering keeps its full weight until the front tires' own slip angle passes this (where they grip hardest), then goes light, so each car goes light at its own limit. Lower goes light sooner.")
    @runtimeProperty("ModSettings.min", "1")
    @runtimeProperty("ModSettings.max", "30")
    @runtimeProperty("ModSettings.step", "0.1")
    public let ffb_tire_peak_deg: Float = 12.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "4")
    @runtimeProperty("ModSettings.displayName", "Grip from the tires: lightest at, degrees")
    @runtimeProperty("ModSettings.description", "Front tire slip angle at which the steering is at its lightest (30% of its weight). Keep it above the angle it goes light from.")
    @runtimeProperty("ModSettings.min", "1")
    @runtimeProperty("ModSettings.max", "45")
    @runtimeProperty("ModSettings.step", "0.1")
    public let ffb_tire_fade_deg: Float = 22.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "5")
    @runtimeProperty("ModSettings.displayName", "High-speed centering (0 = off)")
    @runtimeProperty("ModSettings.description", "A pull back to center from the wheel's position above 10 m/s (full by 20 m/s); 1 = the designed level.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "2")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_centering: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "6")
    @runtimeProperty("ModSettings.displayName", "High-speed damper (0 = off)")
    @runtimeProperty("ModSettings.description", "Drag against how fast the wheel turns, above 10 m/s (full by 20 m/s), so a released wheel settles at center instead of swinging past it; 1 = the designed level. Raise it if the wheel still swings, lower it if steering feels sluggish.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "3")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_centering_damper: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "7")
    @runtimeProperty("ModSettings.displayName", "Engine buzz strength (0 = off)")
    @runtimeProperty("ModSettings.description", "A faint vibration that rises in strength and pitch with RPM; 1 = the designed level. Plays when no other cue does, or over a lighter road texture. The Engine buzz switch below also turns it off.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "2")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_engine_buzz: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "8")
    @runtimeProperty("ModSettings.displayName", "Gear shift kick (0 = off)")
    @runtimeProperty("ModSettings.description", "A short pulse on each gear change while moving; 1 = the designed level.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "2")
    @runtimeProperty("ModSettings.step", "0.01")
    public let ffb_shift_kick: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback tuning")
    @runtimeProperty("ModSettings.category.order", "0")
    @runtimeProperty("ModSettings.order", "9")
    @runtimeProperty("ModSettings.displayName", "Wheel update rate")
    @runtimeProperty("ModSettings.description", "Updates per second: how often the plugin reads the wheel and sends it the force, apart from the game's frame rate. 500 is the default; 250 for slower machines (still several times the frame rate). The plugin log shows how busy the wheel thread is.")
    public let ffb_device_rate: DryverpunkFfbDeviceRate = DryverpunkFfbDeviceRate.normal_500;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Steering curve (1 = linear)")
    @runtimeProperty("ModSettings.description", "Applies scaled^(1/curve): 1 is linear (the default, since Dryverpunk turns off useAlternativeTurnUpdate's squared steering branch); above 1 turns more near center. Ignored on cars while Match VR cabin wheel lock is active in VR.")
    @runtimeProperty("ModSettings.min", "1")
    @runtimeProperty("ModSettings.max", "3")
    @runtimeProperty("ModSettings.step", "0.01")
    public let steer_curve: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "Full steering lock at speed")
    @runtimeProperty("ModSettings.description", "On (the default), the car's front wheels keep their full steering lock at every speed. Off, the game's own steering applies, which turns the wheels less as speed rises. Turn it off if the game crashes a few seconds into hard acceleration. Off is not compatible with the VR mod (CyberpunkVR Port).")
    public let steer_linear_lock: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.displayName", "Clutch pedal counts as in past")
    @runtimeProperty("ModSettings.description", "Clutch pedal travel (0..1) past which the gear is disengaged.")
    @runtimeProperty("ModSettings.min", "0.05")
    @runtimeProperty("ModSettings.max", "0.95")
    @runtimeProperty("ModSettings.step", "0.001")
    public let clutch_bite: Float = 0.5;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.displayName", "PRND creep")
    @runtimeProperty("ModSettings.description", "PRND automatic: the throttle D and R give at a standstill with neither pedal pressed, fading to none at 1.5 m/s (5 km/h), like an automatic creeping. 0: no creep.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "1")
    @runtimeProperty("ModSettings.step", "0.01")
    public let prnd_creep: Float = 0.25;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "4")
    @runtimeProperty("ModSettings.displayName", "Rev matching")
    @runtimeProperty("ModSettings.description", "Manual gearbox assists, all off with this off. A gear engaging while moving sets the engine to the speed that gear needs, and the throttle is cut for a moment while the engine is still over it. The throttle lifts between H-shifter gears shifted without the clutch (0.5 s at most). A clutch pedal let out puts the gear in at once, and a difference in engine speed is felt as a tug: with the pedal down the engine idles unless you rev it, and the throttle is cut for the first 0.6 s while the engine is over the gear's speed. A gear coming in with the paddles, without the clutch or after the automatic clutch revs the engine up and waits for it: 0.12 to 0.25 s, or up to 0.5 s with the throttle closed and the engine over the gear's speed. Strict clutch turns all of it off for the H-shifter, except setting the engine to the gear's speed. Off, the game takes the gear at the engine's speed.")
    public let rev_match: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "5")
    @runtimeProperty("ModSettings.displayName", "Rev matching: longest throttle cut (ms)")
    @runtimeProperty("ModSettings.description", "The longest the throttle stays cut after a gear engages, in milliseconds, while the engine is still over the gear's speed. Shorter pulls again sooner but can spin the wheels; the throttle comes back over 0.1 s.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "500")
    @runtimeProperty("ModSettings.step", "1")
    public let rev_match_ms: Int32 = 150;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "6")
    @runtimeProperty("ModSettings.displayName", "Refuse gears that would over-rev")
    @runtimeProperty("ModSettings.description", "Manual gearbox: a gear isn't taken above 1.25 times its top speed (1st at motorway speed), and a downshift not above 0.97 times it (it would land on the limiter). The H-shifter's gear stays out and a paddle downshift is refused: pull again once the car is slower. Never the top gear. Off (the default), a gear is only refused where it would turn the engine past its maximum. A refused H-shifter gear needs the clutch pressed again.")
    public let over_rev_guard: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "7")
    @runtimeProperty("ModSettings.displayName", "Free revving with the clutch in")
    @runtimeProperty("ModSettings.description", "Manual gearbox, with rev matching on: while rolling with a gear selected and the clutch pedal in, the engine follows the throttle between idle and the limiter (so you can blip it before a downshift). Off, the game keeps the engine tied to the wheels. Experimental.")
    public let free_rev: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "8")
    @runtimeProperty("ModSettings.displayName", "Gear-change sound")
    @runtimeProperty("ModSettings.description", "Manual gearbox: the car's own gear-change sound plays as a gear goes in, the one the game's automatic plays. Off, manual shifts are silent.")
    public let shift_sound: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "9")
    @runtimeProperty("ModSettings.displayName", "Clutch slip")
    @runtimeProperty("ModSettings.description", "Manual gearbox: the clutch pedal slips. Around the bite point (0.2 of the travel either side) the clutch passes only as much of the engine's torque as the pedal lets it, and the engine revs freely above that, so you can hold the revs and slip it to pull away, and a dropped clutch at idle chokes the engine. Forward gears only.")
    public let clutch_slip: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "10")
    @runtimeProperty("ModSettings.displayName", "Clutch pulls the engine up")
    @runtimeProperty("ModSettings.description", "Manual gearbox, with rev matching on: a gear going in with the engine under its speed pulls the engine up quickly, as a clutch does, so the car gets a short tug. Off, the game slows the car down to the engine for up to two seconds. Clutch slip always pulls the engine up while the clutch slips.")
    public let clutch_pull: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "11")
    @runtimeProperty("ModSettings.displayName", "Roll freely out of gear")
    @runtimeProperty("ModSettings.description", "Manual gearbox: in neutral or with the clutch in, the car rolls on and down a slope as a real one does, slowed by its tires. Off, the game brakes a car with no gear in and holds it on a slope. The brake or handbrake holds it at a stop either way.")
    public let free_roll: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "12")
    @runtimeProperty("ModSettings.displayName", "Cruise control lowest speed (km/h)")
    @runtimeProperty("ModSettings.description", "Cruise control won't come on under this speed, and switches off 5 km/h under it.")
    @runtimeProperty("ModSettings.min", "10")
    @runtimeProperty("ModSettings.max", "150")
    @runtimeProperty("ModSettings.step", "1")
    public let cruise_min_kmh: Float = 30.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "13")
    @runtimeProperty("ModSettings.displayName", "Cruise step (km/h)")
    @runtimeProperty("ModSettings.description", "How far one press of + or - moves the cruise speed. Held, it moves 5 km/h at a time.")
    @runtimeProperty("ModSettings.min", "1")
    @runtimeProperty("ModSettings.max", "10")
    @runtimeProperty("ModSettings.step", "0.01")
    public let cruise_step_kmh: Float = 1.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "14")
    @runtimeProperty("ModSettings.displayName", "Warn about other driving mods")
    @runtimeProperty("ModSettings.description", "On entering a car whose driving setup another mod changes (Authentic Shift so far), the HUD says which mod and what of it overlaps with Dryverpunk, once a session per mod. The plugin log has a line for each car either way.")
    public let other_mods_warning: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "15")
    @runtimeProperty("ModSettings.displayName", "Game's uphill assist")
    @runtimeProperty("ModSettings.description", "The game pushes cars up slopes of up to 20 degrees (UphillDriveHelper; Authentic Shift's cars have it too). Off, a slope slows a car going up and rolls it back, as it does a real one. Read at game start: restart the game after changing it.")
    public let uphill_assist: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Steering & gearbox tuning")
    @runtimeProperty("ModSettings.category.order", "1")
    @runtimeProperty("ModSettings.order", "16")
    @runtimeProperty("ModSettings.displayName", "H-shifter needs the clutch")
    @runtimeProperty("ModSettings.description", "Manual gearbox: a gear picked with the H-shifter only goes in if the clutch pedal is pressed past its bite point. Without it the rim buzzes and the gearbox stays in neutral until you press the clutch. The paddles never need the clutch. Only for wheels with a clutch pedal. With strict clutch on, the H-shifter always needs the clutch, and a gear without it stalls the engine. Either way a gear goes in without the clutch if the engine is within 5% of the speed it needs (rev matched with the throttle in neutral).")
    public let clutch_to_shift: Bool = false;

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
    @runtimeProperty("ModSettings.displayName", "Thump (hits, landings, bumps)")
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
    @runtimeProperty("ModSettings.displayName", "Stall shudder and starter")
    @runtimeProperty("ModSettings.description", "On/off, for testing effects one at a time. Also the starter's crank after a stall.")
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
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "16")
    @runtimeProperty("ModSettings.displayName", "Brake slip buzz and lock-up pulse")
    @runtimeProperty("ModSettings.description", "A buzz as the front tires start to slip under the brake, and a slower pulse once a front wheel is close to locked.")
    public let fx_brake: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "17")
    @runtimeProperty("ModSettings.displayName", "Wall rasp and pull")
    @runtimeProperty("ModSettings.description", "A rasp and a pull toward a wall or another car you grind along, and the steering keeping its weight there.")
    public let fx_grind: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "18")
    @runtimeProperty("ModSettings.displayName", "Flat tire wobble and pull")
    @runtimeProperty("ModSettings.description", "One soft wobble per turn of a flat tire, and a pull toward a flat front one.")
    public let fx_flat_tire: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "19")
    @runtimeProperty("ModSettings.displayName", "Suspension swell")
    @runtimeProperty("ModSettings.description", "A slow, soft back-and-forth when the front suspension is pressed down (a dip, a landing).")
    public let fx_heave: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "20")
    @runtimeProperty("ModSettings.displayName", "Torque steer (front- and all-wheel drive)")
    @runtimeProperty("ModSettings.description", "A pull under throttle when one front wheel drives more than the other.")
    public let fx_torque_steer: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Force feedback effects")
    @runtimeProperty("ModSettings.category.order", "2")
    @runtimeProperty("ModSettings.order", "21")
    @runtimeProperty("ModSettings.displayName", "Driving into water")
    @runtimeProperty("ModSettings.description", "A dull thump on entry, then a light rim with some drag, and a short shudder as the engine dies. Off, the wheel acts as on land, without the landing thump and the stall shake.")
    public let fx_water: Bool = true;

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
    @runtimeProperty("ModSettings.displayName", "Custom minimum force")
    @runtimeProperty("ModSettings.description", "Off, the wheel profile's minimum force applies: 0.04 on Logitech's gear-driven wheels, which have a weak zone near center, and 0 on others, such as direct-drive bases, where a lift feels like a notch at center. On, Minimum force below sets it.")
    public let wheel_custom_min_force: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.dependency", "wheel_custom_min_force")
    @runtimeProperty("ModSettings.displayName", "Minimum force")
    @runtimeProperty("ModSettings.description", "Lifts small forces past the wheel's weak zone near center (0 = off). It ramps in through center, so raising it doesn't add a step on the straight. Used while Custom minimum force is on.")
    @runtimeProperty("ModSettings.min", "0")
    @runtimeProperty("ModSettings.max", "0.2")
    @runtimeProperty("ModSettings.step", "0.001")
    public let wheel_min_force: Float = 0.0;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "4")
    @runtimeProperty("ModSettings.displayName", "Steering axis")
    @runtimeProperty("ModSettings.description", "The wheel's steering axis; it has to be on the wheel, which the force feedback turns. Profile: the wheel profile's axis. Click the row, then press the pedal all the way (or turn the wheel right); Apply to keep it. The direction it moved is kept, so a pedal that reads high when released works as it is. Click again to stop listening; middle click on it puts back the profile's.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_steer: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "5")
    @runtimeProperty("ModSettings.displayName", "Throttle axis")
    @runtimeProperty("ModSettings.description", "The throttle pedal, on the wheel or a separate pedal set. Profile: the wheel profile's axis. Click the row, then press the pedal all the way (or turn the wheel right); Apply to keep it. The direction it moved is kept, so a pedal that reads high when released works as it is. Click again to stop listening; middle click on it puts back the profile's.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_throttle: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "6")
    @runtimeProperty("ModSettings.displayName", "Brake axis")
    @runtimeProperty("ModSettings.description", "The brake pedal, on the wheel or a separate pedal set. Profile: the wheel profile's axis. Click the row, then press the pedal all the way (or turn the wheel right); Apply to keep it. The direction it moved is kept, so a pedal that reads high when released works as it is. Click again to stop listening; middle click on it puts back the profile's.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_brake: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "7")
    @runtimeProperty("ModSettings.displayName", "Clutch axis")
    @runtimeProperty("ModSettings.description", "The clutch pedal, on the wheel or a separate pedal set. Profile: the wheel profile's axis (none on a wheel without a clutch). Click the row, then press the pedal all the way (or turn the wheel right); Apply to keep it. The direction it moved is kept, so a pedal that reads high when released works as it is. Click again to stop listening; middle click on it puts back the profile's.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_clutch: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "8")
    @runtimeProperty("ModSettings.displayName", "H-shifter reverse")
    @runtimeProperty("ModSettings.description", "The H-shifter's reverse gate, on the wheel or a shifter on its own USB device. Profile: the wheel profile's. Click the row, then move the lever into reverse; Apply to keep it. Middle click on it puts back the profile's.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_shifter_reverse: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "9")
    @runtimeProperty("ModSettings.displayName", "H-shifter 1st gear")
    @runtimeProperty("ModSettings.description", "The H-shifter's 1st gear; the other gears are the next buttons on the same device. Profile: the wheel profile's, or the button after reverse for a wheel whose profile has no shifter. Click the row, then move the lever into 1st; Apply to keep it. Middle click on it puts back the profile's.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_shifter_first_gear: String = "Profile (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Custom wheel overrides")
    @runtimeProperty("ModSettings.category.order", "3")
    @runtimeProperty("ModSettings.order", "10")
    @runtimeProperty("ModSettings.displayName", "H-shifter forward gears")
    @runtimeProperty("ModSettings.description", "How many forward gears the H-shifter has. With 7, the button after 6th gear's is 7th, unless that is reverse's. In a car with more gears than the shifter, 1st also stands for the gear after the shifter's last one, 2nd for the one after that, when the car is at the speed for it.")
    @runtimeProperty("ModSettings.min", "6")
    @runtimeProperty("ModSettings.max", "7")
    @runtimeProperty("ModSettings.step", "1")
    public let shifter_n_forward_gears: Int32 = 6;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "External handbrake")
    @runtimeProperty("ModSettings.category.order", "4")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Handbrake lever")
    @runtimeProperty("ModSettings.description", "A standalone USB handbrake lever, read as the game's handbrake as well as the Handbrake input: its axis (pulled past On past below) or, for levers in button mode, its button. Click the row, then pull the lever all the way; Apply to keep it. Middle click on it unsets it.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_handbrake_lever: String = "Unset (Click to bind)";

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "External handbrake")
    @runtimeProperty("ModSettings.category.order", "4")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "On past")
    @runtimeProperty("ModSettings.description", "Lever travel (0..1) past which the handbrake is on; it turns off 0.1 lower, so a lever at the line doesn't flicker.")
    @runtimeProperty("ModSettings.min", "0.05")
    @runtimeProperty("ModSettings.max", "0.95")
    @runtimeProperty("ModSettings.step", "0.001")
    public let lever_on_at: Float = 0.3;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "VR overrides")
    @runtimeProperty("ModSettings.category.order", "5")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Keep active when desktop window is unfocused")
    @runtimeProperty("ModSettings.description", "In VR, keep wheel steering, pedals, gearbox, buttons and FFB active while the headset is rendering even if the game's desktop mirror window loses focus. Keyboard keys (Keys group on the Dryverpunk page) still need the desktop window in front.")
    public let vr_allow_unfocused: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "VR overrides")
    @runtimeProperty("ModSettings.category.order", "5")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.displayName", "Suppress VR steering overrides")
    @runtimeProperty("ModSettings.description", "Disable CyberpunkVR Port's live steering-curve physics override while the wheel is active and hold steering at center so VR hand-grab input does not fight the wheel. Restored automatically when disabled or unloaded.")
    public let vr_suppress_hand_steering: Bool = true;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Debug")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "0")
    @runtimeProperty("ModSettings.displayName", "Debug tools")
    @runtimeProperty("ModSettings.description", "Developer tools: recording (the Record key below, F6 by default: a .drvp recording of the drive and the memory scan together), the memory scan and poke, the method dump, plugin status, drive model and export telemetry in the CET Dryverpunk debug window (shown while the CET overlay is open), and the triage and wheel preset files. Off, none of them run or write files.")
    public let debug: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Debug")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "1")
    @runtimeProperty("ModSettings.dependency", "debug")
    @runtimeProperty("ModSettings.displayName", "Record telemetry binary per drive")
    @runtimeProperty("ModSettings.description", "Only with Debug tools on above. Records every drive to a compact .drvp file (telemetry-<unix>.drvp in the CET mod folder), closed on vehicle exit (paused time, menus and overlays aren't recorded). Includes game/mod versions, generic PC specs, controller list, settings, raw DirectInput/XInput inputs, every FFB value, each device tick, the car physics, the CET mod's readings, and allowlisted driving/menu keys (only while actively driving with the game focused).")
    public let debug_telemetry_dump: Bool = false;

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Debug")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "2")
    @runtimeProperty("ModSettings.dependency", "debug")
    @runtimeProperty("ModSettings.displayName", "Record (debug tools)")
    @runtimeProperty("ModSettings.description", "Starts or stops a .drvp recording of this drive, with the memory scan, even with Record telemetry binary per drive off. Only with Debug tools on above. Default F6. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_record: String = "Key: F6";

    @runtimeProperty("ModSettings.mod", "Dryverpunk: Advanced")
    @runtimeProperty("ModSettings.category", "Debug")
    @runtimeProperty("ModSettings.category.order", "6")
    @runtimeProperty("ModSettings.order", "3")
    @runtimeProperty("ModSettings.dependency", "debug")
    @runtimeProperty("ModSettings.displayName", "Mark (debug tools)")
    @runtimeProperty("ModSettings.description", "Adds a marker to the open .drvp recording, for example to line it up with a video of the drive. Only with Debug tools on above. Unset by default. Click the row, then press the input; Apply to keep it (hold the input for a hold action, tap it twice for a double tap, or hold the modifier first for its layer). Click again to stop listening; middle click on it puts back the default.")
    @runtimeProperty("ModSettings.maxLength", "80")
    public let bind_mark: String = "Unset (Click to bind)";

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
        text = text + "ffb.parking_weight=" + ToString(this.ffb_parking_weight) + "\n";
        text = text + "ffb.soft_lock=" + ToString(this.ffb_soft_lock) + "\n";
        text = text + "ffb.mass_weight=" + ToString(this.ffb_mass_weight) + "\n";
        text = text + "ffb.tire_peak_deg=" + ToString(this.ffb_tire_peak_deg) + "\n";
        text = text + "ffb.tire_fade_deg=" + ToString(this.ffb_tire_fade_deg) + "\n";
        text = text + "ffb.centering=" + ToString(this.ffb_centering) + "\n";
        text = text + "ffb.centering_damper=" + ToString(this.ffb_centering_damper) + "\n";
        text = text + "ffb.engine_buzz=" + ToString(this.ffb_engine_buzz) + "\n";
        text = text + "ffb.shift_kick=" + ToString(this.ffb_shift_kick) + "\n";
        text = text + "ffb.device_rate=" + ToString(EnumInt(this.ffb_device_rate)) + "\n";
        text = text + "steer.curve=" + ToString(this.steer_curve) + "\n";
        text = text + "steer.linear_lock=" + ToString(this.steer_linear_lock) + "\n";
        text = text + "gearbox.clutch_bite=" + ToString(this.clutch_bite) + "\n";
        text = text + "gearbox.prnd_creep=" + ToString(this.prnd_creep) + "\n";
        text = text + "gearbox.rev_match=" + ToString(this.rev_match) + "\n";
        text = text + "gearbox.rev_match_ms=" + ToString(this.rev_match_ms) + "\n";
        text = text + "gearbox.over_rev_guard=" + ToString(this.over_rev_guard) + "\n";
        text = text + "gearbox.free_rev=" + ToString(this.free_rev) + "\n";
        text = text + "gearbox.shift_sound=" + ToString(this.shift_sound) + "\n";
        text = text + "gearbox.clutch_slip=" + ToString(this.clutch_slip) + "\n";
        text = text + "gearbox.clutch_pull=" + ToString(this.clutch_pull) + "\n";
        text = text + "gearbox.free_roll=" + ToString(this.free_roll) + "\n";
        text = text + "cruise.min_kmh=" + ToString(this.cruise_min_kmh) + "\n";
        text = text + "cruise.step_kmh=" + ToString(this.cruise_step_kmh) + "\n";
        text = text + "physics.other_mods_warning=" + ToString(this.other_mods_warning) + "\n";
        text = text + "physics.uphill_assist=" + ToString(this.uphill_assist) + "\n";
        text = text + "gearbox.clutch_to_shift=" + ToString(this.clutch_to_shift) + "\n";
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
        text = text + "ffb.fx.brake=" + ToString(this.fx_brake) + "\n";
        text = text + "ffb.fx.grind=" + ToString(this.fx_grind) + "\n";
        text = text + "ffb.fx.flat_tire=" + ToString(this.fx_flat_tire) + "\n";
        text = text + "ffb.fx.heave=" + ToString(this.fx_heave) + "\n";
        text = text + "ffb.fx.torque_steer=" + ToString(this.fx_torque_steer) + "\n";
        text = text + "ffb.fx.water=" + ToString(this.fx_water) + "\n";
        text = text + "wheel.rotation_deg=" + ToString(this.wheel_rotation_deg) + "\n";
        text = text + "wheel.invert_force=" + ToString(this.invert_force) + "\n";
        text = text + "wheel.custom_min_force=" + ToString(this.wheel_custom_min_force) + "\n";
        text = text + "wheel.min_force=" + ToString(this.wheel_min_force) + "\n";
        text = text + "wheel.steer=" + this.bind_steer + "\n";
        text = text + "wheel.throttle=" + this.bind_throttle + "\n";
        text = text + "wheel.brake=" + this.bind_brake + "\n";
        text = text + "wheel.clutch=" + this.bind_clutch + "\n";
        text = text + "wheel.shifter_reverse=" + this.bind_shifter_reverse + "\n";
        text = text + "wheel.shifter_first_gear=" + this.bind_shifter_first_gear + "\n";
        text = text + "wheel.shifter_gears=" + ToString(this.shifter_n_forward_gears) + "\n";
        text = text + "handbrake.lever=" + this.bind_handbrake_lever + "\n";
        text = text + "handbrake.on_at=" + ToString(this.lever_on_at) + "\n";
        text = text + "vr.allow_unfocused=" + ToString(this.vr_allow_unfocused) + "\n";
        text = text + "vr.suppress_hand_steering=" + ToString(this.vr_suppress_hand_steering) + "\n";
        text = text + "debug.enabled=" + ToString(this.debug) + "\n";
        text = text + "debug.telemetry_dump=" + ToString(this.debug_telemetry_dump) + "\n";
        text = text + "debug.record=" + this.bind_record + "\n";
        text = text + "debug.mark=" + this.bind_mark + "\n";
        // Errors are in the plugin's log.
        Dryverpunk_SetNativeSettings(text);
    }
}

// What a bind's row (bind_rows.reds) asks for while it listens, by its field name; ""
// for a row that isn't a bind.
public func DryverpunkBindPrompt(name: CName) -> String {
    if Equals(name, n"handbrake_gate") { return "Move the H-shifter into the gate"; }
    if Equals(name, n"bind_ffb_toggle") { return "Press the FFB on/off input"; }
    if Equals(name, n"bind_gearbox_toggle") { return "Press the gearbox on/off input"; }
    if Equals(name, n"bind_hud_toggle") { return "Press the HUD on/off input"; }
    if Equals(name, n"bind_cruise") { return "Press the cruise control input"; }
    if Equals(name, n"bind_cruise_up") { return "Press the cruise + input"; }
    if Equals(name, n"bind_cruise_down") { return "Press the cruise - input"; }
    if Equals(name, n"bind_strict_clutch_toggle") { return "Press the strict clutch on/off input"; }
    if Equals(name, n"bind_handbrake") { return "Press the handbrake input"; }
    if Equals(name, n"bind_upshift") { return "Press the upshift input"; }
    if Equals(name, n"bind_downshift") { return "Press the downshift input"; }
    if Equals(name, n"bind_engine_start") { return "Press the engine start input"; }
    if Equals(name, n"bind_seq_up") { return "Push the sequential shifter up"; }
    if Equals(name, n"bind_seq_down") { return "Pull the sequential shifter down"; }
    if Equals(name, n"bind_modifier") { return "Press the modifier input"; }
    if Equals(name, n"bind_vehicle_engine") { return "Press the input for Engine on/off"; }
    if Equals(name, n"bind_vehicle_horn") { return "Press the input for Horn"; }
    if Equals(name, n"bind_vehicle_headlights") { return "Press the input for Headlights"; }
    if Equals(name, n"bind_vehicle_high_beams") { return "Press the input for High beams on/off"; }
    if Equals(name, n"bind_vehicle_blinker_left") { return "Press the input for Left blinker"; }
    if Equals(name, n"bind_vehicle_blinker_right") { return "Press the input for Right blinker"; }
    if Equals(name, n"bind_vehicle_hazards") { return "Press the input for Hazard lights"; }
    if Equals(name, n"bind_vehicle_interior_light") { return "Press the input for Interior light"; }
    if Equals(name, n"bind_vehicle_utility_light") { return "Press the input for Utility light"; }
    if Equals(name, n"bind_vehicle_radio") { return "Press the input for Radio on/off"; }
    if Equals(name, n"bind_vehicle_radio_next") { return "Press the input for Next radio station"; }
    if Equals(name, n"bind_vehicle_radio_volume_up") { return "Press the input for Radio volume up"; }
    if Equals(name, n"bind_vehicle_radio_volume_down") { return "Press the input for Radio volume down"; }
    if Equals(name, n"bind_vehicle_flash") { return "Press the input for Headlight flash"; }
    if Equals(name, n"bind_vehicle_door") { return "Press the input for Driver's door"; }
    if Equals(name, n"bind_vehicle_doors") { return "Press the input for All doors"; }
    if Equals(name, n"bind_vehicle_window") { return "Press the input for Driver's window"; }
    if Equals(name, n"bind_vehicle_windows") { return "Press the input for All windows"; }
    if Equals(name, n"bind_vehicle_hood") { return "Press the input for Hood"; }
    if Equals(name, n"bind_vehicle_trunk") { return "Press the input for Trunk"; }
    if Equals(name, n"bind_vehicle_spoiler") { return "Press the input for Spoiler"; }
    if Equals(name, n"bind_vehicle_crystal_dome") { return "Press the input for Crystal dome"; }
    if Equals(name, n"bind_vehicle_crystal_coat") { return "Press the input for Crystal Coat picker"; }
    if Equals(name, n"bind_vehicle_crystal_coat_toggle") { return "Press the input for Crystal Coat on/off"; }
    if Equals(name, n"bind_vehicle_police_lights") { return "Press the input for Police lights"; }
    if Equals(name, n"bind_vehicle_siren") { return "Press the input for Siren"; }
    if Equals(name, n"bind_vehicle_look_left") { return "Press the input for Look left"; }
    if Equals(name, n"bind_vehicle_look_right") { return "Press the input for Look right"; }
    if Equals(name, n"bind_vehicle_look_up") { return "Press the input for Look up"; }
    if Equals(name, n"bind_vehicle_look_back") { return "Press the input for Look back"; }
    if Equals(name, n"bind_pad_a") { return "Press the input for the pad's A button"; }
    if Equals(name, n"bind_pad_b") { return "Press the input for the pad's B button"; }
    if Equals(name, n"bind_pad_x") { return "Press the input for the pad's X button"; }
    if Equals(name, n"bind_pad_y") { return "Press the input for the pad's Y button"; }
    if Equals(name, n"bind_pad_rb") { return "Press the input for the pad's RB"; }
    if Equals(name, n"bind_pad_lb") { return "Press the input for the pad's LB"; }
    if Equals(name, n"bind_pad_ls") { return "Press the input for the pad's Left stick press"; }
    if Equals(name, n"bind_pad_rs") { return "Press the input for the pad's Right stick press"; }
    if Equals(name, n"bind_pad_menu") { return "Press the input for the pad's Menu button"; }
    if Equals(name, n"bind_pad_view") { return "Press the input for the pad's View button"; }
    if Equals(name, n"bind_pad_dpad_left") { return "Press the input for the pad's D-pad left"; }
    if Equals(name, n"bind_pad_dpad_right") { return "Press the input for the pad's D-pad right"; }
    if Equals(name, n"bind_pad_dpad_up") { return "Press the input for the pad's D-pad up"; }
    if Equals(name, n"bind_pad_dpad_down") { return "Press the input for the pad's D-pad down"; }
    if Equals(name, n"bind_steer") { return "Turn the wheel to the right"; }
    if Equals(name, n"bind_throttle") { return "Press the throttle pedal"; }
    if Equals(name, n"bind_brake") { return "Press the brake pedal"; }
    if Equals(name, n"bind_clutch") { return "Press the clutch pedal"; }
    if Equals(name, n"bind_shifter_reverse") { return "Move the H-shifter into reverse"; }
    if Equals(name, n"bind_shifter_first_gear") { return "Move the H-shifter into 1st gear"; }
    if Equals(name, n"bind_handbrake_lever") { return "Pull the handbrake lever"; }
    if Equals(name, n"bind_record") { return "Press the record input"; }
    if Equals(name, n"bind_mark") { return "Press the mark input"; }
    return "";
}

// Mod Settings may fill in the saved values only after a service registers, so
// they're sent again once the player is attached (a save loaded), when they're in place.
// Also shows the settings warning on the HUD, once per session.
public class DryverpunkSettingsResend extends ScriptableSystem {
    private let warned: Bool;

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
        if !this.warned {
            let warning = Dryverpunk_SettingsWarning();
            if StrLen(warning) > 0 {
                this.warned = true;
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
