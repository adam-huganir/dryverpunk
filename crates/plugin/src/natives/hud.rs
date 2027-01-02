//! The HUD script's side (`redscript/dryverpunk/hud.reds`): the values its widgets show, read
//! each frame, and what it pushes back (autodrive, flat tires).

use std::sync::atomic::{AtomicBool, Ordering};

use atomic_float::AtomicF32;
use red4ext_rs::call;
use red4ext_rs::types::RedString;

use super::Reported;

/// The HUD widgets' values (redscript, `redscript/dryverpunk/hud.reds`), by index ([`Hud`]);
/// NaN when unknown. Set each plugin tick.
static HUD_VALUES: [AtomicF32; Hud::COUNT] = [const { AtomicF32::new(f32::NAN) }; Hud::COUNT];

/// `Dryverpunk_Hud` indices. The scripts have copies (`natives.reds`, `plugin_bridge.lua`); a
/// test checks them.
#[derive(Clone, Copy)]
pub enum Hud {
    /// The player is driving (0/1).
    Driving,
    /// The gear: the one the manual gearbox's shifter selects (not what's engaged: the clutch in
    /// or a stall engage neutral), also when it is refused, else the game's (−1 neutral, 0 reverse, 1.. forward).
    Gear,
    /// The manual gearbox is on (0/1).
    Manual,
    /// The manual gearbox's engine ([`EngineShown`]).
    Engine,
    /// RPM, 0..1 of idle to max.
    RpmFraction,
    /// The rim's angle, degrees, right positive.
    RimDeg,
    /// The wheel's rotation, degrees lock to lock.
    RotationDeg,
    /// Rim degrees lock to lock that give the car's full lock (`steer.range_deg`).
    SteerRangeDeg,
    /// The car's front wheel angle, degrees, right positive.
    RoadWheelDeg,
    /// The car's full lock, degrees.
    FullLockDeg,
    /// Pedals, 0..1.
    Throttle,
    Brake,
    Clutch,
    /// Which HUD parts are on: bit 0 the HUD and its top row (`hud.wheel`), 1 tachometer, 2
    /// pedals, 3 force feedback cue (the `hud.*` settings).
    Widgets,
    /// The widgets' scale.
    Scale,
    /// Riding a motorcycle (0/1).
    Bike,
    // Not shown on the HUD.
    /// The game's handbrake is held through the pad, from the wheel's button or the lever (0/1).
    Handbrake,
    /// The external handbrake lever, 0 (released) .. 1 (pulled); NaN in button mode or without one.
    Lever,
    /// The upshift and downshift paddles are held (0/1), whatever they do (shift or bumpers).
    UpshiftPaddle,
    DownshiftPaddle,
    /// The game's last rumble request for controller 0, left and right motor, 0..1 (whether or
    /// not it was passed on, setting `input.game_rumble`).
    RumbleLeft,
    RumbleRight,
    /// The engine's RPM, as the game reports it (NaN when unknown).
    Rpm,
    /// The strongest vibration cue playing ([`Cue`](dryverpunk_core::ffb::Cue); 0 none).
    Cue,
    /// Autodrive is on (0/1; NaN while the HUD script isn't reporting).
    Autodrive,
    /// While the rim follows the tires: the rim angle it is turned to, degrees (NaN otherwise).
    FollowDeg,
    /// The flat tires' bitmask (bit 0 front left, 1 front right, 2 rear right, 3 rear left).
    FlatTires,
    /// Pin the HUD to the car's dash in 3D stereo while VR is active (0/1).
    VrDash,
    /// VR dash HUD offset from the steering wheel hub, meters: right, up, forward.
    VrDashRight,
    VrDashUp,
    VrDashForward,
    /// The PRND automatic's position (0 P, 1 R, 2 N, 3 D); −1 when it
    /// isn't on. Not NaN: the HUD script's NaN test (`Dryverpunk_Known`) let NaN through, and the
    /// gear showed empty.
    Prnd,
    /// Why the selected gear doesn't go in ([`RefusalShown`]).
    Refused,
    /// Strict clutch applies: the manual gearbox with an H-shifter (0/1).
    StrictClutch,
    /// Cruise control's set speed, in the game's speedometer unit. 0 while off.
    Cruise,
}

/// `Hud::Engine`'s values. The HUD script goes by the numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EngineShown {
    Running = 0,
    /// The driver can still save it.
    Stalling = 1,
    Stalled = 2,
    Starting = 3,
    SwitchedOff = 4,
}

/// `Hud::Refused`'s values. The HUD script goes by the numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RefusalShown {
    None = 0,
    NoClutch = 1,
    OverRev = 2,
    RollingForward = 3,
}

impl Hud {
    const COUNT: usize = Hud::Cruise as usize + 1;

    pub fn set(self, value: f32) {
        HUD_VALUES[self as usize].store(value, Ordering::Relaxed);
    }

    pub fn get(self) -> f32 {
        HUD_VALUES[self as usize].load(Ordering::Relaxed)
    }
}

/// Shows `text` for `seconds` where the game warns the player (`DryverpunkMessage`, `hud.reds`).
/// Game thread only.
pub fn show_message(text: &str, seconds: f32) -> Result<(), String> {
    let shown = call!("DryverpunkMessage;StringFloat" (RedString::from(text), seconds) -> bool)
        .map_err(|e| e.to_string())?;
    shown.then_some(()).ok_or_else(|| "no HUD".into())
}

/// Flashes the mark's number, or that nothing is being recorded (`DryverpunkMarkFlash`,
/// `mark_flash.reds`). Game thread only.
pub fn flash_mark(mark: Option<u32>) -> Result<(), String> {
    let text = mark.map_or_else(|| "NOT RECORDING".into(), |number| format!("MARK {number}"));
    let shown = call!("DryverpunkMarkFlash;String" (RedString::from(text.as_str())) -> bool)
        .map_err(|e| e.to_string())?;
    shown.then_some(()).ok_or_else(|| "no HUD".into())
}

/// `Dryverpunk_Hud(index: Int32) -> Float`: one HUD value ([`Hud`]), NaN if out of range.
pub fn hud_value(index: i32) -> f32 {
    usize::try_from(index)
        .ok()
        .and_then(|i| HUD_VALUES.get(i))
        .map_or(f32::NAN, |value| value.load(Ordering::Relaxed))
}

/// Whether the game's autodrive is on (`UI_AutodriveData.AutoDriveEnabled`).
static AUTODRIVE: Reported<bool> = Reported::new();
/// Autodrive began to brake the car to a stop; cleared by [`take_autodrive_stops`].
static AUTODRIVE_STOPS: AtomicBool = AtomicBool::new(false);
/// The flat tires (bit 0 front left, 1 front right, 2 rear right, 3 rear left: the physics
/// wheel order).
static FLAT_TIRES: Reported<u8> = Reported::new();

/// `Dryverpunk_SetAutodrive(on: Bool)`, called by the HUD script each frame.
pub fn set_autodrive(on: bool) {
    AUTODRIVE.set(on);
}

/// `Dryverpunk_AutodriveStops()`, called when the game's autodrive begins to brake the car to a
/// stop.
pub fn autodrive_stops() {
    AUTODRIVE_STOPS.store(true, Ordering::Relaxed);
}

/// Whether it began to since the last call.
pub fn take_autodrive_stops() -> bool {
    AUTODRIVE_STOPS.swap(false, Ordering::Relaxed)
}

/// `Dryverpunk_SetFlatTires(mask: Int32)`, called by the HUD script each frame.
pub fn set_flat_tires(mask: i32) {
    FLAT_TIRES.set((mask & 0xF) as u8);
}

pub fn flat_tires() -> u8 {
    FLAT_TIRES.get().unwrap_or(0)
}

/// Whether autodrive is on: the car's own flag (`game::player_vehicle::autodrive`, a native,
/// so it works when the redscript HUD doesn't load), else the HUD script's report; `None` when
/// neither is known.
pub fn autodrive() -> Option<bool> {
    crate::game::player_vehicle::autodrive().or_else(|| AUTODRIVE.get())
}
