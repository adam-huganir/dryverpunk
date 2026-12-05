// The car-attached 3D VR dash HUD (docs/using/vr-compatibility.md): a transparent
// WorldWidgetComponent quad (CyberpunkVR Port's vrport\ui\vr_menu.ent) spawned through the
// plugin's VrDash natives and attached to the car's transform hierarchy, so it rides with the dash
// with no script lag. The HUD system (hud.reds) builds its widgets into the quad's canvas.

public class DryverpunkVrDash extends IScriptable {
    let hud: wref<DryverpunkHudSystem>;
    let id: EntityID;
    let entity: wref<Entity>;
    let rootComp: wref<IPlacedComponent>;
    let display: wref<MeshComponent>;
    let uiComp: wref<IWorldWidgetComponent>;
    let widgetRoot: wref<inkCompoundWidget>;
    let vehicleId: EntityID;
    let attached: Bool;
    let displayOn: Bool;
    let poseApplied: Bool;
    let right: Float;
    let up: Float;
    let fwd: Float;
    let yaw: Float;
    let pitch: Float;
    let scale: Float;
    let editText: ref<inkText>;
    let spawnWait: Int32;
    let readyWait: Int32;

    public static func Create(hud: ref<DryverpunkHudSystem>) -> ref<DryverpunkVrDash> {
        let dash = new DryverpunkVrDash();
        dash.hud = hud;
        return dash;
    }

    // Despawns the quad (and clears the HUD's widgets in it), ready to spawn again.
    public func Teardown() -> Void {
        if IsDefined(this.hud) { this.hud.ClearWorldStack(); }
        if IsDefined(this.entity) || EntityID.IsDefined(this.id) {
            Dryverpunk_VrDashDespawn(this.entity, this.id);
        }
        this.id = new EntityID();
        this.entity = null;
        this.rootComp = null;
        this.display = null;
        this.uiComp = null;
        this.widgetRoot = null;
        this.editText = null;
        this.vehicleId = new EntityID();
        this.attached = false;
        this.displayOn = false;
        this.poseApplied = false;
        this.spawnWait = 0;
        this.readyWait = 0;
    }

    // Finds a slot on `vehicle` that rides with the cabin but not the steering wheel, so the 3D
    // dash HUD moves in the engine's own transform pass: the driver's seat in OccupantSlots,
    // else the body's root bone (Base in vehicle_slots), else the Chassis component.
    private func ResolveVehicleAttachParent(
        vehicle: wref<VehicleObject>,
        out parentComp: ref<IComponent>,
        out slotName: CName,
        out parentPos: Vector4,
        out parentRot: Quaternion
    ) -> Bool {
        if this.TrySlot(vehicle, n"OccupantSlots", n"seat_front_left", parentComp, slotName, parentPos, parentRot)
            || this.TrySlot(vehicle, n"vehicle_slots", n"Base", parentComp, slotName, parentPos, parentRot) {
            return true;
        }
        let chassis = vehicle.FindComponentByName(n"Chassis") as IPlacedComponent;
        if IsDefined(chassis) {
            parentComp = chassis;
            slotName = n"None";
            parentPos = vehicle.GetWorldPosition();
            parentRot = vehicle.GetWorldOrientation();
            return true;
        }
        return false;
    }

    private func TrySlot(
        vehicle: wref<VehicleObject>,
        component: CName,
        slot: CName,
        out parentComp: ref<IComponent>,
        out slotName: CName,
        out parentPos: Vector4,
        out parentRot: Quaternion
    ) -> Bool {
        let slots = vehicle.FindComponentByName(component) as SlotComponent;
        let wt: WorldTransform;
        if !IsDefined(slots) || !slots.GetSlotTransform(slot, wt) { return false; }
        parentComp = slots;
        slotName = slot;
        parentPos = WorldPosition.ToVector4(WorldTransform.GetWorldPosition(wt));
        parentRot = WorldTransform.GetOrientation(wt);
        return true;
    }

    private func ComputeWorldPose(
        player: ref<PlayerPuppet>,
        vehicle: wref<VehicleObject>,
        rightOff: Float,
        upOff: Float,
        fwdOff: Float,
        tilt: Vector4,
        out worldPos: Vector4,
        out worldRot: Quaternion
    ) -> Bool {
        let basePos: Vector4;
        let slots = vehicle.FindComponentByName(n"vehicle_slots") as SlotComponent;
        let slotTransform: WorldTransform;
        if IsDefined(slots) && slots.GetSlotTransform(n"steering_wheel", slotTransform) {
            basePos = WorldPosition.ToVector4(WorldTransform.GetWorldPosition(slotTransform));
        } else if IsDefined(player) {
            // Fallback for motorcycles / vehicles without a steering_wheel slot: above the bars.
            basePos = player.GetWorldPosition()
                + vehicle.GetWorldUp() * 1.15
                + vehicle.GetWorldForward() * 0.45;
        } else {
            return false;
        }
        let vr = vehicle.GetWorldRight();
        let vu = vehicle.GetWorldUp();
        let vf = vehicle.GetWorldForward();
        worldPos = basePos + vr * rightOff + vu * upOff + vf * fwdOff;
        worldPos.W = 1.0;
        worldRot = Dryverpunk_VrDashWorldRot(vr, vu, vf, new Vector4(rightOff, upOff, fwdOff, 0.0), tilt);
        return true;
    }

    // Spawns and attaches a true 3D WorldWidgetComponent (vrport\ui\vr_menu.ent) to the vehicle's
    // transform hierarchy so it rides with the dashboard with zero script lag or speed scaling.
    // Returns true once the HUD's widgets are built inside the 3D surface to receive live telemetry.
    public func Ensure(player: ref<PlayerPuppet>, vehicle: wref<VehicleObject>) -> Bool {
        if !IsDefined(vehicle) {
            this.Teardown();
            return false;
        }
        if EntityID.IsDefined(this.id) && this.vehicleId != vehicle.GetEntityID() {
            this.Teardown();
        }
        let adjRight = Dryverpunk_Hud_Get(DryverpunkHudValue.VrDashRight);
        let adjUp = Dryverpunk_Hud_Get(DryverpunkHudValue.VrDashUp);
        let adjFwd = Dryverpunk_Hud_Get(DryverpunkHudValue.VrDashForward);
        if !Dryverpunk_Known(adjRight) { adjRight = 0.0; }
        if !Dryverpunk_Known(adjUp) { adjUp = 0.0; }
        if !Dryverpunk_Known(adjFwd) { adjFwd = 0.0; }
        // The car's mount, with the Mod Settings fine adjustments on top.
        let record = vehicle.GetRecordID();
        let bike = IsDefined(vehicle as BikeObject);
        let mount = Dryverpunk_VrDashMount(record, bike);
        let tilt = Dryverpunk_VrDashTilt(record, bike);
        let rightOff = mount.X + adjRight;
        let upOff = mount.Y + adjUp;
        let fwdOff = mount.Z + adjFwd;

        let worldPos: Vector4;
        let worldRot: Quaternion;
        if !this.ComputeWorldPose(player, vehicle, rightOff, upOff, fwdOff, tilt, worldPos, worldRot) {
            return false;
        }

        if !EntityID.IsDefined(this.id) {
            this.id = Dryverpunk_VrDashSpawn(worldPos, worldRot);
            if !EntityID.IsDefined(this.id) {
                return false;
            }
            this.vehicleId = vehicle.GetEntityID();
            this.spawnWait = 0;
            return false;
        }

        if !IsDefined(this.entity) {
            this.entity = Dryverpunk_VrDashEntity(this.id);
            if !IsDefined(this.entity) {
                this.spawnWait += 1;
                if this.spawnWait > 180 {
                    this.Teardown();
                }
                return false;
            }
        } else if this.attached && !this.entity.IsAttached() {
            this.Teardown();
            return false;
        }

        if !IsDefined(this.display) {
            this.display = this.entity.FindComponentByName(n"display") as MeshComponent;
            if !IsDefined(this.display) { return false; }
            this.scale = 0.0;
        }
        if AbsF(mount.W - this.scale) > 0.0005 {
            this.display.visualScale = new Vector3(DryverpunkVrDashQuadW() * mount.W, DryverpunkVrDashQuadH() * mount.W, 1.0);
            this.scale = mount.W;
        }
        if !IsDefined(this.rootComp) {
            let placeholder = this.entity.FindComponentByName(n"entPlaceholderComponent") as IPlacedComponent;
            if IsDefined(placeholder) {
                this.rootComp = placeholder;
            } else {
                this.rootComp = this.display;
            }
        }
        if !IsDefined(this.uiComp) {
            this.uiComp = this.entity.FindComponentByName(n"vrp_menu_ui") as IWorldWidgetComponent;
            if !IsDefined(this.uiComp) { return false; }
        }
        this.uiComp.glitchValue = 0.0;

        if !IsDefined(this.widgetRoot) {
            let root = this.uiComp.GetWidget() as inkCompoundWidget;
            if !IsDefined(root) { return false; }
            root.SetTintColor(new HDRColor(1.0, 1.0, 1.0, 1.0));
            root.SetVisible(true);
            root.SetOpacity(1.0);
            this.widgetRoot = root;
        }

        let parentComp: ref<IComponent>;
        let slotName: CName;
        let parentPos: Vector4;
        let parentRot: Quaternion;
        let haveParent = this.ResolveVehicleAttachParent(vehicle, parentComp, slotName, parentPos, parentRot);
        if !this.attached {
            if !haveParent { return false; }
            if !Dryverpunk_VrDashAttach(this.entity, parentComp, slotName) {
                return false;
            }
            this.attached = true;
            this.poseApplied = false;
        }

        let offsetChanged = !this.poseApplied
            || AbsF(rightOff - this.right) > 0.0005
            || AbsF(upOff - this.up) > 0.0005
            || AbsF(fwdOff - this.fwd) > 0.0005
            || DryverpunkVrDashAngleChanged(tilt.X, this.yaw)
            || DryverpunkVrDashAngleChanged(tilt.Y, this.pitch);
        if offsetChanged && haveParent && IsDefined(this.rootComp) {
            let localPos = Dryverpunk_VrDashLocalPos(parentPos, parentRot, worldPos);
            let localRot = Dryverpunk_VrDashLocalRot(parentRot, worldRot);
            this.rootComp.SetLocalTransform(localPos, localRot);
            this.right = rightOff;
            this.up = upOff;
            this.fwd = fwdOff;
            this.yaw = tilt.X;
            this.pitch = tilt.Y;
            this.poseApplied = true;
        }
        this.UpdateEditText();

        if !IsDefined(this.hud) || !this.hud.EnsureWorldStack(this.widgetRoot) {
            return false;
        }

        if !this.displayOn {
            this.readyWait += 1;
            if Dryverpunk_VrDashSurfaceReady(this.uiComp, this.widgetRoot) || this.readyWait > 30 {
                this.display.Toggle(true);
                this.displayOn = true;
            }
        }
        return true;
    }

    // The debug build's mount editor readout, along the top of the panel while edit mode is on.
    private func UpdateEditText() -> Void {
        let text = Dryverpunk_VrDashEditText();
        if StrLen(text) == 0 {
            if IsDefined(this.editText) { this.editText.SetVisible(false); }
            return;
        }
        if !IsDefined(this.editText) {
            let label = DryverpunkReadout(n"dryverpunk_vr_dash_edit", 64);
            // The game's UI font: the readout font has no lowercase for record names.
            label.SetFontFamily("base\\gameplay\\gui\\fonts\\raj\\raj.inkfontfamily");
            label.SetAnchor(inkEAnchor.TopCenter);
            label.SetAnchorPoint(new Vector2(0.5, 0.0));
            label.SetHorizontalAlignment(textHorizontalAlignment.Center);
            label.SetMargin(new inkMargin(0.0, 24.0, 0.0, 0.0));
            label.SetTintColor(new HDRColor(1.0, 0.85, 0.2, 1.0));
            label.Reparent(this.widgetRoot);
            this.editText = label;
        }
        this.editText.SetText(text);
        this.editText.SetVisible(true);
    }
}

// Whether a mount angle changed: NaN (automatic) only equals NaN.
func DryverpunkVrDashAngleChanged(now: Float, applied: Float) -> Bool {
    let nowAuto = now != now;
    let appliedAuto = applied != applied;
    if nowAuto || appliedAuto { return !(nowAuto && appliedAuto); }
    return AbsF(now - applied) > 0.005;
}
