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
use red4ext_rs::types::Ref;
use red4ext_rs::{SdkEnv, call};
use red4ext_rs_bindings::InkWidget;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Memory::{
    FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile,
};
use windows::core::{s, w};

use crate::vehicle_input::Vector4;

/// Lock-to-lock cabin steering wheel rotation shipped by CyberpunkVR Port's animation archive
/// (±162.5° = 325°, `mulFactor = 2.5` over the vanilla ±65°; docs/tasks/07-ingame-wheel-lock-to-lock.md).
pub const VR_CABIN_LOCK_DEG: f32 = 325.0;
/// Linear and cubic coefficients of CyberpunkVR Port's car cabin wheel animation curve
/// (`cabin_deg(n) = 112.375 * n + 50.125 * n^3`, summing to `162.5°` at `n = 1`).
pub const VR_CABIN_LINEAR_DEG: f32 = 112.375;
pub const VR_CABIN_CUBIC_DEG: f32 = 50.125;
pub const VR_CABIN_HALF_LOCK_DEG: f32 = VR_CABIN_LINEAR_DEG + VR_CABIN_CUBIC_DEG;

/// The normalized `TurnX` input (-1..1) that places CyberpunkVR Port's car cabin steering
/// wheel at `degrees` (clamped to ±162.5°), inverting `112.375 * n + 50.125 * n^3`.
///
/// The curve is strictly monotonic with slope ≥ 112.375° per unit everywhere, so 4 Newton
/// iterations from the linear guess converge well within 1e-5 with smooth finite slope at 0°.
pub fn cabin_input_for_angle(degrees: f32) -> f32 {
    if !degrees.is_finite() || degrees == 0.0 {
        return 0.0;
    }
    let target = degrees.abs().min(VR_CABIN_HALF_LOCK_DEG);
    let mut n = target / VR_CABIN_HALF_LOCK_DEG;
    for _ in 0..4 {
        let err = VR_CABIN_LINEAR_DEG * n + VR_CABIN_CUBIC_DEG * n * n * n - target;
        let deriv = VR_CABIN_LINEAR_DEG + 3.0 * VR_CABIN_CUBIC_DEG * n * n;
        n -= err / deriv;
    }
    n.clamp(0.0, 1.0).copysign(degrees)
}

/// Forward a 3D world point to CyberpunkVR Port's `VRWorldMarkerScreenPoint(Vector4) -> Vector4`
/// native. Returns `(ndc_x, ndc_y [y down], depth, 1.0)` when valid, or `w = 0.0` if VR Port
/// is absent, the point is behind the UI camera, or the native isn't registered.
pub fn project_world_point(world: Vector4) -> Vector4 {
    call!("VRWorldMarkerScreenPoint" (world) -> Vector4).unwrap_or_default()
}

/// Forward a widget and world point to CyberpunkVR Port's
/// `VRWorldMarkerAnchor(handle:inkWidget, Vector4)` native so VR Port's world-marker shader
/// lifts the widget into true 3D stereo depth (`w = 1.0` lifted, `0.0` flat/unpinned, `-1.0`
/// hidden). Silently no-ops if VR Port isn't loaded.
pub fn anchor_widget(widget: Ref<InkWidget>, world: Vector4) {
    if widget.is_null() {
        return;
    }
    let _ = call!("VRWorldMarkerAnchor" (widget, world) -> ());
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
    fn cabin_input_inverts_vr_cubic_smoothly() {
        assert_eq!(cabin_input_for_angle(0.0), 0.0);
        assert_eq!(cabin_input_for_angle(f32::NAN), 0.0);
        for deg in [
            -162.5_f32, -90.0, -45.0, -15.0, -5.0, -1.0, -0.5, 0.5, 1.0, 5.0, 15.0, 45.0, 90.0,
            162.5,
        ] {
            let n = cabin_input_for_angle(deg);
            let a = n.abs();
            let cabin_deg = (VR_CABIN_LINEAR_DEG * a + VR_CABIN_CUBIC_DEG * a * a * a).copysign(n);
            assert!(
                (cabin_deg - deg).abs() < 1e-3,
                "deg={deg} -> n={n} -> cabin={cabin_deg}"
            );
        }
        // Beyond full lock clamps cleanly to ±1.
        assert_eq!(cabin_input_for_angle(220.0), 1.0);
        assert_eq!(cabin_input_for_angle(-220.0), -1.0);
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
}
