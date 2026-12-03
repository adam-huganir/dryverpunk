//! CyberpunkVR Port: whether its stereo is on, and the car-attached 3D HUD it lets the HUD
//! script mount (`crate::vr` does the work).

use std::sync::atomic::{AtomicBool, Ordering};

use red4ext_rs::PluginOps;
use red4ext_rs::log::info;
use red4ext_rs::types::{CName, EntityId, IScriptable, Ref};
use red4ext_rs_bindings::{Entity, IComponent, InkWidget};

use crate::Dryverpunk;
use crate::game::types::Vector4;
use crate::vr;

/// Whether CyberpunkVR Port stereo is currently active (`Dryverpunk_VrActive`).
pub static VR_ACTIVE: AtomicBool = AtomicBool::new(false);

/// `Dryverpunk_VrActive() -> Bool`: true while CyberpunkVR Port stereo is active.
pub fn vr_active() -> bool {
    VR_ACTIVE.load(Ordering::Relaxed)
}

/// `Dryverpunk_VrDashSpawn(pos: Vector4, rot: Quaternion) -> EntityID`: spawns a car-attached
/// 3D VR dash HUD surface (`vrport\ui\vr_menu.ent`) through CyberpunkVR Port.
pub fn vr_dash_spawn(pos: Vector4, rot: vr::Quaternion) -> EntityId {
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
pub fn vr_dash_entity(id: EntityId) -> Ref<Entity> {
    vr::dash_entity(id)
}

/// `Dryverpunk_VrDashAttach(entity: ref<IScriptable>, parent: ref<IScriptable>, slot: CName) -> Bool`:
/// attaches the VR dash entity directly to a vehicle slot/component in the engine's transform graph.
pub fn vr_dash_attach(entity: Ref<IScriptable>, parent: Ref<IScriptable>, slot: CName) -> bool {
    let ok = vr::dash_attach(entity, parent, slot);
    if ok {
        info!(Dryverpunk::env(), "VR dash HUD attached to vehicle slot");
    }
    ok
}

/// `Dryverpunk_VrDashDespawn(entity: ref<IScriptable>, id: EntityID)`: detaches and deletes the VR dash entity.
pub fn vr_dash_despawn(entity: Ref<IScriptable>, id: EntityId) {
    if !entity.is_null() || id.is_defined() {
        vr::dash_despawn(entity, id);
        info!(Dryverpunk::env(), "VR dash HUD despawned");
    }
}

/// `Dryverpunk_VrDashCleanupAll()`: deletes any lingering `DryverpunkHud`-tagged VR dash entities.
pub fn vr_dash_cleanup_all() {
    vr::dash_cleanup_all();
}

/// `Dryverpunk_VrDashSurfaceReady(component: ref<IComponent>, root: ref<inkWidget>) -> Bool`:
/// true once CyberpunkVR Port's `MenuSurface` has finished the first GPU ink paint.
pub fn vr_dash_surface_ready(component: Ref<IComponent>, root: Ref<InkWidget>) -> bool {
    vr::dash_surface_ready(component, root)
}

/// `Dryverpunk_VrDashWorldRot(vehRight, vehUp, vehFwd, offsets) -> Quaternion`: computes the
/// world orientation of the 3D dash quad angled toward the driver's seat.
pub fn vr_dash_world_rot(
    veh_right: Vector4,
    veh_up: Vector4,
    veh_fwd: Vector4,
    offsets: Vector4,
) -> vr::Quaternion {
    vr::dash_world_rot(veh_right, veh_up, veh_fwd, offsets)
}

/// `Dryverpunk_VrDashLocalPos(parentPos, parentRot, worldPos) -> Vector4`: transforms a world
/// position into the parent slot's local space.
pub fn vr_dash_local_pos(
    parent_pos: Vector4,
    parent_rot: vr::Quaternion,
    world_pos: Vector4,
) -> Vector4 {
    vr::local_pos(parent_pos, parent_rot, world_pos)
}

/// `Dryverpunk_VrDashLocalRot(parentRot, worldRot) -> Quaternion`: transforms a world
/// orientation into the parent slot's local space.
pub fn vr_dash_local_rot(parent_rot: vr::Quaternion, world_rot: vr::Quaternion) -> vr::Quaternion {
    vr::local_rot(parent_rot, world_rot)
}
