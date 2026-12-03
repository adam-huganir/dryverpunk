//! Dryverpunk RED4ext plugin. Each tick of the game's `Running` state (game thread):
//!
//! - reads the wheel (opened with the game's window, mapped by its profile and the settings)
//!   and the player car's state (`vehicle_input.rs`);
//! - feeds the wheel and pedals to the game in one of three modes, chosen in the settings
//!   (`settings.rs`, the Mod Settings page): off, XInput (Xbox controller 0, `xinput.rs`) or direct (written
//!   into the player vehicle's driving inputs, `vehicle_input.rs`; the default);
//! - computes force feedback (`ffb.rs`: safety gate, aligning torque, base effects, slip
//!   vibration, impacts) and sends it to the wheel;
//! - optionally drives a manual gearbox from the H-shifter or the paddles (`gearbox.rs`);
//! - passes the wheel's buttons and D-pad, and an external handbrake lever (`handbrake.rs`),
//!   to the game as Xbox pad buttons (`pad_buttons.rs`, through `xinput.rs`);
//! - records memory scans and holds or watches test values (`memscan.rs`);
//! - reads the car's per-wheel physics from memory for the CSV (`wheel_phys.rs`);
//! - publishes a status text and values for the CET mod through global native functions
//!   (`Dryverpunk_*`).
//!
//! Keys (with the game focused): F6 recording, the CSV and the memory scan together (counted
//! here, toggled by CET), Pause FFB kill switch. Every effect is released when `Running`
//! exits or the plugin unloads.

mod device;
mod ffb;
mod gearbox;
mod handbrake;
mod memscan;
mod pad_buttons;
mod pedals;
mod rev_lights;
mod settings;
mod triage;
mod vehicle_input;
mod vr;
mod wheel_phys;
mod xinput;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use dryverpunk_core::profile::{self, WheelProfile};
use dryverpunk_core::wheel::{AXIS_MAX, Gear, State};
use red4ext_rs::log::{error, info, warn};
use red4ext_rs::types::{CName, EntityId, IScriptable, RedString, Ref};
use red4ext_rs::{
    Exportable, GameApp, GlobalExport, Plugin, PluginOps, SdkEnv, SemVer, StateHandlerResult,
    StateListener, StateType, U16CStr, export_plugin_symbols, exports, global, wcstr,
};
use red4ext_rs_bindings::{Entity, IComponent, InkWidget};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VIRTUAL_KEY, VK_F6, VK_PAUSE};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowThreadProcessId,
    IsWindowVisible,
};
use windows::core::BOOL;

const REPORT_EVERY: Duration = Duration::from_secs(1);
const RETRY_OPEN_EVERY: Duration = Duration::from_secs(5);

/// The build's version, set by `build.rs`: `0.2.0` for a tagged release, `0.2.0+g1a2b3c4`
/// (`.dirty` with local changes) otherwise. Also in the DLL's file properties.
pub const BUILD_VERSION: &str = env!("DRYVERPUNK_VERSION");

/// Parses a decimal Cargo version component at compile time.
const fn parse_version_part(s: &str) -> u32 {
    let bytes = s.as_bytes();
    let mut n = 0u32;
    let mut i = 0;
    while i < bytes.len() {
        n = n * 10 + (bytes[i] - b'0') as u32;
        i += 1;
    }
    n
}

/// The SDK's prerelease type for Cargo's prerelease part (`CARGO_PKG_VERSION_PRE`, such as
/// "alpha.0"): 0 none, 1 alpha, 2 beta, 3 rc; anything else counts as alpha.
const fn prerelease_type(pre: &str) -> u32 {
    let b = pre.as_bytes();
    if b.is_empty() {
        0
    } else if b.len() >= 4 && b[0] == b'b' && b[1] == b'e' && b[2] == b't' && b[3] == b'a' {
        2
    } else if b.len() >= 2 && b[0] == b'r' && b[1] == b'c' {
        3
    } else {
        1
    }
}

/// The number after the last dot of the prerelease part ("alpha.0" -> 0), or 0.
const fn prerelease_number(pre: &str) -> u32 {
    let b = pre.as_bytes();
    let mut i = b.len();
    while i > 0 && b[i - 1].is_ascii_digit() {
        i -= 1;
    }
    let mut n = 0u32;
    while i < b.len() {
        n = n * 10 + (b[i] - b'0') as u32;
        i += 1;
    }
    n
}

pub struct Dryverpunk;

impl Plugin for Dryverpunk {
    const NAME: &'static U16CStr = wcstr!("Dryverpunk");
    const AUTHOR: &'static U16CStr = wcstr!("Dryverpunk");
    // From the workspace version in Cargo.toml; RED4ext logs it at load.
    const VERSION: SemVer = SemVer::exact(
        parse_version_part(env!("CARGO_PKG_VERSION_MAJOR")) as u8,
        parse_version_part(env!("CARGO_PKG_VERSION_MINOR")) as u16,
        parse_version_part(env!("CARGO_PKG_VERSION_PATCH")),
        prerelease_type(env!("CARGO_PKG_VERSION_PRE")),
        prerelease_number(env!("CARGO_PKG_VERSION_PRE")),
    );

    fn exports() -> impl Exportable {
        exports![
            GlobalExport(global!(c"Dryverpunk_Version", version)),
            GlobalExport(global!(c"Dryverpunk_Status", status)),
            GlobalExport(global!(c"Dryverpunk_Steer", steer)),
            GlobalExport(global!(c"Dryverpunk_Pedal", pedal)),
            GlobalExport(global!(c"Dryverpunk_Ffb", ffb_value)),
            GlobalExport(global!(c"Dryverpunk_RecordPresses", record_presses)),
            GlobalExport(global!(c"Dryverpunk_InputMode", get_input_mode)),
            GlobalExport(global!(c"Dryverpunk_Setting", setting)),
            GlobalExport(global!(
                c"Dryverpunk_SetNativeSettings",
                set_native_settings
            )),
            GlobalExport(global!(c"Dryverpunk_Wheel", wheel_text)),
            GlobalExport(global!(c"Dryverpunk_WheelRotation", wheel_rotation)),
            GlobalExport(global!(c"Dryverpunk_SetInMenu", set_in_menu)),
            GlobalExport(global!(c"Dryverpunk_SetMaxWheelTurn", set_max_wheel_turn)),
            GlobalExport(global!(c"Dryverpunk_SetAutodrive", set_autodrive)),
            GlobalExport(global!(c"Dryverpunk_SetFlatTires", set_flat_tires)),
            GlobalExport(global!(c"Dryverpunk_SetRefs", set_refs)),
            GlobalExport(global!(c"Dryverpunk_SetRpmRange", set_rpm_range)),
            GlobalExport(global!(c"Dryverpunk_SetManualGearbox", set_manual_gearbox)),
            GlobalExport(global!(c"Dryverpunk_SetGearMinSpeeds", set_gear_min_speeds)),
            GlobalExport(global!(c"Dryverpunk_SetGearMaxRpms", set_gear_max_rpms)),
            GlobalExport(global!(c"Dryverpunk_SetGearMaxSpeeds", set_gear_max_speeds)),
            GlobalExport(global!(c"Dryverpunk_SetGearCount", set_gear_count)),
            GlobalExport(global!(c"Dryverpunk_MemscanToggle", memscan_toggle)),
            GlobalExport(global!(c"Dryverpunk_MemscanSet", memscan_set)),
            GlobalExport(global!(c"Dryverpunk_MemscanPoke", memscan_poke)),
            GlobalExport(global!(c"Dryverpunk_MemscanStatus", memscan_status)),
            GlobalExport(global!(c"Dryverpunk_MemscanPokeText", memscan_poke_text)),
            GlobalExport(global!(c"Dryverpunk_PhysNames", phys_names)),
            GlobalExport(global!(c"Dryverpunk_Phys", phys_value)),
            GlobalExport(global!(c"Dryverpunk_PhysSurface", phys_surface)),
            GlobalExport(global!(c"Dryverpunk_Hud", hud_value)),
            GlobalExport(global!(c"Dryverpunk_VrActive", vr_active)),
            GlobalExport(global!(c"Dryverpunk_VrDashSpawn", vr_dash_spawn)),
            GlobalExport(global!(c"Dryverpunk_VrDashEntity", vr_dash_entity)),
            GlobalExport(global!(c"Dryverpunk_VrDashAttach", vr_dash_attach)),
            GlobalExport(global!(c"Dryverpunk_VrDashDespawn", vr_dash_despawn)),
            GlobalExport(global!(c"Dryverpunk_VrDashCleanupAll", vr_dash_cleanup_all)),
            GlobalExport(global!(
                c"Dryverpunk_VrDashSurfaceReady",
                vr_dash_surface_ready
            )),
            GlobalExport(global!(c"Dryverpunk_VrDashWorldRot", vr_dash_world_rot)),
            GlobalExport(global!(c"Dryverpunk_VrDashLocalPos", vr_dash_local_pos)),
            GlobalExport(global!(c"Dryverpunk_VrDashLocalRot", vr_dash_local_rot)),
        ]
    }

    fn on_load(env: &SdkEnv) {
        info!(env, "loaded (version {BUILD_VERSION})");
        set_status("loaded; waiting for the game loop".into());
        xinput::install(env);
        vehicle_input::install(env);
        let listener = StateListener::default()
            .with_on_update(on_running_update)
            .with_on_exit(on_running_exit);
        if !env.add_listener(StateType::Running, listener) {
            error!(env, "could not register the Running state listener");
        }
    }

    fn on_unload(env: &SdkEnv) {
        release();
        info!(env, "unloaded");
    }
}

export_plugin_symbols!(Dryverpunk);

/// The overlay text, written every tick by the game loop and read by CET. It has its own
/// lock so a CET call never waits on (or re-enters) the game-loop state in `PROBE`.
static STATUS: Mutex<String> = Mutex::new(String::new());

fn set_status(text: String) {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = text;
}

/// `Dryverpunk_Version() -> String`: the build version, checked by the CET mod against its own.
fn version() -> String {
    BUILD_VERSION.to_string()
}

/// `Dryverpunk_Status() -> String`, called from the CET overlay.
fn status() -> String {
    STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Whether CyberpunkVR Port stereo is currently active (`Dryverpunk_VrActive`).
static VR_ACTIVE: AtomicBool = AtomicBool::new(false);

/// `Dryverpunk_VrActive() -> Bool`: true while CyberpunkVR Port stereo is active.
fn vr_active() -> bool {
    VR_ACTIVE.load(Ordering::Relaxed)
}

/// `Dryverpunk_VrDashSpawn(pos: Vector4, rot: Quaternion) -> EntityID`: spawns a car-attached
/// 3D VR dash HUD surface (`vrport\ui\vr_menu.ent`) through CyberpunkVR Port.
fn vr_dash_spawn(pos: vehicle_input::Vector4, rot: vr::Quaternion) -> EntityId {
    if !VR_ACTIVE.load(Ordering::Relaxed) {
        return EntityId::default();
    }
    let id = vr::dash_spawn(pos, rot);
    if id.is_defined() {
        info!(Dryverpunk::env(), "VR dash HUD spawned (id={id})");
    }
    id
}

/// `Dryverpunk_VrDashEntity(id: EntityID) -> ref<Entity>`: resolves the spawned VR dash entity.
fn vr_dash_entity(id: EntityId) -> Ref<Entity> {
    vr::dash_entity(id)
}

/// `Dryverpunk_VrDashAttach(entity: ref<IScriptable>, parent: ref<IScriptable>, slot: CName) -> Bool`:
/// attaches the VR dash entity directly to a vehicle slot/component in the engine's transform graph.
fn vr_dash_attach(entity: Ref<IScriptable>, parent: Ref<IScriptable>, slot: CName) -> bool {
    let ok = vr::dash_attach(entity, parent, slot);
    if ok {
        info!(Dryverpunk::env(), "VR dash HUD attached to vehicle slot");
    }
    ok
}

/// `Dryverpunk_VrDashDespawn(entity: ref<IScriptable>, id: EntityID)`: detaches and deletes the VR dash entity.
fn vr_dash_despawn(entity: Ref<IScriptable>, id: EntityId) {
    if !entity.is_null() || id.is_defined() {
        vr::dash_despawn(entity, id);
        info!(Dryverpunk::env(), "VR dash HUD despawned");
    }
}

/// `Dryverpunk_VrDashCleanupAll()`: deletes any lingering `DryverpunkHud`-tagged VR dash entities.
fn vr_dash_cleanup_all() {
    vr::dash_cleanup_all();
}

/// `Dryverpunk_VrDashSurfaceReady(component: ref<IComponent>, root: ref<inkWidget>) -> Bool`:
/// true once CyberpunkVR Port's `MenuSurface` has finished the first GPU ink paint.
fn vr_dash_surface_ready(component: Ref<IComponent>, root: Ref<InkWidget>) -> bool {
    vr::dash_surface_ready(component, root)
}

/// `Dryverpunk_VrDashWorldRot(vehRight, vehUp, vehFwd, offsets) -> Quaternion`: computes the
/// world orientation of the 3D dash quad angled toward the driver's seat.
fn vr_dash_world_rot(
    veh_right: vehicle_input::Vector4,
    veh_up: vehicle_input::Vector4,
    veh_fwd: vehicle_input::Vector4,
    offsets: vehicle_input::Vector4,
) -> vr::Quaternion {
    vr::dash_world_rot(veh_right, veh_up, veh_fwd, offsets)
}

/// `Dryverpunk_VrDashLocalPos(parentPos, parentRot, worldPos) -> Vector4`: transforms a world
/// position into the parent slot's local space.
fn vr_dash_local_pos(
    parent_pos: vehicle_input::Vector4,
    parent_rot: vr::Quaternion,
    world_pos: vehicle_input::Vector4,
) -> vehicle_input::Vector4 {
    vr::local_pos(parent_pos, parent_rot, world_pos)
}

/// `Dryverpunk_VrDashLocalRot(parentRot, worldRot) -> Quaternion`: transforms a world
/// orientation into the parent slot's local space.
fn vr_dash_local_rot(parent_rot: vr::Quaternion, world_rot: vr::Quaternion) -> vr::Quaternion {
    vr::local_rot(parent_rot, world_rot)
}

/// The wheel position (-1 left .. 1 right) as f32 bits, NaN without a wheel. Read by the
/// CET mod so recordings line up wheel input with vehicle response.
static STEER: AtomicU32 = AtomicU32::new(NO_STEER);
const NO_STEER: u32 = 0x7FC0_0000; // f32::NAN

fn set_steer(value: f32) {
    STEER.store(value.to_bits(), Ordering::Relaxed);
}

/// F6 presses (with the game focused, debug tools on) since load. The CET mod polls this
/// counter and, when it grows, toggles CSV recording and sets the memory scan to match
/// (`Dryverpunk_MemscanSet`). CET can't give its own hotkeys default keys, so the plugin reads
/// the key instead.
static RECORD_PRESSES: AtomicI32 = AtomicI32::new(0);

/// `Dryverpunk_RecordPresses() -> Int32`: F6 presses so far.
fn record_presses() -> i32 {
    RECORD_PRESSES.load(Ordering::Relaxed)
}

/// How wheel input reaches the game (docs/tasks/04-xinput-steering-linearity.md).
#[derive(Clone, Copy, PartialEq, Eq)]
enum InputMode {
    /// No injection; keyboard/pad only.
    Off = 0,
    /// Option A: the G923 as Xbox controller 0.
    XInput = 1,
    /// Option B: write the player vehicle's driving inputs directly.
    Direct = 2,
}

impl InputMode {
    fn from_i32(v: i32) -> Self {
        match v {
            1 => InputMode::XInput,
            2 => InputMode::Direct,
            _ => InputMode::Off,
        }
    }

    fn name(self) -> &'static str {
        match self {
            InputMode::Off => "off",
            InputMode::XInput => "xinput",
            InputMode::Direct => "direct",
        }
    }
}

/// `Dryverpunk_InputMode() -> Int32`: 0 off, 1 XInput, 2 direct (setting `input.mode`).
fn get_input_mode() -> i32 {
    settings::get().input_mode
}

/// `Dryverpunk_Setting(key: String) -> String`: one setting's current value as text (`1`/`0`
/// for a bool), or "" for an unknown key. The CET mod reads `debug.enabled` and
/// `gearbox.manual` with it.
fn setting(key: RedString) -> RedString {
    RedString::from(
        settings::value(&key.to_string())
            .unwrap_or_default()
            .as_str(),
    )
}

/// The last set the Mod Settings page sent, so a set that differs is logged.
static NATIVE_SETTINGS: Mutex<String> = Mutex::new(String::new());

/// `Dryverpunk_SetNativeSettings(text: String) -> String`: every setting as `key=value`
/// lines from the Mod Settings page (redscript/dryverpunk/settings.reds), when it starts,
/// again once a save loads (the saved values are surely in place by then), and after each
/// change. Returns the errors, or "".
fn set_native_settings(text: RedString) -> RedString {
    let text = text.to_string();
    let errors = settings::apply(&text);
    let mut last = NATIVE_SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    if *last != text {
        // What arrived, to check the page's saved values reached the plugin.
        info!(
            Dryverpunk::env(),
            "settings from the Mod Settings page: {}",
            text.lines().collect::<Vec<_>>().join(" ")
        );
        *last = text;
    }
    if !errors.is_empty() {
        warn!(Dryverpunk::env(), "Mod Settings page: {errors}");
    }
    RedString::from(errors.as_str())
}

/// The wheel in use and its resolved mapping, as text for the CET window, and its
/// rotation (degrees lock to lock, f32 bits), written every tick.
static WHEEL_TEXT: Mutex<String> = Mutex::new(String::new());
static WHEEL_ROTATION: AtomicU32 = AtomicU32::new(0x4461_0000); // 900.0

/// `Dryverpunk_Wheel() -> String`: device, profile and mapping in use.
fn wheel_text() -> RedString {
    RedString::from(
        WHEEL_TEXT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_str(),
    )
}

/// `Dryverpunk_WheelRotation() -> Float`: the wheel's rotation, degrees lock to lock.
fn wheel_rotation() -> f32 {
    f32::from_bits(WHEEL_ROTATION.load(Ordering::Relaxed))
}

/// The `UI_System` blackboard's `IsInMenu` (map, inventory, progress and the other hub
/// menus), pushed by CET every frame because script blackboards are awkward to read from
/// here, with when it was pushed.
static IN_MENU: Mutex<Option<(bool, Instant)>> = Mutex::new(None);
/// Time dilation below this (radial menu, scanner, slow-mo) closes the FFB gate.
const SLOWED_TIME: f32 = 0.95;
/// A pushed menu flag older than this is ignored (CET not running or not updating).
const IN_MENU_STALE: Duration = Duration::from_millis(500);

/// `Dryverpunk_SetInMenu(inMenu: Bool)`, called by the CET mod every frame.
fn set_in_menu(in_menu: bool) {
    *IN_MENU.lock().unwrap_or_else(|e| e.into_inner()) = Some((in_menu, Instant::now()));
}

/// The last pushed menu flag, or `None` if CET hasn't pushed one recently.
fn in_menu() -> Option<bool> {
    let pushed = *IN_MENU.lock().unwrap_or_else(|e| e.into_inner());
    pushed
        .filter(|(_, at)| at.elapsed() < IN_MENU_STALE)
        .map(|(value, _)| value)
}

/// Direct-mode steering: ±`range` of wheel (`Mapping::steer_range`) is full lock, with the
/// response curve `scaled^(1/curve)` (setting `steer.curve`, default 1.0 since
/// `startup_tweaks.lua` disables `useAlternativeTurnUpdate`'s squared-input branch). Past
/// [`CENTER_EPSILON`], the magnitude is rescaled from `0..1` so `curve > 1` never jumps
/// discontinuously off center, and the output starts at `CENTER_EPSILON`: below that the
/// detour (`vehicle_input`) would leave the game's own steering in place, widening the
/// center band.
fn direct_steer(wheel: f32, range: f32, curve: f32) -> f32 {
    let s = (wheel / range).clamp(-1.0, 1.0);
    let mag = s.abs();
    if mag <= CENTER_EPSILON {
        0.0
    } else {
        let scaled = (mag - CENTER_EPSILON) / (1.0 - CENTER_EPSILON);
        s.signum() * (CENTER_EPSILON + (1.0 - CENTER_EPSILON) * scaled.powf(1.0 / curve))
    }
}

/// Direct-mode `TurnX` for the current tick: when VR cabin-lock matching is active on a car,
/// inverts CyberpunkVR Port's cabin wheel cubic (`112.375*n + 50.125*n^3`) for a smooth 1:1
/// physical-to-cabin match with no center step jump; otherwise uses [`direct_steer`].
fn direct_steer_command(
    wheel: f32,
    range: f32,
    s: &settings::Settings,
    vr_stereo_active: bool,
    bike: bool,
) -> f32 {
    if vr_cabin_lock_active(s, vr_stereo_active, bike) {
        let deg = (wheel / range).clamp(-1.0, 1.0) * vr::VR_CABIN_HALF_LOCK_DEG;
        vr::cabin_input_for_angle(deg)
    } else {
        direct_steer(wheel, range, s.steer_curve)
    }
}

/// `Dryverpunk_Steer() -> Float`, called from the CET mod (telemetry.lua).
fn steer() -> f32 {
    f32::from_bits(STEER.load(Ordering::Relaxed))
}

/// Pedals as 0 (released) .. 1 (pressed), f32 bits: throttle, brake, clutch. NaN without a
/// wheel. Read by the CET export telemetry window.
static PEDALS: [AtomicU32; 3] = [const { AtomicU32::new(NO_STEER) }; 3];

fn set_pedals(values: [f32; 3]) {
    for (slot, value) in PEDALS.iter().zip(values) {
        slot.store(value.to_bits(), Ordering::Relaxed);
    }
}

/// `Dryverpunk_Pedal(index: Int32) -> Float`: 0 throttle, 1 brake, 2 clutch.
fn pedal(index: i32) -> f32 {
    usize::try_from(index)
        .ok()
        .and_then(|i| PEDALS.get(i))
        .map_or(f32::NAN, |p| f32::from_bits(p.load(Ordering::Relaxed)))
}

/// Memory scan (memscan.rs) requests from CET, handled on the next plugin tick: a toggle, a
/// wanted state (-1 none, 0 stopped, 1 recording), and parsed poke commands.
static MEMSCAN_TOGGLE: AtomicBool = AtomicBool::new(false);
static MEMSCAN_SET: AtomicI32 = AtomicI32::new(-1);
static MEMSCAN_POKE: Mutex<Vec<memscan::PokeCommand>> = Mutex::new(Vec::new());
/// The memscan status line, and the current pokes as pasteable text, for CET.
static MEMSCAN_STATUS: Mutex<String> = Mutex::new(String::new());
static MEMSCAN_POKE_TEXT: Mutex<String> = Mutex::new(String::new());
/// Reference values only CET reads (the blackboard gear and RPM), f32 bits.
static REF_GEAR: AtomicU32 = AtomicU32::new(0x7FC0_0000);
static REF_RPM: AtomicU32 = AtomicU32::new(0x7FC0_0000);

/// Manual gearbox (gearbox.rs) switch, set by the CET mod once it has blocked the game's
/// automatic for the `gearbox.manual` setting, and the current car's forward gear count (0 = unknown), pushed each tick.
static MANUAL_GEARBOX: AtomicBool = AtomicBool::new(false);
static GEAR_COUNT: AtomicI32 = AtomicI32::new(0);

/// `Dryverpunk_SetManualGearbox(on: Bool)`.
fn set_manual_gearbox(on: bool) {
    MANUAL_GEARBOX.store(on, Ordering::Relaxed);
}

/// `Dryverpunk_SetGearCount(forwardGears: Int32)`, from the car's TweakDB gear table.
fn set_gear_count(forward_gears: i32) {
    GEAR_COUNT.store(forward_gears, Ordering::Relaxed);
}

/// Each forward gear's minimum speed, m/s, 1st first (the stall check, gearbox.rs).
static GEAR_MIN_SPEEDS: Mutex<Vec<f32>> = Mutex::new(Vec::new());

/// `Dryverpunk_SetGearMinSpeeds(speeds: String)`: semicolon-separated, 1st first, from the car's
/// TweakDB gear table (`minSpeed`); pushed each tick.
fn set_gear_min_speeds(speeds: RedString) {
    *GEAR_MIN_SPEEDS.lock().unwrap_or_else(|e| e.into_inner()) =
        parse_gear_values(&speeds.to_string());
}

/// Each forward gear's max speed, m/s, 1st first (TweakDB `maxSpeed`; NaN if unknown): with
/// the min speeds, the band each gear fits for the H-shifter's high gears
/// (`gearbox::HighGears`).
static GEAR_MAX_SPEEDS: Mutex<Vec<f32>> = Mutex::new(Vec::new());

/// `Dryverpunk_SetGearMaxSpeeds(speeds: String)`: semicolon-separated, 1st first, from the
/// car's TweakDB gear table (`maxSpeed`); pushed each tick.
fn set_gear_max_speeds(speeds: RedString) {
    *GEAR_MAX_SPEEDS.lock().unwrap_or_else(|e| e.into_inner()) =
        parse_gear_values(&speeds.to_string());
}

/// Each forward gear's max engine RPM, 1st first (TweakDB `maxEngineRPM`; NaN if unknown):
/// the rev lights' shift point per gear.
static GEAR_MAX_RPMS: Mutex<Vec<f32>> = Mutex::new(Vec::new());

/// `Dryverpunk_SetGearMaxRpms(rpms: String)`: semicolon-separated, 1st first, from the car's
/// TweakDB gear table (`maxEngineRPM`); pushed each tick.
fn set_gear_max_rpms(rpms: RedString) {
    *GEAR_MAX_RPMS.lock().unwrap_or_else(|e| e.into_inner()) = parse_gear_values(&rpms.to_string());
}

/// Per-gear values from `Dryverpunk_SetGearMinSpeeds` and `Dryverpunk_SetGearMaxRpms`. Every
/// entry keeps its slot (an empty or unparsable one is NaN: unknown for that gear, so a min
/// speed never stalls), so a gap can't shift later gears down; `;` separates, so a decimal
/// comma (`1,400`, from a locale) reads as a decimal point.
fn parse_gear_values(text: &str) -> Vec<f32> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    text.split(';')
        .map(|s| s.trim().replace(',', ".").parse().unwrap_or(f32::NAN))
        .collect()
}

/// When CET last sent the refs. CET stops sending out of a car or when its telemetry read
/// fails, and nothing resets the values, so the FFB treats refs older than
/// [`REFS_MAX_AGE`] as unknown (a frozen RPM would play the limiter shudder forever).
static REFS_AT: Mutex<Option<Instant>> = Mutex::new(None);
const REFS_MAX_AGE: Duration = Duration::from_millis(500);

/// `Dryverpunk_SetRefs(gear: Int32, rpm: Float)`, called by the CET mod each tick.
fn set_refs(gear: i32, rpm: f32) {
    REF_GEAR.store((gear as f32).to_bits(), Ordering::Relaxed);
    REF_RPM.store(rpm.to_bits(), Ordering::Relaxed);
    *REFS_AT.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
}

/// The blackboard gear and RPM, if CET sent them within [`REFS_MAX_AGE`].
fn fresh_refs() -> Option<(f32, f32)> {
    let at = *REFS_AT.lock().unwrap_or_else(|e| e.into_inner());
    at.filter(|t| t.elapsed() <= REFS_MAX_AGE).map(|_| {
        let load = |a: &AtomicU32| f32::from_bits(a.load(Ordering::Relaxed));
        (load(&REF_GEAR), load(&REF_RPM))
    })
}

/// The car's idle and max RPM from its TweakDB engine data (`vehEngineData` `minRPM` and
/// `maxRPM`, names unconfirmed), f32 bits; NaN until CET sends them.
static RPM_IDLE: AtomicU32 = AtomicU32::new(0x7FC0_0000);
static RPM_MAX: AtomicU32 = AtomicU32::new(0x7FC0_0000);
/// Fallbacks when the range is missing or not sensible: idle as measured (task 5), max the
/// limiter seen in transmission test 1 (task 9).
const RPM_IDLE_DEFAULT: f32 = 800.0;
const RPM_MAX_DEFAULT: f32 = 9000.0;

/// `Dryverpunk_SetRpmRange(idle: Float, max: Float)`, called by the CET mod each tick.
fn set_rpm_range(idle: f32, max: f32) {
    RPM_IDLE.store(idle.to_bits(), Ordering::Relaxed);
    RPM_MAX.store(max.to_bits(), Ordering::Relaxed);
}

/// RPM as a fraction of idle..the gear's shift point, 0..1 (rev lights): the shift point is
/// the gear's max engine RPM (`gear_max`, TweakDB `maxEngineRPM`) when the engine's range is
/// known and the value lies above idle, capped at the engine's max; otherwise the engine's max.
fn shift_fraction(rpm: f32, idle: f32, max: f32, gear_max: Option<f32>) -> Option<f32> {
    let range_known = idle.is_finite() && max.is_finite() && idle >= 0.0 && max > idle;
    let shift = gear_max
        .filter(|g| range_known && g.is_finite() && *g > idle)
        .map_or(max, |g| g.min(max));
    rpm_fraction(rpm, idle, shift)
}

/// RPM as a fraction of idle..max, 0..1 (engine buzz, ffb.rs); `None` when the RPM is
/// unknown or 0 (engine off). A missing or inverted range uses the defaults.
fn rpm_fraction(rpm: f32, idle: f32, max: f32) -> Option<f32> {
    if !rpm.is_finite() || rpm <= 0.0 {
        return None;
    }
    let (idle, max) = if idle.is_finite() && max.is_finite() && idle >= 0.0 && max > idle {
        (idle, max)
    } else {
        (RPM_IDLE_DEFAULT, RPM_MAX_DEFAULT)
    };
    Some(((rpm - idle) / (max - idle)).clamp(0.0, 1.0))
}

/// `Dryverpunk_MemscanToggle()`: start or stop a memory scan recording (next tick).
fn memscan_toggle() {
    MEMSCAN_TOGGLE.store(true, Ordering::Relaxed);
}

/// `Dryverpunk_MemscanSet(on: Bool)`: start or stop a memory scan recording (next tick) unless
/// it's already in that state. F6 uses it to keep the scan in step with the CSV.
fn memscan_set(on: bool) {
    MEMSCAN_SET.store(i32::from(on), Ordering::Relaxed);
}

/// `Dryverpunk_MemscanPoke(text: String) -> String`: pasted poke lines, `path;kind[;value]`
/// (memscan::parse_pokes), for example "0xbc8 0x1c4;i32;1". A line with a value holds it,
/// one without watches it, `clear` drops all; the same path replaces. Returns an error text
/// (nothing applied), or "" when accepted.
fn memscan_poke(text: RedString) -> RedString {
    match memscan::parse_pokes(&text.to_string()) {
        Ok(commands) => {
            MEMSCAN_POKE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .extend(commands);
            RedString::from("")
        }
        Err(e) => RedString::from(e.as_str()),
    }
}

/// `Dryverpunk_MemscanPokeText() -> String`: the current pokes as pasteable lines.
fn memscan_poke_text() -> RedString {
    RedString::from(
        MEMSCAN_POKE_TEXT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_str(),
    )
}

/// `Dryverpunk_PhysNames() -> String`: the CSV column names of the physics readout
/// (wheel_phys.rs), comma-separated, in `Dryverpunk_Phys` index order.
fn phys_names() -> RedString {
    RedString::from(wheel_phys::names().as_str())
}

/// `Dryverpunk_Phys(index: Int32) -> Float`: one physics readout value (NaN if unreadable).
fn phys_value(index: i32) -> f32 {
    usize::try_from(index).map_or(f32::NAN, wheel_phys::value)
}

/// `Dryverpunk_PhysSurface(wheel: Int32) -> String`: the surface under a wheel (its
/// physics material name), or "" when unknown.
fn phys_surface(wheel: i32) -> RedString {
    let name = usize::try_from(wheel).map_or_else(|_| String::new(), wheel_phys::surface_name);
    RedString::from(name.as_str())
}

/// `Dryverpunk_MemscanStatus() -> String`.
fn memscan_status() -> RedString {
    RedString::from(
        MEMSCAN_STATUS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_str(),
    )
}

/// The player car's full-lock road-wheel angle (`maxWheelTurnDeg`, degrees), pushed by the
/// CET mod, which reads it from TweakDB; NaN until then. Turns the wheel position into the
/// road-wheel angle for aligning torque.
static MAX_WHEEL_TURN: AtomicU32 = AtomicU32::new(0x7FC0_0000); // f32 NaN

/// `Dryverpunk_SetMaxWheelTurn(degrees: Float)`, called by the CET mod while driving.
fn set_max_wheel_turn(degrees: f32) {
    MAX_WHEEL_TURN.store(degrees.to_bits(), Ordering::Relaxed);
}

fn max_wheel_turn() -> Option<f32> {
    let degrees = f32::from_bits(MAX_WHEEL_TURN.load(Ordering::Relaxed));
    (degrees.is_finite() && degrees > 0.0).then_some(degrees)
}

/// A value the HUD script (hud.reds) sends every frame, with when it last did; it reads as
/// absent once [`HUD_REPORT_MAX_AGE`] passes without one (the player detached), like the refs.
struct Reported<T>(Mutex<Option<(Instant, T)>>);
const HUD_REPORT_MAX_AGE: Duration = Duration::from_millis(500);

impl<T: Copy> Reported<T> {
    const fn new() -> Self {
        Reported(Mutex::new(None))
    }

    fn set(&self, value: T) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), value));
    }

    fn get(&self) -> Option<T> {
        let at = *self.0.lock().unwrap_or_else(|e| e.into_inner());
        at.filter(|(t, _)| t.elapsed() <= HUD_REPORT_MAX_AGE)
            .map(|(_, v)| v)
    }
}

/// Whether the game's autodrive is on (`UI_AutodriveData.AutoDriveEnabled`).
static AUTODRIVE: Reported<bool> = Reported::new();
/// The flat tires (bit 0 front left, 1 front right, 2 rear right, 3 rear left: the physics
/// wheel order).
static FLAT_TIRES: Reported<u8> = Reported::new();

/// `Dryverpunk_SetAutodrive(on: Bool)`, called by the HUD script each frame.
fn set_autodrive(on: bool) {
    AUTODRIVE.set(on);
}

/// `Dryverpunk_SetFlatTires(mask: Int32)`, called by the HUD script each frame.
fn set_flat_tires(mask: i32) {
    FLAT_TIRES.set((mask & 0xF) as u8);
}

fn flat_tires() -> u8 {
    FLAT_TIRES.get().unwrap_or(0)
}

/// The rim position (±1 over the half rotation) that matches the front tires' angle:
/// `road_wheel` rad (right positive) as a fraction `n` of the car's full lock `max_turn_deg`.
/// Normally `n` maps linearly to `steer_range` (the drive model's linear turn branch, without
/// the steering curve). With `cabin_lock` (`vr_cabin_lock_active`) direct steering sends the
/// inverse of VR Port's cabin cubic, so the rim goes where that cubic puts `n`:
/// `cabin_deg(n) / 162.5°` of `steer_range`.
fn follow_position(road_wheel: f32, max_turn_deg: f32, steer_range: f32, cabin_lock: bool) -> f32 {
    let n = (road_wheel.to_degrees() / max_turn_deg).clamp(-1.0, 1.0);
    let rim = if cabin_lock {
        (vr::VR_CABIN_LINEAR_DEG * n + vr::VR_CABIN_CUBIC_DEG * n * n * n)
            / vr::VR_CABIN_HALF_LOCK_DEG
    } else {
        n
    };
    rim * steer_range
}

/// The last FFB tick as f32 bits: requested, output, gate (0 open, else `ffb::Gate`), fade,
/// clipped (0/1), soft lock, spring, damper, friction, slip angle (deg), aligning, yaw rate
/// (deg/s), grip use, grip limit (g), rear slip (deg), rear slide, vibration, vibration Hz,
/// impact jolt, thump, in air (0/1), wheel slip, wheelspin, road, surface, engine buzz, shift
/// kick, rev limiter, the vibration cue playing (`ffb::Cue` number), high-speed centering,
/// high-speed damper, rim speed (deg/s).
/// Read by the CET mod for
/// the CSV and by the HUD (redscript).
static FFB_VALUES: [AtomicU32; 32] = [const { AtomicU32::new(0) }; 32];

fn set_ffb_values(out: &ffb::Output) {
    Hud::Cue.set(out.cue as i32 as f32);
    let values = [
        out.requested,
        out.force,
        out.gate as i32 as f32,
        out.fade,
        out.clipped as i32 as f32,
        out.soft_lock,
        out.spring,
        out.damper,
        out.friction,
        out.slip_angle,
        out.aligning,
        out.yaw_rate,
        out.grip_use,
        out.grip_limit,
        out.rear_slip,
        out.oversteer,
        out.vibration,
        out.vibration_hz,
        out.impact,
        out.thump,
        out.in_air as i32 as f32,
        out.wheel_slip,
        out.wheelspin,
        out.road,
        out.surface,
        out.engine,
        out.shift,
        out.limiter,
        out.cue as i32 as f32,
        out.centering,
        out.speed_damper,
        out.rim_speed,
    ];
    for (slot, value) in FFB_VALUES.iter().zip(values) {
        slot.store(value.to_bits(), Ordering::Relaxed);
    }
}

/// The HUD widgets' values (redscript, `redscript/dryverpunk/hud.reds`), f32 bits, by index
/// ([`Hud`]); NaN when unknown. Set each plugin tick.
static HUD_VALUES: [AtomicU32; Hud::COUNT] = [const { AtomicU32::new(0x7FC0_0000) }; Hud::COUNT];

/// `Dryverpunk_Hud` indices. Keep in step with `hud.reds`.
#[derive(Clone, Copy)]
enum Hud {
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
    // Not shown on the HUD; read by the CET mod for the telemetry CSV.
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
    /// The vibration cue playing ([`ffb::Cue`]; 0 none).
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
}

impl Hud {
    const COUNT: usize = Hud::VrDashForward as usize + 1;

    fn set(self, value: f32) {
        HUD_VALUES[self as usize].store(value.to_bits(), Ordering::Relaxed);
    }
}

/// `Dryverpunk_Hud(index: Int32) -> Float`: one HUD value ([`Hud`]), NaN if out of range.
fn hud_value(index: i32) -> f32 {
    usize::try_from(index)
        .ok()
        .and_then(|i| HUD_VALUES.get(i))
        .map_or(f32::NAN, |v| f32::from_bits(v.load(Ordering::Relaxed)))
}

/// `Dryverpunk_Ffb(index: Int32) -> Float`: 0 requested, 1 output, 2 gate, 3 fade, 4 clipped,
/// 5 soft lock, 6 spring, 7 damper, 8 friction, 9 slip angle, 10 aligning, 11 yaw rate,
/// 12 grip use, 13 grip limit, 14 rear slip, 15 rear slide, 16 vibration, 17 vibration Hz,
/// 18 impact, 19 thump, 20 in air, 21 wheel slip, 22 wheelspin, 23 road, 24 surface,
/// 25 engine buzz, 26 shift kick, 27 rev limiter, 28 the vibration cue playing (`ffb::Cue`),
/// 29 high-speed centering, 30 high-speed damper, 31 rim speed (deg/s).
fn ffb_value(index: i32) -> f32 {
    usize::try_from(index)
        .ok()
        .and_then(|i| FFB_VALUES.get(i))
        .map_or(f32::NAN, |v| f32::from_bits(v.load(Ordering::Relaxed)))
}

/// Plugin state, touched from the game's state callbacks.
struct Probe {
    window: Option<HWND>,
    /// The last search for the game window (the device thread starts once it is found).
    last_open_attempt: Option<Instant>,
    last_error: Option<String>,
    ticks: u64,
    ticks_since_report: u32,
    last_report: Instant,
    rate: f32,
    /// The device thread's wheel and latest state, taken each frame (device.rs).
    device: device::Snapshot,
    f6_down: bool,
    pause_down: bool,
    ffb: ffb::Ffb,
    /// The game's handbrake is held through the pad (the wheel's button or the lever), while
    /// focused and driving.
    handbrake: bool,
    /// The external handbrake lever (handbrake.rs).
    lever: handbrake::Handbrake,
    pedals: pedals::Pedals,
    /// The paddles' sequential gear (gearbox.rs).
    paddles: gearbox::Sequential,
    /// The H-shifter's positions past six forward gears.
    high_gears: gearbox::HighGears,
    /// The car and paddle-shift state the paddles' gear belongs to; when either changes the
    /// paddles start again from neutral, so a new car (or paddle shifting turned back on)
    /// doesn't get the last car's gear written while stopped.
    paddles_for: (usize, bool),
    /// The FFB and manual gearbox toggle buttons as held last tick (they act on a press).
    toggles_held: (bool, bool),
    /// Memory scan recorder and poke (memscan.rs).
    memscan: memscan::Memscan,
    /// Manual gearbox (gearbox.rs).
    gearbox: gearbox::Gearbox,
    /// The gear the manual gearbox wrote last tick (−1 neutral), for the shift kick.
    gear_written: Option<i32>,
    /// Per pedal (throttle, brake, clutch): has its axis reported a real value yet?
    pedal_seen: [bool; 3],
    /// The pause signals last logged (time system, photo mode, menu, slowed, VR menu): logged
    /// when they change, not every report.
    pause_logged: (Option<bool>, Option<bool>, Option<bool>, bool, bool),
    /// Runtime compatibility bridge for CyberpunkVR Port (vr.rs).
    vr: vr::VrBridge,
}

// SAFETY: the state callbacks run on the game's main thread, and `on_unload` only drops the
// state; the mutex serializes every access. The wheel itself lives on the device thread
// (device.rs), which alone touches it.
unsafe impl Send for Probe {}

static PROBE: Mutex<Option<Probe>> = Mutex::new(None);

fn release() {
    let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = probe.as_mut() {
        p.vr.restore();
    }
    wheel_phys::restore_speed_taper();
    // Stop the device thread, which drops the wheel (stopping and unloading every effect), and
    // let go of the pad's buttons.
    device::stop();
    *probe = None;
    VR_ACTIVE.store(false, Ordering::Relaxed);
    xinput::deactivate();
    xinput::deactivate_buttons();
    vehicle_input::deactivate();
    set_steer(f32::NAN);
    set_pedals([f32::NAN; 3]);
    set_status("released (game loop stopped)".into());
}

/// The game's main window: the first visible, unowned top-level window of this process.
fn game_window() -> Option<HWND> {
    unsafe extern "system" fn visit(hwnd: HWND, found: LPARAM) -> BOOL {
        let found = unsafe { &mut *(found.0 as *mut Option<HWND>) };
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        let owned = unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok_and(|o| !o.is_invalid());
        if pid == unsafe { GetCurrentProcessId() }
            && unsafe { IsWindowVisible(hwnd) }.as_bool()
            && !owned
        {
            *found = Some(hwnd);
            return BOOL(0); // stop enumerating
        }
        BOOL(1)
    }
    let mut found: Option<HWND> = None;
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut found as *mut _ as isize)) };
    found
}

fn class_name(hwnd: HWND) -> String {
    let mut buffer = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..len])
}

/// Wheel jitter around center that stays exactly at zero stick.
const CENTER_EPSILON: f32 = 0.002;

/// Smallest `wheel.rotation_deg` taken as an override; below it the profile's rotation is used.
const MIN_ROTATION_DEG: f32 = 90.0;

/// The wheel's mapping this tick: its profile (`dryverpunk_core::profile`) with the settings'
/// overrides (docs/using/hardware/wheels.md).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mapping {
    profile: &'static str,
    rotation_deg: f32,
    /// Indices in `State::axes` (X, Y, Z, Rx, Ry, Rz, slider 0, slider 1).
    steer_axis: usize,
    throttle_axis: usize,
    brake_axis: usize,
    clutch_axis: Option<usize>,
    /// Per pedal (throttle, brake, clutch): released at +max, else at -max.
    pedals_released_at_max: [bool; 3],
    /// The clutch pedal brakes too and isn't a clutch (`wheel.clutch_as_brake`).
    clutch_as_brake: bool,
    /// The pedal axes are on the separate pedal device (`pedals.rs`), not the wheel.
    separate_pedals: bool,
    force_sign: f32,
    shifter_reverse_button: Option<usize>,
    handbrake_button: Option<usize>,
    upshift_button: Option<usize>,
    downshift_button: Option<usize>,
    ffb_toggle_button: Option<usize>,
    gearbox_toggle_button: Option<usize>,
    /// Wheel buttons passed to the pad as they are (the profile's).
    pad_buttons: &'static [(usize, u16)],
    /// Wheel position (fraction of the half rotation, each way) for the car's full lock:
    /// `steer.range_deg` over the rotation (540 / 900 = 0.6, ±270°; ±180° ran out of lock in
    /// corners, task 4). Also the soft-lock wall in direct mode.
    steer_range: f32,
}

impl Mapping {
    /// `separate_pedals`: the pedal axes are read from the separate pedal device, which
    /// defaults to X, Y, Z, released at the low end.
    fn resolve(p: &'static WheelProfile, s: &settings::Settings, separate_pedals: bool) -> Self {
        // -1 (any negative) means the profile's value.
        let axis = |v: i32, profile: usize| usize::try_from(v).unwrap_or(profile);
        let pick = |v: i32, profile: Option<usize>| usize::try_from(v).ok().or(profile);
        // Below `MIN_ROTATION_DEG` is "use the profile": a slider dragged back to "0" can
        // stop at 0.3, which would otherwise be a 0.3° wheel.
        let rotation_deg = if s.wheel_rotation_deg >= MIN_ROTATION_DEG {
            s.wheel_rotation_deg
        } else {
            p.rotation_deg
        };
        let flip = if s.invert_force { -1.0 } else { 1.0 };
        let (throttle_axis, brake_axis, clutch_axis, released_at_max) = if separate_pedals {
            (0, 1, Some(2), false)
        } else {
            (
                p.throttle_axis,
                p.brake_axis,
                p.clutch_axis,
                p.pedals_released_at_max,
            )
        };
        let released = released_at_max != s.invert_pedals;
        Mapping {
            profile: p.name,
            rotation_deg,
            steer_axis: axis(s.steer_axis, p.steer_axis),
            throttle_axis: axis(s.throttle_axis, throttle_axis),
            brake_axis: axis(s.brake_axis, brake_axis),
            clutch_axis: pick(s.clutch_axis, clutch_axis),
            pedals_released_at_max: [
                released != s.invert_throttle,
                released != s.invert_brake,
                released != s.invert_clutch,
            ],
            clutch_as_brake: s.clutch_as_brake,
            separate_pedals,
            force_sign: p.force_sign * flip,
            shifter_reverse_button: pick(s.shifter_reverse_button, p.shifter_reverse_button),
            handbrake_button: pick(s.handbrake_button, p.handbrake_button),
            upshift_button: pick(s.upshift_button, p.upshift_button),
            downshift_button: pick(s.downshift_button, p.downshift_button),
            ffb_toggle_button: pick(s.ffb_toggle_button, p.ffb_toggle_button),
            gearbox_toggle_button: pick(s.gearbox_toggle_button, p.gearbox_toggle_button),
            pad_buttons: p.pad_buttons,
            steer_range: (s.steer_range_deg / rotation_deg).clamp(0.05, 1.0),
        }
    }

    /// The wheel position, -1 (left) .. 1 (right) over the full rotation.
    fn steer(&self, state: &State) -> f32 {
        state.axes[self.steer_axis] as f32 / AXIS_MAX as f32
    }

    /// The H-shifter gear; always neutral without a shifter.
    fn gear(&self, state: &State) -> Gear {
        self.shifter_reverse_button
            .map_or(Gear::Neutral, |b| state.gear(b))
    }

    fn text(&self) -> String {
        let axis = |a: usize| profile::AXIS_NAMES[a];
        let button = |b: Option<usize>| b.map_or("none".to_string(), |b| b.to_string());
        format!(
            "profile {}\n{:.0}° lock to lock; axes: steering {}, {}throttle {}, brake {}, clutch {}; pedals released at {}{}; force sign {:+}; buttons: shifter reverse {}, handbrake {}, paddles {}/{}",
            self.profile,
            self.rotation_deg,
            axis(self.steer_axis),
            if self.separate_pedals {
                "on the pedal device: "
            } else {
                ""
            },
            axis(self.throttle_axis),
            axis(self.brake_axis),
            self.clutch_axis.map_or("none", axis),
            self.pedals_released_at_max
                .map(|m| if m { "+max" } else { "-max" })
                .join("/"),
            if self.clutch_as_brake {
                " (clutch brakes)"
            } else {
                ""
            },
            self.force_sign,
            button(self.shifter_reverse_button),
            button(self.handbrake_button),
            button(self.upshift_button),
            button(self.downshift_button),
        )
    }
}

/// The stick value for a wheel position (-1..1 over the full wheel range): scaled so
/// ±`range` is full stick, then shifted past the game's stick deadzone (setting
/// `steer.xinput_deadzone`; task 4's first wheel drive saw no front-wheel response up to
/// ~0.24, the standard XInput left-thumb deadzone 7849 / 32767) so the smallest wheel
/// movement already steers.
fn stick_from_wheel(wheel: f32, range: f32, deadzone: f32) -> f32 {
    let s = (wheel / range).clamp(-1.0, 1.0);
    if s.abs() < CENTER_EPSILON {
        return 0.0;
    }
    s.signum() * (deadzone + (1.0 - deadzone) * s.abs())
}

/// A pedal axis as 0 (released) .. 1 (fully pressed): released at +max and pressed at -max,
/// or the other way round.
fn pedal_value(raw: i32, released_at_max: bool) -> f32 {
    let r = raw as f32 / AXIS_MAX as f32;
    let r = if released_at_max { r } else { -r };
    ((1.0 - r) / 2.0).clamp(0.0, 1.0)
}

fn down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) as u16 & 0x8000 != 0 }
}

fn axes_text(state: &State) -> String {
    let axes: Vec<String> = state
        .axes
        .iter()
        .map(|a| format!("{:+.2}", *a as f32 / AXIS_MAX as f32))
        .collect();
    axes.join(" ")
}

fn buttons_text(state: &State) -> String {
    let buttons: Vec<String> = state.pressed().map(|b| b.to_string()).collect();
    buttons.join(",")
}

/// Whether VR 325° cabin-wheel lock & 1:1 cubic matching is active this tick (cars only;
/// motorcycles use handlebars rather than the 325° car wheel animation).
fn vr_cabin_lock_active(s: &settings::Settings, vr_stereo_active: bool, bike: bool) -> bool {
    s.vr_enabled && s.vr_match_cabin_lock && vr_stereo_active && !bike
}

/// Steering range (degrees lock to lock) in effect this tick: when VR stereo is active and
/// `vr.match_cabin_lock` is on (for a car), matches CyberpunkVR Port's 325° cabin wheel range.
fn effective_steer_range_deg(s: &settings::Settings, vr_stereo_active: bool, bike: bool) -> f32 {
    if vr_cabin_lock_active(s, vr_stereo_active, bike) {
        vr::VR_CABIN_LOCK_DEG
    } else {
        s.steer_range_deg
    }
}

impl Probe {
    fn new() -> Self {
        Probe {
            window: None,
            last_open_attempt: None,
            last_error: None,
            ticks: 0,
            ticks_since_report: 0,
            last_report: Instant::now(),
            rate: 0.0,
            device: device::snapshot(),
            f6_down: false,
            pause_down: false,
            ffb: ffb::Ffb::new(),
            handbrake: false,
            lever: handbrake::Handbrake::default(),
            pedals: pedals::Pedals::default(),
            paddles: gearbox::Sequential::default(),
            high_gears: gearbox::HighGears::default(),
            paddles_for: (0, false),
            toggles_held: (false, false),
            memscan: memscan::Memscan::default(),
            gearbox: gearbox::Gearbox::default(),
            gear_written: None,
            pedal_seen: [false; 3],
            pause_logged: (None, None, None, false, false),
            vr: vr::VrBridge::default(),
        }
    }

    fn try_open(&mut self, env: &SdkEnv) {
        if self
            .last_open_attempt
            .is_some_and(|t| t.elapsed() < RETRY_OPEN_EVERY)
        {
            return;
        }
        self.last_open_attempt = Some(Instant::now());
        let Some(window) = game_window() else {
            warn!(env, "game window not found yet");
            return;
        };
        info!(
            env,
            "game window {:?} class \"{}\"",
            window.0,
            class_name(window)
        );
        self.window = Some(window);
        device::start(window);
    }

    /// What to inject into controller 0: steering (as an XInput stick), and the pedals as
    /// 0..1. A pedal counts as released until its axis has reported once, because every
    /// axis reads 0 (half pressed) before the device's first report.
    fn injected(
        &mut self,
        state: &State,
        map: &Mapping,
        s: &settings::Settings,
    ) -> xinput::Injected {
        // The separate pedal device's axes when it's in use, else the wheel's.
        let pedals = match (&self.pedals.state, map.separate_pedals) {
            (Some(p), true) => p,
            _ => state,
        };
        let mut pedal = |slot: usize, axis: Option<usize>| {
            let Some(axis) = axis else { return 0.0 };
            let raw = pedals.axes[axis];
            self.pedal_seen[slot] |= raw != 0;
            if self.pedal_seen[slot] {
                pedal_value(raw, map.pedals_released_at_max[slot])
            } else {
                0.0
            }
        };
        let throttle = pedal(0, Some(map.throttle_axis));
        let brake = pedal(1, Some(map.brake_axis));
        let clutch = pedal(2, map.clutch_axis);
        // Clutch as brake: the harder-pressed pedal brakes, and there's no clutch.
        let (brake, clutch) = if map.clutch_as_brake {
            (brake.max(clutch), 0.0)
        } else {
            (brake, clutch)
        };
        set_pedals([throttle, brake, clutch]);
        xinput::Injected {
            steer: stick_from_wheel(map.steer(state), map.steer_range, s.xinput_deadzone),
            throttle,
            brake,
        }
    }

    fn update(&mut self, env: &SdkEnv) {
        let settings = settings::get();
        self.ticks += 1;
        self.ticks_since_report += 1;
        if self.window.is_none() {
            self.try_open(env);
        }
        self.device = device::snapshot();
        self.last_error.clone_from(&self.device.error);

        let mut vr_state = self.vr.poll(env, settings.vr_enabled);
        VR_ACTIVE.store(vr_state.stereo_active, Ordering::Relaxed);

        let window_focused = self
            .window
            .is_some_and(|w| unsafe { GetForegroundWindow() } == w);
        let vr_focused =
            settings.vr_enabled && settings.vr_allow_unfocused && vr_state.session_active;
        let focused = window_focused || vr_focused;
        // F6: count presses (rising edges) for the CET mod, which toggles the CSV and sets the
        // memory scan to match. Debug tools only. Desktop hotkeys always require real desktop
        // window focus so keys pressed in another app never trigger Dryverpunk in VR.
        let f6 = settings.debug && window_focused && down(VK_F6);
        if f6 && !self.f6_down {
            RECORD_PRESSES.fetch_add(1, Ordering::Relaxed);
        }
        // Pause toggles the FFB kill switch.
        let pause = window_focused && down(VK_PAUSE);
        if pause && !self.pause_down {
            device::toggle_kill();
        }
        (self.f6_down, self.pause_down) = (f6, pause);

        vehicle_input::track_player_vehicle();
        // The separate pedal device, if enabled: its axes replace the wheel's pedals.
        let had_pedals = self.pedals.state.is_some();
        self.pedals.update(env, self.window, &settings);
        if self.pedals.state.is_some() != had_pedals {
            // Another device: its axes report afresh.
            self.pedal_seen = [false; 3];
        }
        // The wheel's mapping: its profile with the settings' overrides (plus optional 325°
        // VR cabin-wheel lock match when VR stereo is active on a car).
        let bike = vehicle_input::bike();
        let steer_range_deg = effective_steer_range_deg(&settings, vr_state.stereo_active, bike);
        let mut map = Mapping::resolve(
            self.device
                .device
                .as_ref()
                .map_or(&profile::GENERIC, |(_, p)| p),
            &settings,
            self.pedals.state.is_some(),
        );
        map.steer_range = (steer_range_deg / map.rotation_deg).clamp(0.05, 1.0);
        WHEEL_ROTATION.store(map.rotation_deg.to_bits(), Ordering::Relaxed);
        *WHEEL_TEXT.lock().unwrap_or_else(|e| e.into_inner()) = match &self.device.device {
            Some((i, _)) => format!("{} ({:04X}:{:04X}), {}", i.name, i.vid, i.pid, map.text()),
            None => "no wheel".into(),
        };

        // The wheel's latest state, read by the device thread.
        let input = self.device.input.clone();
        // Toggle buttons, on each press while focused: force feedback (the kill switch, like
        // Pause) and the manual gearbox (the gearbox.manual setting, which the CET mod follows).
        let held = |b: Option<usize>| {
            input
                .as_ref()
                .filter(|_| focused)
                .and_then(|s| b.and_then(|b| s.buttons.get(b)))
                .is_some_and(|&h| h)
        };
        let toggles = (held(map.ffb_toggle_button), held(map.gearbox_toggle_button));
        if settings.enabled {
            if toggles.0 && !self.toggles_held.0 {
                device::toggle_kill();
            }
            if toggles.1 && !self.toggles_held.1 {
                let on = !settings.gearbox_manual;
                settings::apply(&format!("gearbox.manual={}", u8::from(on)));
                info!(
                    env,
                    "manual gearbox {} (wheel button)",
                    if on { "on" } else { "off" }
                );
            }
        }
        self.toggles_held = toggles;

        let (paused, photo_mode, menu) = (
            vehicle_input::paused(),
            vehicle_input::photo_mode(),
            in_menu(),
        );
        let dilation = vehicle_input::time_dilation();
        let slowed = dilation.is_some_and(|d| d < SLOWED_TIME);
        // Which pause signals are up, when they change. The time system's state is logged
        // but doesn't close the gate (it reads true while driving).
        let pause = (paused, photo_mode, menu, slowed, vr_state.menu_open);
        if pause != self.pause_logged {
            self.pause_logged = pause;
            info!(
                env,
                "pause signals: time system {paused:?}, photo mode {photo_mode:?}, menu {menu:?}, time dilation {dilation:?}, vr menu {}",
                vr_state.menu_open
            );
        }
        let mode = InputMode::from_i32(settings.input_mode);
        // Suppress CyberpunkVR Port's live steering-curve physics override while our physical
        // wheel is active so its maxWheelTurnDeg / ALT writes cannot fight Dryverpunk.
        let want_suppress_vr_curve = settings.enabled
            && settings.vr_enabled
            && settings.vr_suppress_hand_steering
            && vr_state.stereo_active
            && self.device.device.is_some()
            && mode != InputMode::Off;
        vr_state.road_curve_suppressed =
            self.vr.set_suppress_road_curve(env, want_suppress_vr_curve);
        // The car's physics from memory (wheel_phys.rs): the CSV values, the chassis
        // state the FFB uses this tick, and linear-branch `c0(speed)` taper cancellation.
        let player_vehicle = vehicle_input::player_vehicle_ptr();
        wheel_phys::update(player_vehicle, bike);
        // In every input mode: startup_tweaks.lua puts every car on the linear turn branch,
        // whose taper the old Mid/MaxSpeedTurnMul = 1 tweaks no longer remove. Not while
        // autodrive steers (its inputs are tuned for the tapered lock), and not while VR
        // Port's own road curve is live (it writes maxWheelTurnDeg too).
        let vr_curve_live = vr_state.stereo_active && !vr_state.road_curve_suppressed;
        wheel_phys::update_speed_taper(
            player_vehicle,
            settings.enabled
                && !bike
                && player_vehicle != 0
                && AUTODRIVE.get() != Some(true)
                && !vr_curve_live,
        );
        let chassis = wheel_phys::chassis();
        let load = |a: &AtomicU32| f32::from_bits(a.load(Ordering::Relaxed));
        let refs = fresh_refs();
        let conditions = ffb::Conditions {
            // Some categories are off on a motorcycle (ffb::Category::BIKE_OFF).
            enabled: ffb::Category::for_vehicle(settings.ffb_enabled(), vehicle_input::bike()),
            gain: settings.ffb_gain,
            min_force: settings.ffb_min_force,
            rotation_deg: map.rotation_deg,
            wheel: self.device.device.is_some(),
            focused,
            driving: vehicle_input::driving(),
            // Not the time system's paused state: it reads true while driving (2026-11-30,
            // for 18 s to a whole drive at up to 20 m/s). The pause menu still closes the
            // gate through the watchdog (the car's input update stops).
            paused: photo_mode == Some(true) || menu == Some(true) || slowed || vr_state.menu_open,
            player_updates: vehicle_input::player_updates(),
            position: input.as_ref().map(|s| map.steer(s)),
            speed: vehicle_input::speed(),
            // The wall sits where direct mode reaches the car's full lock.
            lock: (mode == InputMode::Direct).then_some(map.steer_range),
            motion: vehicle_input::motion(),
            throttle: input
                .as_ref()
                .map_or(0.0, |state| self.injected(state, &map, &settings).throttle),
            // The engine's front wheel angles (task 10); else, in direct mode, the commanded
            // angle: direct_steer(wheel) as TurnX, applied as that fraction of the car's full
            // lock (steering pass-through, task 4).
            road_wheel: match (chassis, mode, &input, max_wheel_turn()) {
                (Some(ch), ..) => Some(ch.road_wheel()),
                (None, InputMode::Direct, Some(state), Some(max)) => Some(
                    direct_steer_command(
                        map.steer(state),
                        map.steer_range,
                        &settings,
                        vr_state.stereo_active,
                        bike,
                    ) * max.to_radians(),
                ),
                _ => None,
            },
            chassis,
            flat_tires: flat_tires(),
            // Autodrive turns the front tires: the rim follows them (ffb.rs `Target::follow`).
            follow: match (
                AUTODRIVE.get() == Some(true) && mode == InputMode::Direct,
                chassis,
                max_wheel_turn(),
            ) {
                (true, Some(ch), Some(max)) => Some(follow_position(
                    ch.road_wheel(),
                    max,
                    map.steer_range,
                    vr_cabin_lock_active(&settings, vr_state.stereo_active, bike),
                )),
                _ => None,
            },
            surfaces: [0, 1].map(wheel_phys::surface_name),
            // Last tick's gearbox state (it updates after the FFB).
            stalled: self.gearbox.stalled,
            stall_shudder: self.gearbox.shudder,
            // The gear (task 08.8): the one the manual gearbox wrote last tick, else the
            // blackboard's (the blackboard only follows our writes while the automatic is
            // blocked). The RPM from the blackboard. Both via CET, when fresh.
            gear: self.gear_written.or(refs
                .map(|(gear, _)| gear)
                .filter(|g| g.is_finite())
                .map(|g| g as i32)),
            rpm_fraction: refs
                .and_then(|(_, rpm)| rpm_fraction(rpm, load(&RPM_IDLE), load(&RPM_MAX))),
            engine_buzz: settings.ffb_engine_buzz,
            shift_kick: settings.ffb_shift_kick,
            centering: settings.ffb_centering,
            centering_damper: settings.ffb_centering_damper,
            // Steering weight by the car's mass (memory, task 10); not on motorcycles.
            mass_weight: chassis.filter(|ch| !ch.two_wheels).map_or(1.0, |ch| {
                ffb::mass_weight(ch.mass, settings.ffb_mass_weight)
            }),
        };
        // The effects from this frame; the device thread gates and shapes them and sends them
        // to the wheel at its own rate (device.rs). Its latest result goes in the CSV.
        let (mut ffb_out, target) = self.ffb.effects(0.0, &conditions);
        device::publish(device::Frame {
            target,
            force_sign: map.force_sign,
            steer_axis: map.steer_axis,
            rate: settings.ffb_device_rate,
            debug: settings.debug,
            vr_focused,
        });
        if let Some(shaped) = &self.device.shaped {
            ffb_out.apply(shaped);
        }
        set_ffb_values(&ffb_out);
        let force = ffb_out.force;

        set_steer(input.as_ref().map_or(f32::NAN, |s| map.steer(s)));
        if input.is_none() {
            set_pedals([f32::NAN; 3]);
        }

        // The wheel's buttons and D-pad, and the external handbrake lever, as pad buttons
        // (pad_buttons.rs), while focused. The paddles shift gears with the manual gearbox
        // (unless it's set to the H-shifter only), and are the bumpers otherwise. With the pad
        // buttons off, only the handbrake still goes through.
        let manual = MANUAL_GEARBOX.load(Ordering::Relaxed);
        let paddle_shift = manual && settings.shift_mode != 0;
        let lever = self.lever.update(env, self.window, &settings);
        let pad = match &input {
            Some(state) if focused && settings.enabled => pad_buttons::from_wheel(
                state,
                &pad_buttons::PadMap {
                    pass: if settings.pad_buttons {
                        map.pad_buttons
                    } else {
                        &[]
                    },
                    dpad: settings.pad_buttons,
                    handbrake: map.handbrake_button,
                    bumpers: (settings.pad_buttons && !paddle_shift)
                        .then_some((map.upshift_button, map.downshift_button)),
                },
                lever,
            ),
            _ => 0,
        };
        if input.is_some() && settings.enabled {
            xinput::publish_buttons(pad);
        } else {
            xinput::deactivate_buttons();
        }
        self.handbrake = vehicle_input::driving() && pad & profile::pad::HANDBRAKE != 0;

        // Manual gearbox: the H-shifter's or the paddles' gear into the transmission, while
        // focused.
        let vehicle = vehicle_input::player_vehicle_ptr();
        if self.paddles_for != (vehicle, paddle_shift) {
            self.paddles_for = (vehicle, paddle_shift);
            self.paddles = gearbox::Sequential::default();
            self.high_gears = gearbox::HighGears::default();
        }
        let gear_count = GEAR_COUNT.load(Ordering::Relaxed);
        let forward = if gear_count > 0 { gear_count } else { 6 };
        let now = Instant::now();
        // Borrowed (no copy each tick) and released right after the gearbox update.
        let min_speeds = GEAR_MIN_SPEEDS.lock().unwrap_or_else(|e| e.into_inner());
        let max_speeds = GEAR_MAX_SPEEDS.lock().unwrap_or_else(|e| e.into_inner());
        let speeds = gearbox::GearSpeeds {
            min: &min_speeds,
            max: &max_speeds,
            stall_share: if settings.strict_clutch {
                1.0
            } else {
                settings.stall_share
            },
        };
        let shifter = input.as_ref().map(|s| {
            // Past six forward gears, a lever position can stand for the gear six higher
            // (gearbox::HighGears).
            let mut h_gear = || {
                self.high_gears.update(
                    map.gear(s),
                    forward,
                    self.gearbox.last_gear(),
                    vehicle_input::speed(),
                    &speeds,
                )
            };
            if !paddle_shift {
                return h_gear();
            }
            let held = |b: Option<usize>| b.and_then(|b| s.buttons.get(b)).is_some_and(|&h| h);
            let h = (settings.shift_mode == 2).then(&mut h_gear);
            self.paddles.update(
                held(map.upshift_button),
                held(map.downshift_button),
                // "both": the H-shifter's moves set the gear too.
                h,
                forward,
                vehicle_input::speed(),
                now,
            )
        });
        self.gear_written = self.gearbox.update(
            manual && focused,
            vehicle,
            &gearbox::Inputs {
                shifter,
                shift_dip: paddle_shift && self.paddles.dip(now),
                clutch: pedal(2),
                brake: pedal(1),
                throttle: pedal(0),
                handbrake: self.handbrake,
                speed: vehicle_input::speed(),
                forward_gears: (gear_count > 0).then_some(gear_count),
                min_speeds: &min_speeds,
                strict_clutch: settings.strict_clutch,
                clutch_bite: settings.clutch_bite,
                stall_share: settings.stall_share,
            },
        );
        drop((min_speeds, max_speeds));

        // The HUD widgets (hud.reds).
        let flag = |b: bool| if b { 1.0 } else { 0.0 };
        let opt = |v: Option<f32>| v.unwrap_or(f32::NAN);
        Hud::Driving.set(flag(conditions.driving));
        Hud::Gear.set(opt(self
            .gearbox
            .selected_gear
            .or(self.gear_written)
            .or(conditions.gear)
            .map(|g| g as f32)));
        Hud::Manual.set(flag(MANUAL_GEARBOX.load(Ordering::Relaxed)));
        Hud::Stalled.set(flag(self.gearbox.stalled));
        Hud::RpmFraction.set(opt(conditions.rpm_fraction));
        Hud::Rpm.set(opt(refs.map(|(_, rpm)| rpm)));
        Hud::RimDeg.set(opt(conditions.position.map(|p| p * map.rotation_deg / 2.0)));
        Hud::RotationDeg.set(map.rotation_deg);
        Hud::SteerRangeDeg.set(steer_range_deg);
        Hud::RoadWheelDeg.set(opt(conditions.road_wheel.map(f32::to_degrees)));
        Hud::FullLockDeg.set(opt(max_wheel_turn()));
        Hud::Throttle.set(pedal(0));
        Hud::Brake.set(pedal(1));
        Hud::Clutch.set(pedal(2));
        let hide_hud_in_vr = settings.vr_enabled && settings.vr_hide_hud && vr_state.stereo_active;
        Hud::Widgets.set(if hide_hud_in_vr {
            0.0
        } else {
            (u8::from(settings.hud_wheel)
                | u8::from(settings.hud_tach) << 1
                | u8::from(settings.hud_pedals) << 2
                | u8::from(settings.hud_cue) << 3) as f32
        });
        Hud::Scale.set(settings.hud_scale);
        Hud::Bike.set(flag(vehicle_input::bike()));
        Hud::Handbrake.set(flag(self.handbrake));
        Hud::Lever.set(self.lever.value);
        let paddle = |b: Option<usize>| {
            opt(input
                .as_ref()
                .map(|s| flag(b.and_then(|b| s.buttons.get(b)).is_some_and(|&h| h))))
        };
        Hud::UpshiftPaddle.set(paddle(map.upshift_button));
        Hud::DownshiftPaddle.set(paddle(map.downshift_button));
        xinput::set_pass_rumble(settings.game_rumble);
        let (rumble_left, rumble_right, _) = xinput::rumble();
        Hud::Autodrive.set(AUTODRIVE.get().map_or(f32::NAN, flag));
        Hud::FollowDeg.set(opt(conditions.follow.map(|p| p * map.rotation_deg / 2.0)));
        Hud::FlatTires.set(f32::from(flat_tires()));
        let vr_dash = settings.vr_enabled
            && settings.vr_hud_dash
            && !settings.vr_hide_hud
            && vr_state.stereo_active;
        Hud::VrDash.set(flag(vr_dash));
        Hud::VrDashRight.set(settings.vr_hud_right);
        Hud::VrDashUp.set(settings.vr_hud_up);
        Hud::VrDashForward.set(settings.vr_hud_forward);
        Hud::RumbleLeft.set(rumble_left);
        Hud::RumbleRight.set(rumble_right);

        // Rev lights: toward the gear's shift point (its max engine RPM, else the engine's
        // max); dark out of the car, when stalled, and with the engine off.
        let gear_max_rpm = conditions.gear.filter(|g| *g >= 1).and_then(|g| {
            GEAR_MAX_RPMS
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(g as usize - 1)
                .copied()
        });
        rev_lights::update(
            settings.rev_lights_experimental,
            refs.and_then(|(_, rpm)| {
                shift_fraction(rpm, load(&RPM_IDLE), load(&RPM_MAX), gear_max_rpm)
            })
            .filter(|_| conditions.driving && !self.gearbox.stalled),
        );

        // Memory scan: requests from CET, the poke, then a frame if one is due. With the debug
        // tools off, requests are dropped and any recording or poke is ended.
        let toggle = MEMSCAN_TOGGLE.swap(false, Ordering::Relaxed);
        let set = MEMSCAN_SET.swap(-1, Ordering::Relaxed);
        let commands = std::mem::take(&mut *MEMSCAN_POKE.lock().unwrap_or_else(|e| e.into_inner()));
        if !settings.debug {
            self.memscan.off();
            *MEMSCAN_POKE_TEXT.lock().unwrap_or_else(|e| e.into_inner()) = String::new();
        } else if toggle || (set >= 0 && (set == 1) != self.memscan.recording()) {
            self.memscan.toggle(vehicle);
        }
        if settings.debug && !commands.is_empty() {
            self.memscan.apply_commands(commands);
            *MEMSCAN_POKE_TEXT.lock().unwrap_or_else(|e| e.into_inner()) = self.memscan.poke_text();
        }
        self.memscan.apply_poke(vehicle);
        let shifter = input.as_ref().map_or(f32::NAN, |s| match map.gear(s) {
            Gear::Reverse => 0.0,
            Gear::Neutral => -1.0,
            Gear::Forward(n) => f32::from(n),
        });
        let steer = input.as_ref().map_or(f32::NAN, |s| map.steer(s));
        self.memscan.tick(&[
            load(&REF_GEAR),
            load(&REF_RPM),
            vehicle_input::speed(),
            pedal(0),
            pedal(1),
            steer,
            if self.handbrake { 1.0 } else { 0.0 },
            shifter,
        ]);
        *MEMSCAN_STATUS.lock().unwrap_or_else(|e| e.into_inner()) = self.memscan.status();

        // Feed the game through the selected path while the wheel is readable.
        let injected = input.as_ref().map(|state| {
            let mut values = self.injected(state, &map, &settings);
            // Manual gearbox: a stalled engine gives no power, and the pedals go to the game
            // inputs that drive and brake in the car's direction (gearbox.rs).
            if self.gearbox.stalled {
                values.throttle = 0.0;
            }
            if self.gearbox.active {
                (values.throttle, values.brake) = gearbox::route_pedals(
                    values.throttle,
                    values.brake,
                    self.gearbox.reverse,
                    vehicle_input::speed(),
                );
            }
            values
        });
        match (injected, mode) {
            (Some(values), InputMode::XInput) => {
                xinput::publish(values);
                vehicle_input::deactivate();
            }
            // Direct writes bypass the game's input contexts, so only while the game (or VR
            // headset session) has focus and no VR menu/world map is open.
            (Some(values), InputMode::Direct) if focused && !vr_state.menu_open => {
                let wheel = input.as_ref().map_or(0.0, |s| map.steer(s));
                let hold_center = vr_state.stereo_active
                    && settings.vr_enabled
                    && settings.vr_suppress_hand_steering
                    && !vr_state.weapon_drawn;
                vehicle_input::publish(
                    direct_steer_command(
                        wheel,
                        map.steer_range,
                        &settings,
                        vr_state.stereo_active,
                        bike,
                    ),
                    values.throttle,
                    values.brake,
                    hold_center,
                );
                xinput::deactivate();
            }
            _ => {
                xinput::deactivate();
                vehicle_input::deactivate();
            }
        }

        let report = self.last_report.elapsed() >= REPORT_EVERY;
        if report {
            self.rate = self.ticks_since_report as f32 / self.last_report.elapsed().as_secs_f32();
            self.ticks_since_report = 0;
            self.last_report = Instant::now();
        }

        let device = match &self.device.device {
            Some((i, _)) => format!("{} ({:04X}:{:04X}, {})", i.name, i.vid, i.pid, map.profile),
            None => "no wheel".into(),
        };
        // Short: the per-effect values are in the CSV, the wheel, pedals and car values in the
        // export telemetry window, and the raw axes and buttons in the log.
        let mut text = format!(
            "{device}\n{:.0} frames/s, device {:.0}/s ({:.0}% busy)  focused {focused}{}",
            self.rate,
            self.device.rate,
            self.device.busy * 100.0,
            if !window_focused && vr_focused {
                " (vr)"
            } else {
                ""
            },
        );
        if let Some(vr_line) = self.vr.status(&vr_state) {
            text += &format!("\n{vr_line}");
        }
        text += &format!(
            "\nffb: gate {}  out {force:+.2}{}  (Pause kill)",
            ffb_out.gate.name(),
            if ffb_out.in_air { "  IN AIR" } else { "" },
        );
        let path = match mode {
            InputMode::Off => String::new(),
            InputMode::XInput => format!(": {}", xinput::status()),
            InputMode::Direct => format!(": {}", vehicle_input::status()),
        };
        text += &format!(
            "\ninput {}{path}  |  pad {}  |  handbrake {}  lever {}  |  pedals {}",
            mode.name(),
            profile::pad::text(pad),
            if self.handbrake { "ON" } else { "off" },
            self.lever.text(&settings),
            self.pedals.text(&settings),
        );
        text += &format!("\ngearbox {}", self.gearbox.status);
        if let Some(state) = &input {
            if report {
                info!(
                    env,
                    "tick {} ({:.0}/s, device {:.0}/s busy {:.1}% write max {:.2} ms) rumble={:.2}/{:.2} ({} calls, {}) focused={focused} gate={} force={force:+.2} gear={} dpad={} axes=[{}] buttons=[{}]",
                    self.ticks,
                    self.rate,
                    self.device.rate,
                    self.device.busy * 100.0,
                    self.device.write_max_ms,
                    xinput::rumble().0,
                    xinput::rumble().1,
                    xinput::rumble().2,
                    if settings.game_rumble {
                        "passed"
                    } else {
                        "dropped"
                    },
                    ffb_out.gate.name(),
                    map.gear(state),
                    state.dpad(),
                    axes_text(state),
                    buttons_text(state)
                );
            }
        } else if report {
            info!(
                env,
                "tick {} ({:.0}/s) focused={focused}, no wheel", self.ticks, self.rate
            );
        }
        if let Some(message) = &self.last_error {
            text += &format!("\nlast error: {message}");
        }
        set_status(text);
    }
}

unsafe extern "C" fn on_running_update(_app: &GameApp) -> StateHandlerResult {
    let env = Dryverpunk::env();
    let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    probe.get_or_insert_with(Probe::new).update(env);
    StateHandlerResult::Running
}

unsafe extern "C" fn on_running_exit(_app: &GameApp) -> StateHandlerResult {
    release();
    rev_lights::off();
    info!(Dryverpunk::env(), "Running state exited; force released");
    StateHandlerResult::Finished
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follow_position_maps_road_wheel_linearly() {
        let (range, max) = (0.6, 35.0_f32);
        for fraction in [-1.0_f32, -0.5, -0.25, 0.0, 0.25, 0.5, 1.0] {
            let back = follow_position((fraction * max).to_radians(), max, range, false);
            assert!(
                (back - fraction * range).abs() < 1e-4,
                "{fraction} -> {back}"
            );
        }
        assert!(
            (follow_position((2.0 * max).to_radians(), max, range, false) - range).abs() < 1e-4
        );
    }

    #[test]
    fn follow_position_inverts_direct_steer_with_cabin_lock() {
        // The rim follow puts the wheel where cabin-lock direct steering sends the same TurnX.
        let (range, max) = (325.0 / 900.0, 35.0_f32);
        for n in [-1.0_f32, -0.6, -0.2, 0.0, 0.3, 0.5, 0.9] {
            let rim = follow_position((n * max).to_radians(), max, range, true);
            let deg = (rim / range).clamp(-1.0, 1.0) * vr::VR_CABIN_HALF_LOCK_DEG;
            let back = vr::cabin_input_for_angle(deg);
            assert!((back - n).abs() < 1e-3, "{n} -> rim {rim} -> {back}");
        }
    }

    #[test]
    fn shift_fraction_uses_the_gear_shift_point() {
        // 2nd shifts at 5,500 of 1,000..7,000: 5,500 is full scale.
        assert_eq!(
            shift_fraction(5500.0, 1000.0, 7000.0, Some(5500.0)),
            Some(1.0)
        );
        assert_eq!(
            shift_fraction(3250.0, 1000.0, 7000.0, Some(5500.0)),
            Some(0.5)
        );
        // Above the engine's max, unknown, or not above idle: the engine's max.
        assert_eq!(
            shift_fraction(4000.0, 1000.0, 7000.0, Some(9000.0)),
            Some(0.5)
        );
        assert_eq!(
            shift_fraction(4000.0, 1000.0, 7000.0, Some(f32::NAN)),
            Some(0.5)
        );
        assert_eq!(
            shift_fraction(4000.0, 1000.0, 7000.0, Some(500.0)),
            Some(0.5)
        );
        assert_eq!(shift_fraction(4000.0, 1000.0, 7000.0, None), Some(0.5));
        // No engine range: the defaults, gear ignored.
        assert_eq!(
            shift_fraction(4000.0, f32::NAN, f32::NAN, Some(5000.0)),
            rpm_fraction(4000.0, f32::NAN, f32::NAN)
        );
    }

    #[test]
    fn rpm_fraction_falls_back_to_defaults() {
        assert_eq!(rpm_fraction(4000.0, 1000.0, 7000.0), Some(0.5));
        assert_eq!(rpm_fraction(9999.0, 1000.0, 7000.0), Some(1.0));
        assert_eq!(rpm_fraction(f32::NAN, 1000.0, 7000.0), None);
        assert_eq!(rpm_fraction(0.0, 1000.0, 7000.0), None);
        let fallback = rpm_fraction(4900.0, RPM_IDLE_DEFAULT, RPM_MAX_DEFAULT);
        assert_eq!(rpm_fraction(4900.0, f32::NAN, 7000.0), fallback);
        assert_eq!(rpm_fraction(4900.0, 7000.0, 7000.0), fallback);
        assert_eq!(rpm_fraction(4900.0, 0.0, 0.0), fallback);
    }

    #[test]
    fn min_speeds_keep_their_slots() {
        assert!(parse_gear_values("").is_empty());
        assert_eq!(
            parse_gear_values("1.400;7.800;12.000"),
            vec![1.4, 7.8, 12.0]
        );
        // A gap is NaN in place, not a shift of the later gears.
        let gap = parse_gear_values("1.400;;12.000");
        assert_eq!((gap.len(), gap[0], gap[2]), (3, 1.4, 12.0));
        assert!(gap[1].is_nan());
        // A decimal comma reads as a point.
        assert_eq!(parse_gear_values("1,400;7,800"), vec![1.4, 7.8]);
    }

    #[test]
    fn g923_defaults_keep_the_old_mapping() {
        let map = Mapping::resolve(&profile::G923, &settings::Settings::default(), false);
        // The old constants: ±0.6 of the wheel (540° of 900°), curve 1.4, deadzone 0.24.
        assert!((map.steer_range - 0.6).abs() < 1e-6);
        assert_eq!(
            (map.steer_axis, map.throttle_axis, map.brake_axis),
            (0, 1, 5)
        );
        assert_eq!(map.clutch_axis, Some(6));
        assert_eq!(map.force_sign, -1.0);
        assert_eq!(map.handbrake_button, Some(22));
        // Pinned values: full lock at and past the range, linear with curve 1, and the
        // half-range point under curve 1.4 (0.5^(1/1.4) = 0.6095 after the epsilon rescale).
        assert_eq!(direct_steer(-0.9, map.steer_range, 1.4), -1.0);
        assert_eq!(direct_steer(0.6, map.steer_range, 1.4), 1.0);
        assert!((direct_steer(0.3, map.steer_range, 1.0) - 0.5).abs() < 1e-3);
        assert!((direct_steer(0.3, map.steer_range, 1.4) - 0.6095).abs() < 1e-3);
        assert!((direct_steer(-0.3, map.steer_range, 1.4) + 0.6095).abs() < 1e-3);
        // Just past the deadband: no step jump, but at least CENTER_EPSILON so the detour
        // writes it instead of leaving the game's own steering in place.
        let just_past = (CENTER_EPSILON + 1e-4) * map.steer_range;
        let out = direct_steer(just_past, map.steer_range, 1.9);
        assert!(out > CENTER_EPSILON && out < 0.01, "{out}");
        assert_eq!(
            direct_steer(CENTER_EPSILON * map.steer_range, map.steer_range, 1.9),
            0.0
        );
        let stick = stick_from_wheel(0.3, map.steer_range, 0.24);
        assert!((stick - (0.24 + 0.76 * 0.5)).abs() < 1e-5);
    }

    #[test]
    fn overrides_replace_the_profile() {
        let s = settings::Settings {
            wheel_rotation_deg: 1080.0,
            steer_axis: 2,
            invert_pedals: true,
            invert_force: true,
            handbrake_button: 3,
            ..Default::default()
        };
        let map = Mapping::resolve(&profile::G923, &s, false);
        assert_eq!(map.rotation_deg, 1080.0);
        assert!((map.steer_range - 0.5).abs() < 1e-6);
        assert_eq!(map.steer_axis, 2);
        assert_eq!(map.pedals_released_at_max, [false; 3]);
        assert_eq!(map.force_sign, 1.0);
        assert_eq!(map.handbrake_button, Some(3));
        assert_eq!(pedal_value(AXIS_MAX, false), 1.0);
        assert_eq!(pedal_value(AXIS_MAX, true), 0.0);
        // A slider left just above 0 still means the profile.
        let near_zero = settings::Settings {
            wheel_rotation_deg: 0.4,
            ..Default::default()
        };
        assert_eq!(
            Mapping::resolve(&profile::G923, &near_zero, false).rotation_deg,
            900.0
        );
    }

    #[test]
    fn separate_pedals_and_per_pedal_inversion() {
        // A separate pedal device: X, Y, Z, released at the low end.
        let map = Mapping::resolve(&profile::G923, &settings::Settings::default(), true);
        assert_eq!(
            (map.throttle_axis, map.brake_axis, map.clutch_axis),
            (0, 1, Some(2))
        );
        assert_eq!(map.pedals_released_at_max, [false; 3]);
        // The steering stays on the wheel's axis.
        assert_eq!(map.steer_axis, 0);
        // Per-pedal inversion flips one pedal, on top of the all-pedals switch.
        let s = settings::Settings {
            invert_brake: true,
            throttle_axis: 4,
            ..Default::default()
        };
        let map = Mapping::resolve(&profile::G923, &s, true);
        assert_eq!(map.pedals_released_at_max, [false, true, false]);
        assert_eq!(map.throttle_axis, 4);
        let s = settings::Settings {
            invert_pedals: true,
            invert_clutch: true,
            ..Default::default()
        };
        let map = Mapping::resolve(&profile::G923, &s, false);
        assert_eq!(map.pedals_released_at_max, [false, false, true]);
    }

    #[test]
    fn vr_cabin_lock_overrides_steer_range_only_when_vr_and_setting_active() {
        let mut s = settings::Settings::default();
        assert_eq!(effective_steer_range_deg(&s, false, false), 540.0);
        assert_eq!(effective_steer_range_deg(&s, true, false), 540.0);

        s.vr_match_cabin_lock = true;
        assert_eq!(effective_steer_range_deg(&s, false, false), 540.0);
        assert_eq!(
            effective_steer_range_deg(&s, true, false),
            vr::VR_CABIN_LOCK_DEG
        );
        // Motorcycles keep the configured steering range.
        assert_eq!(effective_steer_range_deg(&s, true, true), 540.0);

        // When active on a car, direct_steer_command uses the smooth 1:1 cabin cubic rather
        // than steer_curve (even if a user has steer.curve > 1 saved).
        s.steer_curve = 1.9;
        let range = vr::VR_CABIN_LOCK_DEG / 900.0;
        let one_deg_wheel = 1.0 / 450.0;
        let cmd = direct_steer_command(one_deg_wheel, range, &s, true, false);
        let cabin_deg = vr::VR_CABIN_LINEAR_DEG * cmd + vr::VR_CABIN_CUBIC_DEG * cmd.powi(3);
        assert!((cabin_deg - 1.0).abs() < 1e-3, "1° -> {cabin_deg}°");

        s.vr_enabled = false;
        assert_eq!(effective_steer_range_deg(&s, true, false), 540.0);
    }

    #[test]
    fn prerelease_parts() {
        assert_eq!((prerelease_type(""), prerelease_number("")), (0, 0));
        assert_eq!(
            (prerelease_type("alpha.0"), prerelease_number("alpha.0")),
            (1, 0)
        );
        assert_eq!(
            (prerelease_type("beta.2"), prerelease_number("beta.2")),
            (2, 2)
        );
        assert_eq!(
            (prerelease_type("rc.11"), prerelease_number("rc.11")),
            (3, 11)
        );
    }
}
