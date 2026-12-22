//! The HUD script's side (`redscript/dryverpunk/hud.reds`): the values its widgets show, read
//! each frame, and what it pushes back (autodrive, flat tires).

use super::Reported;
use crate::atomic::AtomicF32;

/// The HUD widgets' values (redscript, `redscript/dryverpunk/hud.reds`), by index ([`Hud`]);
/// NaN when unknown. Set each plugin tick.
static HUD_VALUES: [AtomicF32; Hud::COUNT] = [const { AtomicF32::nan() }; Hud::COUNT];

/// `Dryverpunk_Hud` indices. The scripts have copies (`natives.reds`, `plugin_bridge.lua`); a
/// test checks them.
#[derive(Clone, Copy)]
pub enum Hud {
    /// The player is driving (0/1).
    Driving,
    /// The gear: the one the manual gearbox's shifter selects (not what's engaged: the clutch in
    /// or a stall engage neutral), else the game's (−1 neutral, 0 reverse, 1.. forward).
    Gear,
    /// The manual gearbox is on (0/1).
    Manual,
    /// The engine is stalled (0/1).
    Stalled,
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
    /// The vibration cue playing ([`Cue`](dryverpunk_core::ffb::Cue); 0 none).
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
    /// The PRND automatic's position (`gearbox::Prnd::code`: 0 P, 1 R, 2 N, 3 D); −1 when it
    /// isn't on. Not NaN: the HUD script's NaN test (`Dryverpunk_Known`) let NaN through, and the
    /// gear showed empty.
    Prnd,
    /// Cruise control's set speed, km/h; 0 while off.
    Cruise,
}

impl Hud {
    /// How many values there are: the last variant's index + 1. A value past it has no slot in
    /// `HUD_VALUES`, and setting it panics in the tick (`index_tables` checks the count).
    pub(super) const COUNT: usize = Hud::Cruise as usize + 1;

    pub fn set(self, value: f32) {
        HUD_VALUES[self as usize].store(value);
    }

    pub fn get(self) -> f32 {
        HUD_VALUES[self as usize].load()
    }
}

/// `Dryverpunk_Hud(index: Int32) -> Float`: one HUD value ([`Hud`]), NaN if out of range.
pub fn hud_value(index: i32) -> f32 {
    usize::try_from(index)
        .ok()
        .and_then(|i| HUD_VALUES.get(i))
        .map_or(f32::NAN, AtomicF32::load)
}

/// Whether the game's autodrive is on (`UI_AutodriveData.AutoDriveEnabled`).
static AUTODRIVE: Reported<bool> = Reported::new();
/// The flat tires (bit 0 front left, 1 front right, 2 rear right, 3 rear left: the physics
/// wheel order).
static FLAT_TIRES: Reported<u8> = Reported::new();

/// `Dryverpunk_SetAutodrive(on: Bool)`, called by the HUD script each frame.
pub fn set_autodrive(on: bool) {
    AUTODRIVE.set(on);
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
