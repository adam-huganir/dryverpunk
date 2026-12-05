//! Runtime compatibility with CyberpunkVR Port (`dariulone/cyberpunk-vr-port`, MIT;
//! docs/using/vr-compatibility.md, docs/references/credits.md).
//!
//! Everything lives in Dryverpunk with no hard dependency on the VR mod:
//! - lazily resolves `cyberpunkvrport.dll` via `GetModuleHandleW` (retried at most every
//!   [`PROBE_EVERY`], so flat-screen sessions pay almost nothing);
//! - reads the exported `CyberpunkVR_StereoModuleLoaded` flag to confirm VR stereo is live;
//! - maps the read-only named shared-memory block `CyberpunkVR_Hands_Shared` (1,024 bytes,
//!   256 slots) to observe:
//!   - slot 127 (`kHandsSeqlock`, `u32`): OpenXR frame counter heartbeat (advancing within
//!     [`HEARTBEAT_TIMEOUT`] while stereo is active means the headset is actively running,
//!     so steering, pedals, gearbox, buttons and FFB keep working even if the desktop mirror
//!     window loses focus);
//!   - slot 81 (`kMenuOpen`, `u32`): VR menu / world-map flag, fed into the FFB safety gate
//!     and used to pause direct input injection;
//!   - slot 144 (`kWeaponFlag`, `f32`): weapon drawn in VR (lets driver-combat left-stick
//!     driving pass through at wheel center);
//!   - slot 163 (`kWheelArmedMask`, `f32`): diagnostic bitmask of VR hands near the wheel rim;
//! - writes `0` to the exported `CyberpunkVR_WheelRoadCurve` flag while Dryverpunk is actively
//!   driving with a physical wheel so CyberpunkVR Port's live steering-curve physics patch
//!   (`maxWheelTurnDeg` / `useAlternativeTurnUpdate`) never fights Dryverpunk, saving the
//!   original value and restoring it on disable, disconnect, or plugin unload.

use std::time::{Duration, Instant};

use red4ext_rs::log::info;
use red4ext_rs::types::{CName, EntityId, IScriptable, RedArray, RedString, Ref};
use red4ext_rs::{NativeRepr, SdkEnv, call};
use red4ext_rs_bindings::{Entity, IComponent, InkWidget};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Memory::{
    FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile,
};
use windows::core::{s, w};

use crate::game::types::Vector4;

/// CyberpunkVR Port's transparent 3200x1600 UI quad template (`cyberpunkvrport.archive`,
/// `vrp_menu_ui` `WorldWidgetComponent` backed by a dedicated `DynamicTexture` via `MenuSurface`).
const VR_DASH_TEMPLATE: &str = "vrport\\ui\\vr_menu.ent";
/// Tag applied to Dryverpunk's spawned 3D dash HUD entity so stale instances are swept on detach.
const VR_DASH_TAG: &str = "DryverpunkHud";

/// Engine `Quaternion` (`i, j, k, r` scalar-last, 16-byte aligned), with `Default` = identity
/// so `red4ext_rs::call!` can pass and return it cleanly.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C, align(16))]
pub struct Quaternion {
    pub i: f32,
    pub j: f32,
    pub k: f32,
    pub r: f32,
}

impl Default for Quaternion {
    fn default() -> Self {
        Self {
            i: 0.0,
            j: 0.0,
            k: 0.0,
            r: 1.0,
        }
    }
}

unsafe impl NativeRepr for Quaternion {
    const NAME: &'static str = "Quaternion";
}

type Vec3 = [f64; 3];

fn v3_norm(v: Vec3) -> Vec3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 1e-6 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn v3_cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn v3_add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn v3_mul(a: Vec3, s: f64) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn q_norm(q: [f64; 4]) -> Quaternion {
    let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if l > 1e-6 {
        Quaternion {
            i: (q[0] / l) as f32,
            j: (q[1] / l) as f32,
            k: (q[2] / l) as f32,
            r: (q[3] / l) as f32,
        }
    } else {
        Quaternion::default()
    }
}

fn q_conj(q: Quaternion) -> [f64; 4] {
    [
        -f64::from(q.i),
        -f64::from(q.j),
        -f64::from(q.k),
        f64::from(q.r),
    ]
}

fn q_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn q_rot(q: [f64; 4], v: Vec3) -> Vec3 {
    let u = [q[0], q[1], q[2]];
    let w = q[3];
    let t = v3_mul(v3_cross(u, v), 2.0);
    v3_add(v3_add(v, v3_mul(t, w)), v3_cross(u, t))
}

/// Rotation quaternion whose columns are orthonormal right-handed basis `(x, y, z)`.
fn quat_from_basis(x: Vec3, y: Vec3, z: Vec3) -> Quaternion {
    let (m00, m01, m02) = (x[0], y[0], z[0]);
    let (m10, m11, m12) = (x[1], y[1], z[1]);
    let (m20, m21, m22) = (x[2], y[2], z[2]);
    let tr = m00 + m11 + m22;
    let q = if tr > 0.0 {
        let s = (tr + 1.0).sqrt() * 2.0;
        [(m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s, 0.25 * s]
    } else if m00 > m11 && m00 > m22 {
        let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        [0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s]
    } else if m11 > m22 {
        let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        [(m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s]
    } else {
        let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
        [(m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s]
    };
    q_norm(q)
}

/// Orientation of a `vrport\ui\vr_menu_plane.mesh` quad whose screen-right is `right`,
/// screen-up is `up`, and front normal faces along `right × up` (matching VR Port's
/// `lobby_spawn::quad_pose`: local `+X = -right`, `+Y = -up`, `+Z = right × up`).
pub fn quad_pose(right: Vec3, up: Vec3) -> Quaternion {
    let r = v3_norm(right);
    let n = v3_norm(v3_cross(r, up));
    let u = v3_norm(v3_cross(n, r));
    quat_from_basis(v3_mul(r, -1.0), v3_mul(u, -1.0), n)
}

/// The automatic tilt `(yaw_deg, pitch_deg)` of the 3D dash HUD quad at `offsets = (right_m,
/// up_m, fwd_m, _)` from the steering-wheel hub: angled gently toward the driver's eye position
/// (~0.22 m above and 0.45 m behind the wheel hub), yaw clamped to +/-35 deg, pitch to +/-25 deg.
pub fn auto_tilt(offsets: Vector4) -> (f32, f32) {
    let right_off = f64::from(offsets.x);
    let up_off = f64::from(offsets.y);
    let fwd_off = f64::from(offsets.z);
    let dist = (0.45 + fwd_off).max(0.35);
    // Yaw around vehicle up so the front normal swings toward the driver seat (x = 0).
    let yaw = right_off.atan2(dist).to_degrees().clamp(-35.0, 35.0);
    // Pitch toward driver eye height (~0.22 m above wheel hub).
    let horiz = (dist * dist + right_off * right_off).sqrt();
    let pitch = (0.22 - up_off).atan2(horiz).to_degrees().clamp(-25.0, 25.0);
    (yaw as f32, pitch as f32)
}

/// World orientation of the 3D dash HUD quad in a vehicle frame `(veh_right, veh_up, veh_fwd)`,
/// turned `yaw_deg` about the car's up axis (positive swings the front normal toward the car's
/// right) and then tilted `pitch_deg` back (positive faces it upward).
pub fn tilt_rot(
    veh_right: Vector4,
    veh_up: Vector4,
    veh_fwd: Vector4,
    yaw_deg: f32,
    pitch_deg: f32,
) -> Quaternion {
    let v = |a: Vector4| v3_norm([f64::from(a.x), f64::from(a.y), f64::from(a.z)]);
    let (vr, vu, vf) = (v(veh_right), v(veh_up), v(veh_fwd));
    let yaw = f64::from(yaw_deg).to_radians();
    let pitch = f64::from(pitch_deg).to_radians();
    let r = v3_add(v3_mul(vr, yaw.cos()), v3_mul(vf, -yaw.sin()));
    let fh = v3_add(v3_mul(vf, yaw.cos()), v3_mul(vr, yaw.sin()));
    let u = v3_add(v3_mul(vu, pitch.cos()), v3_mul(fh, pitch.sin()));
    quad_pose(r, u)
}

/// World orientation of the 3D dash HUD quad at `offsets = (right_m, up_m, fwd_m, _)` from the
/// steering-wheel hub. `tilt = (yaw_deg, pitch_deg, _, _)` fixes an angle; a NaN one uses
/// [`auto_tilt`]'s.
pub fn dash_world_rot(
    veh_right: Vector4,
    veh_up: Vector4,
    veh_fwd: Vector4,
    offsets: Vector4,
    tilt: Vector4,
) -> Quaternion {
    let (auto_yaw, auto_pitch) = auto_tilt(offsets);
    let yaw = if tilt.x.is_nan() { auto_yaw } else { tilt.x };
    let pitch = if tilt.y.is_nan() { auto_pitch } else { tilt.y };
    tilt_rot(veh_right, veh_up, veh_fwd, yaw, pitch)
}

/// Converts a world-space position into a parent slot/component's local space.
pub fn local_pos(parent_pos: Vector4, parent_rot: Quaternion, world_pos: Vector4) -> Vector4 {
    let delta = [
        f64::from(world_pos.x - parent_pos.x),
        f64::from(world_pos.y - parent_pos.y),
        f64::from(world_pos.z - parent_pos.z),
    ];
    let lp = q_rot(q_conj(parent_rot), delta);
    Vector4 {
        x: lp[0] as f32,
        y: lp[1] as f32,
        z: lp[2] as f32,
        w: 1.0,
    }
}

/// Converts a world-space orientation into a parent slot/component's local space.
pub fn local_rot(parent_rot: Quaternion, world_rot: Quaternion) -> Quaternion {
    let wr = [
        f64::from(world_rot.i),
        f64::from(world_rot.j),
        f64::from(world_rot.k),
        f64::from(world_rot.r),
    ];
    q_norm(q_mul(q_conj(parent_rot), wr))
}

/// Spawn an instance of CyberpunkVR Port's transparent 3200x1600 UI quad (`vrport\ui\vr_menu.ent`)
/// tagged `DryverpunkHud` via `VRSpawnTemplate`. Returns an undefined `EntityId` if VR Port is absent.
pub fn dash_spawn(pos: Vector4, rot: Quaternion) -> EntityId {
    let mut tags = RedArray::<CName>::new();
    tags.push(CName::new(VR_DASH_TAG));
    call!(
        "VRSpawnTemplate" (
            RedString::from(VR_DASH_TEMPLATE),
            CName::default(),
            pos,
            rot,
            tags
        ) -> EntityId
    )
    .inspect_err(|e| dash_call_failed("VRSpawnTemplate", e))
    .unwrap_or_default()
}

/// Resolve a spawned VR dash entity by its `EntityId` via `VRSpawnedEntity` (null until streamed in).
pub fn dash_entity(id: EntityId) -> Ref<Entity> {
    if !id.is_defined() {
        return Ref::default();
    }
    call!("VRSpawnedEntity" (id) -> Ref<Entity>)
        .inspect_err(|e| dash_call_failed("VRSpawnedEntity", e))
        .unwrap_or_default()
}

/// Attach the VR dash entity's root transform component directly to a vehicle slot/component in
/// the engine's transform hierarchy via `VRAttachToSlot` (zero per-frame script lag).
pub fn dash_attach(entity: Ref<IScriptable>, parent: Ref<IScriptable>, slot: CName) -> bool {
    if entity.is_null() || parent.is_null() {
        return false;
    }
    call!("VRAttachToSlot" (entity, parent, slot) -> bool)
        .inspect_err(|e| dash_call_failed("VRAttachToSlot", e))
        .unwrap_or(false)
}

/// Logs a failed CyberpunkVR Port call, once per native and error, so a dash HUD that never
/// mounts says why.
fn dash_call_failed(native: &str, error: &impl std::fmt::Display) {
    static SEEN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let line = format!("{native} failed: {error}");
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if !seen.contains(&line) {
        red4ext_rs::log::warn!(
            <crate::Dryverpunk as red4ext_rs::PluginOps>::env(),
            "VR dash HUD: {line}"
        );
        seen.push(line);
    }
}

/// Detach the VR dash entity from its parent slot and delete it via `VRDetachFromSlot` + `VRSpawnDelete`.
pub fn dash_despawn(entity: Ref<IScriptable>, id: EntityId) {
    if !entity.is_null() {
        let _ = call!("VRDetachFromSlot" (entity) -> bool);
    }
    if id.is_defined() {
        let _ = call!("VRSpawnDelete" (id) -> bool);
    }
}

/// Delete every `DryverpunkHud`-tagged VR dash entity (cleanup on player attach/detach).
pub fn dash_cleanup_all() {
    let _ = call!("VRSpawnDeleteTagged" (CName::new(VR_DASH_TAG)) -> i32);
}

/// True once CyberpunkVR Port's `MenuSurface` has finished the first GPU ink paint for `component`
/// so toggling the `display` mesh on never flashes an uninitialized black plane.
pub fn dash_surface_ready(component: Ref<IComponent>, root: Ref<InkWidget>) -> bool {
    if component.is_null() || root.is_null() {
        return false;
    }
    call!("VRMenuSurfaceReady" (component, root) -> bool).unwrap_or(false)
}

/// How often to check for `cyberpunkvrport.dll` / `CyberpunkVR_Hands_Shared` when absent.
const PROBE_EVERY: Duration = Duration::from_secs(2);
/// OpenXR seqlock `[127]` advancing within this window counts as an active headset session.
const HEARTBEAT_TIMEOUT: Duration = Duration::from_millis(500);

/// `CyberpunkVR_Hands_Shared` size (256 × 4-byte slots = 1,024 bytes).
const SHARED_SLOTS: usize = 256;
const SHARED_BYTES: usize = SHARED_SLOTS * std::mem::size_of::<u32>();

/// Slot indices in `CyberpunkVR_Hands_Shared` (frozen ABI in `include/Utils/SharedSlots.hpp`).
const SLOT_MENU_OPEN: usize = 81; // u32 != 0
const SLOT_HANDS_SEQLOCK: usize = 127; // u32 odd/even frame counter
const SLOT_WEAPON_FLAG: usize = 144; // f32 > 0.5
const SLOT_WHEEL_ARMED_MASK: usize = 163; // f32 bitmask (bit 0 right, bit 1 left)

/// Snapshot of CyberpunkVR Port state for the current game tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VrState {
    /// `cyberpunkvrport.dll` is loaded in this process.
    pub detected: bool,
    /// `CyberpunkVR_StereoModuleLoaded != 0`.
    pub stereo_active: bool,
    /// Stereo is active and the OpenXR hands seqlock (`[127]`) advanced recently.
    pub session_active: bool,
    /// `CyberpunkVR_Hands_Shared[81]` (`kMenuOpen`) is nonzero (VR menu / world map).
    pub menu_open: bool,
    /// `CyberpunkVR_Hands_Shared[144]` (`kWeaponFlag`) is active (weapon drawn).
    pub weapon_drawn: bool,
    /// `CyberpunkVR_Hands_Shared[163]` (`kWheelArmedMask`): bit 0 right hand, bit 1 left hand.
    pub wheel_armed_mask: u8,
    /// Whether Dryverpunk is currently holding `CyberpunkVR_WheelRoadCurve` at 0.
    pub road_curve_suppressed: bool,
}

/// Tracks OpenXR seqlock `[127]` changes to determine whether the headset is actively pumping
/// frames.
#[derive(Default)]
struct Heartbeat {
    last_seq: Option<u32>,
    last_change: Option<Instant>,
}

impl Heartbeat {
    fn update(&mut self, stereo_active: bool, seq: Option<u32>, now: Instant) -> bool {
        if !stereo_active {
            self.last_seq = None;
            self.last_change = None;
            return false;
        }
        let Some(seq) = seq else {
            return false;
        };
        if self.last_seq.is_some_and(|prev| prev != seq) {
            self.last_change = Some(now);
        }
        self.last_seq = Some(seq);
        self.last_change
            .is_some_and(|at| now.saturating_duration_since(at) < HEARTBEAT_TIMEOUT)
    }
}

/// Pure state machine for temporarily zeroing an external `i32` flag and restoring its
/// original value on disable or drop.
#[derive(Default)]
struct RoadCurveGuard {
    saved: Option<i32>,
}

impl RoadCurveGuard {
    /// Apply or release suppression on `*slot`. Returns `Some(true)` on newly suppressed,
    /// `Some(false)` on newly restored, `None` when unchanged.
    ///
    /// # Safety
    /// `slot` must point to a valid, readable/writable `i32` for the duration of the call.
    unsafe fn set(&mut self, slot: *mut i32, suppress: bool) -> Option<bool> {
        if suppress {
            if self.saved.is_none() {
                let original = unsafe { slot.read_volatile() };
                self.saved = Some(original);
                unsafe { slot.write_volatile(0) };
                return Some(true);
            }
            // Keep at 0 while suppressed (e.g. if another tool flipped it).
            if unsafe { slot.read_volatile() } != 0 {
                unsafe { slot.write_volatile(0) };
            }
            None
        } else {
            let original = self.saved.take()?;
            unsafe { slot.write_volatile(original) };
            Some(false)
        }
    }

    fn is_suppressed(&self) -> bool {
        self.saved.is_some()
    }
}

/// Read-only view of the `CyberpunkVR_Hands_Shared` named file mapping.
struct SharedView {
    handle: HANDLE,
    view: MEMORY_MAPPED_VIEW_ADDRESS,
}

impl SharedView {
    fn open() -> Option<Self> {
        let handle =
            unsafe { OpenFileMappingW(FILE_MAP_READ.0, false, w!("CyberpunkVR_Hands_Shared")) }
                .ok()?;
        let view = unsafe { MapViewOfFile(handle, FILE_MAP_READ, 0, 0, SHARED_BYTES) };
        if view.Value.is_null() {
            let _ = unsafe { CloseHandle(handle) };
            return None;
        }
        Some(Self { handle, view })
    }

    fn read_u32(&self, slot: usize) -> u32 {
        debug_assert!(slot < SHARED_SLOTS);
        unsafe { self.view.Value.cast::<u32>().add(slot).read_volatile() }
    }

    fn read_f32(&self, slot: usize) -> f32 {
        debug_assert!(slot < SHARED_SLOTS);
        unsafe { self.view.Value.cast::<f32>().add(slot).read_volatile() }
    }
}

impl Drop for SharedView {
    fn drop(&mut self) {
        let _ = unsafe { UnmapViewOfFile(self.view) };
        let _ = unsafe { CloseHandle(self.handle) };
    }
}

/// Holds resolved handles and pointers into `cyberpunkvrport.dll` and its shared memory.
#[derive(Default)]
pub struct VrBridge {
    module: Option<HMODULE>,
    stereo_loaded: Option<*const i32>,
    road_curve: Option<*mut i32>,
    shared: Option<SharedView>,
    last_probe: Option<Instant>,
    heartbeat: Heartbeat,
    road_curve_guard: RoadCurveGuard,
    logged_stereo: Option<bool>,
}

// SAFETY: `VrBridge` lives inside `Probe` behind a `Mutex` and is only accessed from the game
// thread (and restored on unload). The raw pointers point into `cyberpunkvrport.dll`'s static
// data segment and are verified against `GetModuleHandleW` before any write.
unsafe impl Send for VrBridge {}

fn module_still_loaded(expected: HMODULE) -> bool {
    unsafe { GetModuleHandleW(w!("cyberpunkvrport.dll")) }.is_ok_and(|current| current == expected)
}

impl VrBridge {
    /// Lazily resolve `cyberpunkvrport.dll` exports and shared-memory view.
    fn probe(&mut self, env: &SdkEnv, now: Instant) {
        if self.module.is_some() && self.shared.is_some() {
            return;
        }
        if self
            .last_probe
            .is_some_and(|at| now.saturating_duration_since(at) < PROBE_EVERY)
        {
            return;
        }
        self.last_probe = Some(now);

        if self.module.is_none()
            && let Ok(module) = unsafe { GetModuleHandleW(w!("cyberpunkvrport.dll")) }
        {
            let stereo_loaded =
                unsafe { GetProcAddress(module, s!("CyberpunkVR_StereoModuleLoaded")) }
                    .map(|p| p as *const () as *const i32);
            let road_curve = unsafe { GetProcAddress(module, s!("CyberpunkVR_WheelRoadCurve")) }
                .map(|p| p as *const () as *mut i32);
            self.module = Some(module);
            self.stereo_loaded = stereo_loaded;
            self.road_curve = road_curve;
            info!(
                env,
                "CyberpunkVR Port detected (stereo_flag={}, road_curve={})",
                stereo_loaded.is_some(),
                road_curve.is_some(),
            );
        }

        if self.module.is_some() && self.shared.is_none() {
            self.shared = SharedView::open();
            if self.shared.is_some() {
                info!(env, "CyberpunkVR_Hands_Shared mapped (read-only)");
            }
        }
    }

    /// Sample CyberpunkVR Port's current state. When `enabled` is false, restores any override
    /// and returns an inactive state.
    pub fn poll(&mut self, env: &SdkEnv, enabled: bool) -> VrState {
        if !enabled {
            self.set_suppress_road_curve(env, false);
            self.heartbeat = Heartbeat::default();
            self.logged_stereo = None;
            return VrState::default();
        }
        let now = Instant::now();
        self.probe(env, now);

        let Some(module) = self.module else {
            return VrState::default();
        };
        if !module_still_loaded(module) {
            self.module = None;
            self.stereo_loaded = None;
            self.road_curve = None;
            self.shared = None;
            self.heartbeat = Heartbeat::default();
            self.logged_stereo = None;
            self.road_curve_guard = RoadCurveGuard::default();
            return VrState::default();
        }

        let stereo_active = self
            .stereo_loaded
            .is_some_and(|ptr| unsafe { ptr.read_volatile() } != 0);
        if self.logged_stereo != Some(stereo_active) {
            self.logged_stereo = Some(stereo_active);
            info!(
                env,
                "CyberpunkVR Port stereo {}",
                if stereo_active { "active" } else { "inactive" }
            );
        }

        let seq = self.shared.as_ref().map(|s| s.read_u32(SLOT_HANDS_SEQLOCK));
        let session_active = self.heartbeat.update(stereo_active, seq, now);
        let (menu_open, weapon_drawn, wheel_armed_mask) = match &self.shared {
            Some(s) if stereo_active => (
                s.read_u32(SLOT_MENU_OPEN) != 0,
                s.read_f32(SLOT_WEAPON_FLAG) > 0.5,
                (s.read_f32(SLOT_WHEEL_ARMED_MASK).max(0.0) as u8) & 0x03,
            ),
            _ => (false, false, 0),
        };

        VrState {
            detected: true,
            stereo_active,
            session_active,
            menu_open,
            weapon_drawn,
            wheel_armed_mask,
            road_curve_suppressed: self.road_curve_guard.is_suppressed(),
        }
    }

    /// Suppress or restore `CyberpunkVR_WheelRoadCurve` in `cyberpunkvrport.dll`.
    /// Returns whether suppression is currently held.
    pub fn set_suppress_road_curve(&mut self, env: &SdkEnv, suppress: bool) -> bool {
        let (Some(module), Some(slot)) = (self.module, self.road_curve) else {
            return false;
        };
        if !module_still_loaded(module) {
            self.road_curve_guard = RoadCurveGuard::default();
            return false;
        }
        if let Some(suppressed) = unsafe { self.road_curve_guard.set(slot, suppress) } {
            info!(
                env,
                "CyberpunkVR_WheelRoadCurve {}",
                if suppressed {
                    "suppressed (0)"
                } else {
                    "restored"
                }
            );
        }
        self.road_curve_guard.is_suppressed()
    }

    /// Restore any VR Port globals we modified (called on `release()` and `Drop`).
    pub fn restore(&mut self) {
        let (Some(module), Some(slot)) = (self.module, self.road_curve) else {
            return;
        };
        if !module_still_loaded(module) {
            self.road_curve_guard = RoadCurveGuard::default();
            return;
        }
        let _ = unsafe { self.road_curve_guard.set(slot, false) };
    }

    /// Concise status line for `Dryverpunk_Status()` when CyberpunkVR Port is detected.
    pub fn status(&self, state: &VrState) -> Option<String> {
        if !state.detected {
            return None;
        }
        Some(format!(
            "vr: {}  xr-active {}  menu {}  road-curve {}{}",
            if state.stereo_active {
                "active"
            } else {
                "loaded (flat)"
            },
            state.session_active,
            state.menu_open,
            if state.road_curve_suppressed {
                "suppressed"
            } else {
                "native"
            },
            if state.wheel_armed_mask != 0 {
                format!("  hand-at-rim {}", state.wheel_armed_mask)
            } else {
                String::new()
            },
        ))
    }
}

impl Drop for VrBridge {
    fn drop(&mut self) {
        self.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heartbeat_requires_advancing_seqlock_and_times_out() {
        let mut hb = Heartbeat::default();
        let t0 = Instant::now();
        // First reading establishes baseline without claiming active yet.
        assert!(!hb.update(true, Some(10), t0));
        // Advancing seqlock marks active.
        assert!(hb.update(true, Some(12), t0 + Duration::from_millis(16)));
        // Same seqlock stays active inside the timeout window.
        assert!(hb.update(true, Some(12), t0 + Duration::from_millis(400)));
        // Stale past HEARTBEAT_TIMEOUT goes inactive.
        assert!(!hb.update(true, Some(12), t0 + Duration::from_millis(600)));
        // Advancing again revives it.
        assert!(hb.update(true, Some(14), t0 + Duration::from_millis(616)));
        // Turning stereo off immediately resets.
        assert!(!hb.update(false, Some(16), t0 + Duration::from_millis(632)));
        // Next stereo-on reading starts fresh.
        assert!(!hb.update(true, Some(16), t0 + Duration::from_millis(648)));
        assert!(hb.update(true, Some(18), t0 + Duration::from_millis(664)));
    }

    #[test]
    fn road_curve_guard_saves_suppresses_and_restores() {
        let mut guard = RoadCurveGuard::default();
        let mut value: i32 = 1;
        let ptr = &raw mut value;

        // Restoring before suppressing is a no-op.
        assert_eq!(unsafe { guard.set(ptr, false) }, None);
        assert_eq!(value, 1);

        // First suppress saves 1 and writes 0.
        assert_eq!(unsafe { guard.set(ptr, true) }, Some(true));
        assert!(guard.is_suppressed());
        assert_eq!(value, 0);

        // Repeated suppress stays quiet and keeps forcing 0 if flipped externally.
        value = 1;
        assert_eq!(unsafe { guard.set(ptr, true) }, None);
        assert_eq!(value, 0);

        // Restore puts back the saved original value.
        assert_eq!(unsafe { guard.set(ptr, false) }, Some(false));
        assert!(!guard.is_suppressed());
        assert_eq!(value, 1);

        // If original was 0, restore puts 0 back cleanly.
        value = 0;
        assert_eq!(unsafe { guard.set(ptr, true) }, Some(true));
        assert_eq!(unsafe { guard.set(ptr, false) }, Some(false));
        assert_eq!(value, 0);
    }

    #[test]
    fn status_line_hidden_without_vr() {
        let bridge = VrBridge::default();
        assert_eq!(bridge.status(&VrState::default()), None);
        let active = VrState {
            detected: true,
            stereo_active: true,
            session_active: true,
            menu_open: false,
            weapon_drawn: false,
            wheel_armed_mask: 2,
            road_curve_suppressed: true,
        };
        let line = bridge.status(&active).unwrap();
        assert!(line.contains("vr: active"));
        assert!(line.contains("xr-active true"));
        assert!(line.contains("road-curve suppressed"));
        assert!(line.contains("hand-at-rim 2"));
    }

    const AUTO: Vector4 = Vector4 {
        x: f32::NAN,
        y: f32::NAN,
        z: 0.0,
        w: 0.0,
    };

    #[test]
    fn fixed_tilt_matches_the_auto_tilt_it_was_seeded_from() {
        let axis = |x, y, z| Vector4 { x, y, z, w: 0.0 };
        let (vr, vu, vf) = (
            axis(1.0, 0.0, 0.0),
            axis(0.0, 0.0, 1.0),
            axis(0.0, 1.0, 0.0),
        );
        let offsets = axis(-0.25, 0.05, 0.1);
        let (yaw, pitch) = auto_tilt(offsets);
        let auto = dash_world_rot(vr, vu, vf, offsets, AUTO);
        let fixed = dash_world_rot(vr, vu, vf, offsets, axis(yaw, pitch, 0.0));
        for (a, b) in [
            (auto.i, fixed.i),
            (auto.j, fixed.j),
            (auto.k, fixed.k),
            (auto.r, fixed.r),
        ] {
            assert!((a - b).abs() < 1e-6, "{auto:?} vs {fixed:?}");
        }
    }

    #[test]
    fn dash_world_rot_faces_driver_and_matches_quad_axes() {
        // Vehicle facing +Y (forward), +X right, +Z up.
        let vr = Vector4 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
            w: 0.0,
        };
        let vu = Vector4 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
            w: 0.0,
        };
        let vf = Vector4 {
            x: 0.0,
            y: 1.0,
            z: 0.0,
            w: 0.0,
        };

        // Centered panel at eye height: straight back along -Y, local +X = -vr, +Y = -vu, +Z = -vf.
        let q0 = dash_world_rot(
            vr,
            vu,
            vf,
            Vector4 {
                x: 0.0,
                y: 0.22,
                z: 0.18,
                w: 0.0,
            },
            AUTO,
        );
        let q0_arr = [
            f64::from(q0.i),
            f64::from(q0.j),
            f64::from(q0.k),
            f64::from(q0.r),
        ];
        let lx = q_rot(q0_arr, [1.0, 0.0, 0.0]);
        let ly = q_rot(q0_arr, [0.0, 1.0, 0.0]);
        let lz = q_rot(q0_arr, [0.0, 0.0, 1.0]);
        assert!((lx[0] - (-1.0)).abs() < 1e-5 && lx[1].abs() < 1e-5 && lx[2].abs() < 1e-5);
        assert!(ly[0].abs() < 1e-5 && ly[1].abs() < 1e-5 && (ly[2] - (-1.0)).abs() < 1e-5);
        assert!(lz[0].abs() < 1e-5 && (lz[1] - (-1.0)).abs() < 1e-5 && lz[2].abs() < 1e-5);

        // Fallback dash mount (-0.25 right, 0 up, 0 fwd): front normal (+Z) points back,
        // right toward driver seat, and upward toward driver eye height.
        let q = dash_world_rot(
            vr,
            vu,
            vf,
            Vector4 {
                x: -0.25,
                y: 0.0,
                z: 0.0,
                w: 0.0,
            },
            AUTO,
        );
        let q_arr = [
            f64::from(q.i),
            f64::from(q.j),
            f64::from(q.k),
            f64::from(q.r),
        ];
        let normal = q_rot(q_arr, [0.0, 0.0, 1.0]);
        let expected = v3_norm([0.25, -0.45, 0.22]);
        for k in 0..3 {
            assert!(
                (normal[k] - expected[k]).abs() < 1e-3,
                "axis {k}: got {} expected {}",
                normal[k],
                expected[k]
            );
        }
    }

    #[test]
    fn local_pose_round_trips_world_transform() {
        // Parent rotated 90 deg about Z (+X -> +Y, +Y -> -X) at (10, 20, 3).
        let parent_pos = Vector4 {
            x: 10.0,
            y: 20.0,
            z: 3.0,
            w: 1.0,
        };
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let parent_rot = Quaternion {
            i: 0.0,
            j: 0.0,
            k: s,
            r: s,
        };
        let world_pos = Vector4 {
            x: 10.0,
            y: 21.0,
            z: 3.5,
            w: 1.0,
        };
        let lp = local_pos(parent_pos, parent_rot, world_pos);
        // +1 in world Y is +1 in parent's local X.
        assert!((lp.x - 1.0).abs() < 1e-5 && lp.y.abs() < 1e-5 && (lp.z - 0.5).abs() < 1e-5);
        assert_eq!(lp.w, 1.0);

        let world_rot = quad_pose([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        let lr = local_rot(parent_rot, world_rot);
        let recomposed = q_norm(q_mul(
            [
                f64::from(parent_rot.i),
                f64::from(parent_rot.j),
                f64::from(parent_rot.k),
                f64::from(parent_rot.r),
            ],
            [
                f64::from(lr.i),
                f64::from(lr.j),
                f64::from(lr.k),
                f64::from(lr.r),
            ],
        ));
        let dot = (recomposed.i * world_rot.i
            + recomposed.j * world_rot.j
            + recomposed.k * world_rot.k
            + recomposed.r * world_rot.r)
            .abs();
        assert!((dot - 1.0).abs() < 1e-5, "dot={dot}");
    }
}
