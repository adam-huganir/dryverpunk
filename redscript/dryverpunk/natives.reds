// The plugin's global natives the redscript calls (crates/plugin/src/natives/), the Dryverpunk_Hud
// indices, and a script method the HUD needs from the game.

native func Dryverpunk_Hud(index: Int32) -> Float;
// Tells the plugin whether the game's autodrive is driving (it turns the rim to follow the tires).
native func Dryverpunk_SetAutodrive(on: Bool) -> Void;
// Tells the plugin that autodrive begins to brake the car to a stop.
native func Dryverpunk_AutodriveStops() -> Void;
// Tells the plugin which tires are flat (bit 0 front left, 1 front right, 2 rear right, 3 rear
// left), for the steering pull.
native func Dryverpunk_SetFlatTires(mask: Int32) -> Void;
// Car-attached 3D VR dash HUD bridge (forwards to CyberpunkVR Port's VRSpawn* / VRAttachToSlot /
// VRMenuSurfaceReady when VR stereo is active; no-ops cleanly without VR Port).
native func Dryverpunk_VrDashSpawn(pos: Vector4, rot: Quaternion) -> EntityID;
native func Dryverpunk_VrDashEntity(id: EntityID) -> ref<Entity>;
native func Dryverpunk_VrDashAttach(entity: ref<IScriptable>, parent: ref<IScriptable>, slot: CName) -> Bool;
native func Dryverpunk_VrDashDespawn(entity: ref<IScriptable>, id: EntityID) -> Void;
native func Dryverpunk_VrDashCleanupAll() -> Void;
native func Dryverpunk_VrDashSurfaceReady(component: ref<IComponent>, root: ref<inkWidget>) -> Bool;
// The vehicle's dash HUD mount (crates/plugin/data/vr-dash-mounts.txt; bike: a motorcycle, which has its
// own fallback): (right, up, forward) in meters from its steering_wheel slot with the panel's size
// (a multiple of the quad) in W, and fixed (yaw, pitch) in degrees, NaN where the tilt is
// automatic.
native func Dryverpunk_VrDashMount(record: TweakDBID, bike: Bool) -> Vector4;
native func Dryverpunk_VrDashTilt(record: TweakDBID, bike: Bool) -> Vector4;
// The debug build's mount editor readout for the panel; empty while it's off and in release.
native func Dryverpunk_VrDashEditText() -> String;
native func Dryverpunk_VrDashWorldRot(vehRight: Vector4, vehUp: Vector4, vehFwd: Vector4, offsets: Vector4, tilt: Vector4) -> Quaternion;
native func Dryverpunk_VrDashLocalPos(parentPos: Vector4, parentRot: Quaternion, worldPos: Vector4) -> Vector4;
native func Dryverpunk_VrDashLocalRot(parentRot: Quaternion, worldRot: Quaternion) -> Quaternion;

// Dryverpunk_Hud indices (crates/plugin/src/natives/hud.rs `Hud`). A plugin test checks this enum
// against it.
enum DryverpunkHudValue {
    Driving = 0,
    Gear = 1,
    Manual = 2,
    Engine = 3,
    RpmFraction = 4,
    RimDeg = 5,
    RotationDeg = 6,
    SteerRangeDeg = 7,
    RoadWheelDeg = 8,
    FullLockDeg = 9,
    Throttle = 10,
    Brake = 11,
    Clutch = 12,
    Widgets = 13,
    Scale = 14,
    Bike = 15,
    // 16 handbrake (also the HUD's parked light), 17 lever, 18 and 19 paddles (CSV only).
    Handbrake = 16,
    Lever = 17,
    UpshiftPaddle = 18,
    DownshiftPaddle = 19,
    RumbleLeft = 20,
    RumbleRight = 21,
    Rpm = 22,
    Cue = 23,
    Autodrive = 24,
    FollowDeg = 25,
    FlatTires = 26,
    VrDash = 27,
    VrDashRight = 28,
    VrDashUp = 29,
    VrDashForward = 30,
    Prnd = 31,
    Refused = 32,
    StrictClutch = 33,
    Cruise = 34,
}

public func Dryverpunk_Hud_Get(index: DryverpunkHudValue) -> Float {
    return Dryverpunk_Hud(EnumInt(index));
}

// NaN is the plugin's "unknown".
public func Dryverpunk_Known(v: Float) -> Bool { return v == v; }

// The vehicle's damage stage (VehicleComponent.damageLevel; the CET telemetry's "damage level").
@addMethod(VehicleComponent)
public func Dryverpunk_DamageLevel() -> Int32 {
    return this.m_damageLevel;
}
