// Dryverpunk HUD (docs/tasks/11-hud-widgets.md): a stack in the bottom right of the screen, left
// of the weapon panel: the game's own autodrive steering wheel icon turned with the rim, with the
// indicator lights and gear beside it, then the tachometer, the pedals and the force feedback
// cue. Drawn with ink widgets on the HUD layer, or on a car-attached panel in VR. Values come
// from the plugin each frame (Dryverpunk_Hud); which parts show and the scale are plugin
// settings (hud.*).
//
// Needs Codeware (the HUD layer: GameInstance.GetInkSystem, inkWidget.Reparent). Installed by
// `task deploy` to r6/scripts/dryverpunk/. The other files: the natives and the Hud indices
// (natives.reds), sizes and positions (hud_layout.reds), widget helpers (widgets.reds), what the
// script tells the plugin each frame (plugin_bridge.reds) and the VR dash (vr_dash.reds).

// Runs the HUD every frame through the delay system. `generation` is the system's when this
// was scheduled, so a callback left queued from before a detach ends its chain.
public class DryverpunkHudTick extends DelayCallback {
    public let hud: wref<DryverpunkHudSystem>;
    public let generation: Int32;

    public func Call() -> Void {
        if IsDefined(this.hud) { this.hud.Tick(this.generation); }
    }
}

public class DryverpunkHudSystem extends ScriptableSystem {
    let running: Bool;
    let generation: Int32;
    let stack: ref<inkCanvas>;
    let wheel: ref<inkImage>;
    let tach: ref<inkCanvas>;
    let tachBars: array<ref<inkRectangle>>;
    let gearText: ref<inkText>;
    let modeText: ref<inkText>;
    let cueText: ref<inkText>;
    let checkEngine: ref<inkImage>;
    let headlights: ref<inkImage>;
    let parkingBrake: ref<inkImage>;
    let autoDrive: ref<inkImage>;
    let flatTire: ref<inkText>;
    let pedalFills: array<ref<inkRectangle>>;
    let pedals: ref<inkCanvas>;
    let cueBox: ref<inkCanvas>;
    // The widgets are in the VR dash's canvas, not on the HUD layer.
    let stackInWorld: Bool;
    let vrDash: ref<DryverpunkVrDash>;
    // Frames in a row the dash HUD hasn't mounted, and whether it gave up for this drive (a
    // VR Port build without the spawn natives, or a template that won't load): the flat HUD
    // shows instead until the player leaves the car.
    let vrDashFailed: Int32;
    let vrDashGaveUp: Bool;
    // The Widgets bits the layout was made for, plus 1 (0: not laid out).
    let parts: Int32;

    private func OnPlayerAttach(request: ref<PlayerAttachRequest>) -> Void {
        Dryverpunk_VrDashCleanupAll();
        if !this.running {
            this.running = true;
            this.Schedule();
        }
    }

    private func OnPlayerDetach(request: ref<PlayerDetachRequest>) -> Void {
        this.running = false;
        this.generation += 1;
        this.Dash().Teardown();
        Dryverpunk_VrDashCleanupAll();
        this.ClearWidgets();
    }

    private func Dash() -> ref<DryverpunkVrDash> {
        if !IsDefined(this.vrDash) { this.vrDash = DryverpunkVrDash.Create(this); }
        return this.vrDash;
    }

    private func ClearWidgets() -> Void {
        if IsDefined(this.stack) {
            this.stack.SetVisible(false);
            let parent = this.stack.GetParentWidget() as inkCompoundWidget;
            if IsDefined(parent) { parent.RemoveChild(this.stack); }
        }
        this.stack = null;
        this.stackInWorld = false;
        this.wheel = null;
        this.tach = null;
        ArrayClear(this.tachBars);
        this.gearText = null;
        this.modeText = null;
        this.cueText = null;
        this.checkEngine = null;
        this.headlights = null;
        this.parkingBrake = null;
        this.autoDrive = null;
        this.flatTire = null;
        ArrayClear(this.pedalFills);
        this.pedals = null;
        this.cueBox = null;
        this.parts = 0;
    }

    // The VR dash is going away: drop the widgets built into its canvas.
    public func ClearWorldStack() -> Void {
        if this.stackInWorld {
            this.ClearWidgets();
        }
    }

    // The VR dash's canvas `root` is ready: build the widgets into it unless they already are.
    public func EnsureWorldStack(root: ref<inkCompoundWidget>) -> Bool {
        if !this.stackInWorld || !IsDefined(this.stack) {
            this.ClearWidgets();
            return this.BuildInto(root, true);
        }
        return true;
    }

    private func Schedule() {
        let tick = new DryverpunkHudTick();
        tick.hud = this;
        tick.generation = this.generation;
        GameInstance.GetDelaySystem(this.GetGameInstance()).DelayCallback(tick, 0.0, false);
    }

    public func Tick(generation: Int32) {
        if !this.running || generation != this.generation { return; }
        this.Update();
        this.Schedule();
    }

    private func BuildFlat() -> Bool {
        let layer = GameInstance.GetInkSystem().GetLayer(n"inkHUDLayer");
        if !IsDefined(layer) { return false; }
        let root = layer.GetVirtualWindow();
        if !IsDefined(root) { return false; }
        return this.BuildInto(root, false);
    }

    // Builds the HUD widget tree directly inside `parent` (either flat `inkHUDLayer` or the
    // car-attached 3D `WorldWidgetComponent` 3200 x 1600 canvas) so widgets never cross layers.
    private func BuildInto(parent: ref<inkCompoundWidget>, inWorld: Bool) -> Bool {
        if !IsDefined(parent) { return false; }

        let box = new inkCanvas();
        box.SetName(n"dryverpunk_hud");
        box.SetSize(Vector2(DryverpunkBoxWidth(), DryverpunkBoxHeight(15)));
        if inWorld {
            box.SetAnchor(inkEAnchor.TopLeft);
            box.SetAnchorPoint(Vector2(0.5, 0.5));
            box.SetRenderTransformPivot(Vector2(0.5, 0.5));
            box.SetMargin(inkMargin(1600.0, 800.0, 0.0, 0.0));
        } else {
            // Bottom right, left of the weapon panel and below the driving key hints; scaled
            // from that corner (hud.scale), so a larger HUD grows up and to the left.
            box.SetAnchor(inkEAnchor.BottomRight);
            box.SetAnchorPoint(Vector2(1.0, 1.0));
            box.SetRenderTransformPivot(Vector2(1.0, 1.0));
            box.SetMargin(inkMargin(0.0, 0.0, DryverpunkFlatRightMargin(), DryverpunkFlatBottomMargin()));
        }
        box.SetVisible(false);
        box.Reparent(parent);
        this.stack = box;
        this.stackInWorld = inWorld;
        let back = DryverpunkFrame(n"dryverpunk_box", n"cont_neo_01");
        back.SetAnchor(inkEAnchor.Fill);
        back.SetNineSliceScale(true);
        back.SetNineSliceGrid(inkMargin(32.0, 16.0, 16.0, 16.0));
        back.Reparent(box);

        // The stack: the widgets go below the wheel as more children of this panel.
        let stack = new inkVerticalPanel();
        stack.SetName(n"dryverpunk_stack");
        stack.SetAnchor(inkEAnchor.TopLeft);
        stack.SetMargin(inkMargin(DryverpunkBoxSidePad(), DryverpunkBoxPad(), 0.0, 0.0));
        stack.Reparent(box);

        let head = this.BuildHead(stack);
        this.BuildTach(stack);
        this.BuildIndicators(head);
        this.BuildGear(head);
        this.BuildPedals(stack);
        this.BuildCue(stack);
        return true;
    }

    // The top row: the indicators, the wheel and the gear. Returns the row, for the
    // indicators and the gear.
    private func BuildHead(stack: ref<inkVerticalPanel>) -> ref<inkCanvas> {
        let head = new inkCanvas();
        head.SetName(n"dryverpunk_head");
        // Extra 20 below the wheel.
        head.SetSize(Vector2(DryverpunkHeadWidth(), DryverpunkRowHeight()));
        head.SetHAlign(inkEHorizontalAlign.Center);
        head.Reparent(stack);

        let image = DryverpunkImage(n"dryverpunk_wheel", r"base\\gameplay\\gui\\widgets\\autodrive\\autodrive.inkatlas", n"wheel");
        // The icon is 62 wide x 42 tall, scaled to DryverpunkWheelWidth.
        image.SetSize(Vector2(DryverpunkWheelWidth(), DryverpunkWheelHeight()));
        image.SetRenderTransformPivot(Vector2(0.5, 0.5));
        image.SetMargin(inkMargin(DryverpunkIndicatorsWidth() + 3.0, 0.0, 0.0, 0.0));
        image.Reparent(head);
        this.wheel = image;
        return head;
    }

    // Tachometer: the bars_10_l_cont container (flipped horizontally so its slope rises to
    // the right like the bars) with 32 rectangles shaped like the bars of bars_10_l_mask,
    // dim, and opaque when lit. (An inkMask with that part as the mask crashes the game
    // when the HUD is built: "Can only FlushCounter() from the main thread".)
    private func BuildTach(stack: ref<inkVerticalPanel>) {
        this.tach = new inkCanvas();
        this.tach.SetName(n"dryverpunk_tach");
        this.tach.SetSize(Vector2(DryverpunkGaugeWidth(), DryverpunkTachHeight()));
        this.tach.SetMargin(inkMargin(0.0, 10.0, 0.0, 0.0));
        this.tach.SetHAlign(inkEHorizontalAlign.Center);
        this.tach.Reparent(stack);
        let cont = DryverpunkFrame(n"dryverpunk_tach_container", n"bars_10_l_cont");
        cont.SetSize(Vector2(DryverpunkGaugeWidth(), DryverpunkTachHeight()));
        cont.SetBrushMirrorType(inkBrushMirrorType.Horizontal);
        cont.Reparent(this.tach);
        let offY = (DryverpunkTachHeight() - DryverpunkTachBarsHeight()) / 2.0;
        let i = 0;
        while i < DryverpunkTachBarCount() {
            let bar = new inkRectangle();
            bar.SetAnchor(inkEAnchor.TopLeft);
            let h = DryverpunkTachBarH(i);
            bar.SetMargin(inkMargin(DryverpunkTachBarX(i), offY + DryverpunkTachBarsHeight() - h, 0.0, 0.0));
            bar.SetSize(Vector2(DryverpunkTachBarW(), h));
            bar.SetOpacity(0.25);
            bar.Reparent(this.tach);
            ArrayPush(this.tachBars, bar);
            i += 1;
        }

        // The RPM label in the tach's top left corner, over the container's low end where the
        // bars are short.
        let rpmLabel = DryverpunkReadout(n"dryverpunk_tach_label", 28);
        rpmLabel.SetAnchor(inkEAnchor.TopLeft);
        rpmLabel.SetMargin(inkMargin(8.0, 2.0, 0.0, 0.0));
        rpmLabel.SetText("RPM");
        rpmLabel.Reparent(this.tach);
    }

    // The indicator lights, left of the wheel: a frame with room for 2 x 2 lights, each a small
    // icon shown when it applies: the check engine light (top left), the headlights (top right:
    // white on low beams, blue on high beams), the parking brake and auto drive (second row),
    // and FLAT across the third row.
    private func BuildIndicators(head: ref<inkCanvas>) {
        let frame = DryverpunkFrame(n"dryverpunk_indicators", n"cont_px_01");
        frame.SetMargin(inkMargin(0.0, 4.0, 0.0, 0.0));
        frame.SetSize(Vector2(DryverpunkFrameSize(), DryverpunkFrameHeight()));
        frame.Reparent(head);
        this.checkEngine = DryverpunkLight(n"dryverpunk_check_engine", n"px_ic_l_23", 0, 75.0 / 115.0);
        this.checkEngine.SetTintColor(DryverpunkAmber());
        this.checkEngine.Reparent(head);
        this.headlights = DryverpunkLight(n"dryverpunk_headlights", n"service_s_044", 1, 24.0 / 26.0);
        this.headlights.Reparent(head);
        this.parkingBrake = DryverpunkLight(n"dryverpunk_parking_brake", n"service_s_051", 2, 40.0 / 39.0);
        this.parkingBrake.SetTintColor(DryverpunkRed());
        this.parkingBrake.Reparent(head);
        this.autoDrive = DryverpunkLight(n"dryverpunk_auto_drive", n"service_s_036", 3, 37.0 / 35.0);
        this.autoDrive.SetTintColor(DryverpunkCyan());
        this.autoDrive.Reparent(head);
        // The third row, both slots wide: FLAT in amber when a tire is flat (the game's own
        // HasFlatTire check), centered on the frame, on the row's middle.
        let tire = DryverpunkReadout(n"dryverpunk_flat_tire", 20);
        DryverpunkCenterAt(tire, DryverpunkFrameSize() / 2.0, DryverpunkLightY(4) + DryverpunkLightSize() / 2.0, DryverpunkHeadWidth(), DryverpunkRowHeight());
        tire.SetTintColor(DryverpunkAmber());
        tire.Reparent(head);
        this.flatTire = tire;
    }

    // The gear's frame, right of the wheel: the indicators' frame mirrored, with the gear
    // centered in it, and under it a word (`DryverpunkGearLabel`), mostly AUTO or MANUAL. MANUAL is a
    // little wider than the 68-unit frame; it centers on the frame and spills into the box's
    // side padding and the wheel's empty margin, so the box stays the size it is.
    private func BuildGear(head: ref<inkCanvas>) {
        let gearFrame = DryverpunkFrame(n"dryverpunk_gear_frame", n"cont_px_01");
        gearFrame.SetMargin(inkMargin(DryverpunkHeadWidth() - DryverpunkFrameSize(), 4.0, 0.0, 0.0));
        gearFrame.SetSize(Vector2(DryverpunkFrameSize(), DryverpunkFrameHeight()));
        gearFrame.SetBrushMirrorType(inkBrushMirrorType.Horizontal);
        gearFrame.Reparent(head);
        let centerX = DryverpunkHeadWidth() - DryverpunkFrameSize() / 2.0;
        let gear = DryverpunkReadout(n"dryverpunk_gear", 40);
        DryverpunkCenterAt(gear, centerX, 4.0 + DryverpunkGearY(), DryverpunkHeadWidth(), DryverpunkRowHeight());
        gear.Reparent(head);
        this.gearText = gear;
        let mode = DryverpunkReadout(n"dryverpunk_gear_mode", 20);
        DryverpunkCenterAt(mode, centerX, 4.0 + DryverpunkModeY(), DryverpunkHeadWidth(), DryverpunkRowHeight());
        mode.Reparent(head);
        this.modeText = mode;
    }

    // Pedals: the tach's meter (the dimmed rpm_empty strip with solid lit bars), turned to
    // stand up and shrunk, once each for clutch, brake and throttle; filling from the bottom.
    private func BuildPedals(stack: ref<inkVerticalPanel>) {
        let pedals = new inkCanvas();
        pedals.SetName(n"dryverpunk_pedals");
        pedals.SetSize(Vector2(DryverpunkPedalsWidth(), DryverpunkPedalHeight()));
        pedals.SetMargin(inkMargin(0.0, 16.0, 0.0, 0.0));
        pedals.SetHAlign(inkEHorizontalAlign.Center);
        pedals.Reparent(stack);
        this.pedals = pedals;
        let j = 0;
        while j < 3 {
            let x = Cast<Float>(j) * (DryverpunkPedalWidth() + DryverpunkPedalGap());
            let strip = DryverpunkImage(n"dryverpunk_pedal_strip", r"base\\gameplay\\gui\\widgets\\vehicle\\vcar\\car_hud.inkatlas", n"rpm_empty");
            // The strip's own box is PedalHeight wide and PedalWidth tall; turned a quarter
            // turn counterclockwise about its center it fills the PedalWidth x PedalHeight slot
            // with its first bar at the bottom.
            strip.SetSize(Vector2(DryverpunkPedalHeight(), DryverpunkPedalWidth()));
            strip.SetMargin(inkMargin(x + (DryverpunkPedalWidth() - DryverpunkPedalHeight()) / 2.0, (DryverpunkPedalHeight() - DryverpunkPedalWidth()) / 2.0, 0.0, 0.0));
            strip.SetRenderTransformPivot(Vector2(0.5, 0.5));
            strip.SetRotation(-90.0);
            strip.SetOpacity(0.25);
            strip.Reparent(pedals);
            let k = 0;
            while k < DryverpunkPedalSegments() {
                let seg = new inkRectangle();
                seg.SetAnchor(inkEAnchor.TopLeft);
                seg.SetMargin(inkMargin(x, DryverpunkPedalSegmentTop(k), 0.0, 0.0));
                seg.SetSize(Vector2(DryverpunkPedalWidth(), DryverpunkPedalSegment()));
                seg.SetTintColor(j == 0 ? DryverpunkCyan() : (j == 1 ? DryverpunkRed() : DryverpunkGreen()));
                seg.SetVisible(false);
                seg.Reparent(pedals);
                ArrayPush(this.pedalFills, seg);
                k += 1;
            }
            j += 1;
        }
    }

    // The active force feedback cue's name in a frame at the bottom.
    private func BuildCue(stack: ref<inkVerticalPanel>) {
        let cueBox = new inkCanvas();
        cueBox.SetName(n"dryverpunk_cue");
        cueBox.SetSize(Vector2(DryverpunkGaugeWidth(), DryverpunkCueHeight()));
        cueBox.SetMargin(inkMargin(0.0, 16.0, 0.0, 0.0));
        cueBox.SetHAlign(inkEHorizontalAlign.Center);
        cueBox.Reparent(stack);
        this.cueBox = cueBox;
        let cueFrame = DryverpunkImage(n"dryverpunk_cue_frame", r"base\\gameplay\\gui\\common\\shapes\\atlas_shapes_sync.inkatlas", n"rpg_cell_fg");
        cueFrame.SetAnchor(inkEAnchor.Fill);
        cueFrame.SetOpacity(0.5);
        cueFrame.Reparent(cueBox);
        let cue = DryverpunkReadout(n"dryverpunk_cue_text", 24);
        cue.SetAnchor(inkEAnchor.Centered);
        cue.SetAnchorPoint(Vector2(0.5, 0.5));
        cue.Reparent(cueBox);
        this.cueText = cue;
    }

    // Shows the sections that are on and gives the others no room: a section that is off is hidden
    // and squeezed to no height and margin (the panel stacks what is left), and the box shrinks.
    private func Layout(bits: Int32) {
        this.parts = bits + 1;
        this.stack.SetSize(Vector2(DryverpunkBoxWidth(), DryverpunkBoxHeight(bits)));
        this.tach.SetVisible((bits & 2) != 0);
        this.tach.SetSize(Vector2(DryverpunkGaugeWidth(), (bits & 2) != 0 ? DryverpunkTachHeight() : 0.0));
        this.tach.SetMargin(inkMargin(0.0, (bits & 2) != 0 ? 10.0 : 0.0, 0.0, 0.0));
        this.pedals.SetVisible((bits & 4) != 0);
        this.pedals.SetSize(Vector2(DryverpunkPedalsWidth(), (bits & 4) != 0 ? DryverpunkPedalHeight() : 0.0));
        this.pedals.SetMargin(inkMargin(0.0, (bits & 4) != 0 ? 16.0 : 0.0, 0.0, 0.0));
        this.cueBox.SetVisible((bits & 8) != 0);
        this.cueBox.SetSize(Vector2(DryverpunkGaugeWidth(), (bits & 8) != 0 ? DryverpunkCueHeight() : 0.0));
        this.cueBox.SetMargin(inkMargin(0.0, (bits & 8) != 0 ? 16.0 : 0.0, 0.0, 0.0));
    }

    private func Update() {
        // Every frame, even with the widgets off or out of the car: the plugin's force depends on it.
        let autopilot = DryverpunkReportToPlugin(this.GetGameInstance());
        let widgets = Dryverpunk_Hud_Get(DryverpunkHudValue.Widgets);
        let bits = Dryverpunk_Known(widgets) ? Cast<Int32>(widgets) : 0;
        let on = (bits & 1) != 0;
        let show = on && Dryverpunk_Hud_Get(DryverpunkHudValue.Driving) > 0.5;
        if !show {
            this.vrDashFailed = 0;
            this.vrDashGaveUp = false;
            this.Dash().Teardown();
            if IsDefined(this.stack) {
                this.stack.SetVisible(false);
            }
            return;
        }
        let player = GetPlayer(this.GetGameInstance());
        let vehicle = GetMountedVehicle(player);
        let vrDash = Dryverpunk_Hud_Get(DryverpunkHudValue.VrDash) > 0.5;
        if vrDash && !this.vrDashGaveUp {
            // Hide any flat-layer copy while the 3D dash entity is streaming in.
            if IsDefined(this.stack) && !this.stackInWorld {
                this.stack.SetVisible(false);
            }
            if !this.Dash().Ensure(player, vehicle) {
                this.vrDashFailed += 1;
                if this.vrDashFailed > DryverpunkVrDashGiveUpFrames() {
                    this.vrDashGaveUp = true;
                    this.Dash().Teardown();
                }
                return;
            }
            this.vrDashFailed = 0;
        } else {
            this.Dash().Teardown();
            if !IsDefined(this.stack) || this.stackInWorld {
                this.ClearWidgets();
                if !this.BuildFlat() { return; }
            }
        }
        this.stack.SetVisible(true);
        if bits + 1 != this.parts {
            this.Layout(bits);
        }
        let scale = Dryverpunk_Hud_Get(DryverpunkHudValue.Scale);
        if !Dryverpunk_Known(scale) { scale = 0.75; }
        let renderScale = this.stackInWorld ? scale * DryverpunkVrDashCanvasScale() : scale;
        this.stack.SetScale(Vector2(renderScale, renderScale));
        let rim = Dryverpunk_Hud_Get(DryverpunkHudValue.RimDeg);
        this.wheel.SetRotation(Dryverpunk_Known(rim) ? rim : 0.0);

        if (bits & 4) != 0 {
            let pedalValues: array<Float>;
            ArrayPush(pedalValues, Dryverpunk_Hud_Get(DryverpunkHudValue.Clutch));
            ArrayPush(pedalValues, Dryverpunk_Hud_Get(DryverpunkHudValue.Brake));
            ArrayPush(pedalValues, Dryverpunk_Hud_Get(DryverpunkHudValue.Throttle));
            let p = 0;
            while p < 3 {
                let v = Dryverpunk_Known(pedalValues[p]) ? ClampF(pedalValues[p], 0.0, 1.0) : 0.0;
                let lit_segments = RoundF(v * Cast<Float>(DryverpunkPedalSegments()));
                let k = 0;
                while k < DryverpunkPedalSegments() {
                    this.pedalFills[p * DryverpunkPedalSegments() + k].SetVisible(k < lit_segments);
                    k += 1;
                }
                p += 1;
            }
        }
        let level = 0;
        if IsDefined(vehicle) && IsDefined(vehicle.GetVehicleComponent()) {
            level = vehicle.GetVehicleComponent().Dryverpunk_DamageLevel();
        }
        // Damage level: 0 off, 1 yellow, 2 flashing yellow, 3 solid red.
        let flashOn = FloorF(EngineTime.ToFloat(GameInstance.GetEngineTime(this.GetGameInstance())) * 4.0) % 2 == 0;
        this.checkEngine.SetVisible(level == 1 || level >= 3 || (level == 2 && flashOn));
        this.checkEngine.SetTintColor(level >= 3 ? HDRColor(1.0, 0.2, 0.15, 1.0) : DryverpunkAmber());
        let beams = vehicleELightMode.Off;
        if IsDefined(vehicle) && IsDefined(vehicle.GetVehiclePS()) && IsDefined(vehicle.GetVehiclePS().GetVehicleControllerPS()) {
            beams = vehicle.GetVehiclePS().GetVehicleControllerPS().lightMode;
        }
        // The parking brake: the handbrake held (the plugin's own: the wheel's button or lever)
        // or the game's.
        let parked = Dryverpunk_Hud_Get(DryverpunkHudValue.Handbrake) > 0.5;
        if IsDefined(vehicle) && IsDefined(vehicle.GetBlackboard()) {
            parked = parked || vehicle.GetBlackboard().GetInt(GetAllBlackboardDefs().Vehicle.IsHandbraking) != 0;
        }
        this.parkingBrake.SetVisible(parked);
        // Auto drive: lit while the game's autodrive is on (computed at the top).
        this.autoDrive.SetVisible(autopilot);
        // Flat tire: the game's own check (which tire is in the CSV's "flat tire index").
        let flat = false;
        if IsDefined(vehicle) {
            flat = VehicleComponent.HasFlatTire(this.GetGameInstance(), vehicle.GetEntityID());
        }
        this.flatTire.SetText(flat ? "FLAT" : "");
        this.headlights.SetVisible(!Equals(beams, vehicleELightMode.Off));
        this.headlights.SetTintColor(Equals(beams, vehicleELightMode.HighBeams) ? HDRColor(0.3, 0.55, 1.0, 1.0) : DryverpunkWhite());
        let gearValue = Dryverpunk_Hud_Get(DryverpunkHudValue.Gear);
        let prnd = Dryverpunk_Hud_Get(DryverpunkHudValue.Prnd);
        let gearName = "";
        if prnd > -0.5 && prnd < 3.5 {
            // The PRND automatic's position: P, R, N or D (−1 when it's off).
            gearName = StrMid("PRND", RoundF(prnd), 1);
        } else if Dryverpunk_Known(gearValue) {
            let g = Cast<Int32>(gearValue);
            gearName = g < 0 ? "N" : (g == 0 ? "R" : IntToString(g));
        }
        this.gearText.SetText(gearName);
        let manual = Dryverpunk_Hud_Get(DryverpunkHudValue.Manual);
        let engine = RoundF(Dryverpunk_Hud_Get(DryverpunkHudValue.Engine));
        let refused = RoundF(Dryverpunk_Hud_Get(DryverpunkHudValue.Refused));
        let strict = Dryverpunk_Hud_Get(DryverpunkHudValue.StrictClutch) > 0.5;
        let cruise = RoundF(Dryverpunk_Hud_Get(DryverpunkHudValue.Cruise));
        let label = Dryverpunk_Known(manual) ? DryverpunkGearLabel(engine, refused, manual > 0.5, strict, cruise) : "";
        this.modeText.SetText(label);
        this.modeText.SetFontSize(DryverpunkGearLabelSize(label));
        this.modeText.SetTintColor(cruise > 0 && engine == 0 && refused == 0 ? DryverpunkCyan() : DryverpunkWhite());
        if (bits & 8) != 0 {
            let cueValue = Dryverpunk_Hud_Get(DryverpunkHudValue.Cue);
            let cue = Dryverpunk_Known(cueValue) ? Cast<Int32>(cueValue) : 0;
            // A refused gear buzzes with the stall's vibration.
            let refusalBuzz = cue == 5 && engine == 0 && refused > 0;
            this.cueText.SetText(refusalBuzz ? "Gear refused" : DryverpunkCueName(cue));
        }
        // Red without a running engine, flashing while the stall can still be saved; amber for a
        // refused gear.
        let gearColor = DryverpunkWhite();
        if engine > 1 || (engine == 1 && flashOn) {
            gearColor = DryverpunkRed();
        } else if engine == 0 && refused > 0 {
            gearColor = DryverpunkAmber();
        }
        this.gearText.SetTintColor(gearColor);
        if (bits & 2) != 0 {
            let rpm = Dryverpunk_Hud_Get(DryverpunkHudValue.RpmFraction);
            // All bars are lit at the red line.
            let lit = 0;
            if Dryverpunk_Known(rpm) {
                lit = RoundF(ClampF(rpm / Dryverpunk_RpmRed(), 0.0, 1.0) * Cast<Float>(DryverpunkTachBarCount()));
            }
            let color = DryverpunkWhite();
            if Dryverpunk_Known(rpm) && rpm >= Dryverpunk_RpmRed() {
                color = DryverpunkRed();
            }
            let t = 0;
            while t < ArraySize(this.tachBars) {
                this.tachBars[t].SetOpacity(t < lit ? 1.0 : 0.25);
                this.tachBars[t].SetTintColor(color);
                t += 1;
            }
        }
    }
}

// Shows `text` for `seconds` where the game warns the player, from the plugin (natives/hud.rs).
// False without a HUD.
public func DryverpunkMessage(text: String, seconds: Float) -> Bool {
    let bb = GameInstance.GetBlackboardSystem(GetGameInstance()).Get(GetAllBlackboardDefs().UI_Notifications);
    if !IsDefined(bb) {
        return false;
    }
    let msg: SimpleScreenMessage;
    msg.isShown = true;
    msg.duration = seconds;
    msg.message = text;
    bb.SetVariant(GetAllBlackboardDefs().UI_Notifications.WarningMessage, ToVariant(msg), true);
    return true;
}
