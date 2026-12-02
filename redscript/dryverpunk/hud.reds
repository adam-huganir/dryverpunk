// Dryverpunk HUD (docs/tasks/11-hud-widgets.md): the game's own autodrive steering wheel icon
// against the right edge of the screen, in the middle, turned with the rim while driving. It
// is the top of a vertical stack; more widgets will go below it. Drawn with ink widgets on the
// HUD layer. Values come from the plugin each frame (Dryverpunk_Hud); whether it shows and its
// scale are plugin settings (hud.wheel, hud.scale).
//
// Needs Codeware (the HUD layer: GameInstance.GetInkSystem, inkWidget.Reparent). Installed by
// `task deploy` to r6/scripts/dryverpunk/. Layout units are the HUD's virtual 3840 x 2160 screen.

// Plugin natives (plugin/src/lib.rs).
native func Dryverpunk_Hud(index: Int32) -> Float;
// Tells the plugin whether the game's autodrive is driving (it turns the rim to follow the tires).
native func Dryverpunk_SetAutodrive(on: Bool) -> Void;
// Tells the plugin which tires are flat (bit 0 front left, 1 front right, 2 rear right, 3 rear
// left), for the steering pull.
native func Dryverpunk_SetFlatTires(mask: Int32) -> Void;
// VR dash-HUD bridge (forwards to CyberpunkVR Port's VRWorldMarkerScreenPoint / Anchor when VR is active).
native func Dryverpunk_VrProjectPoint(worldPos: Vector4) -> Vector4;
native func Dryverpunk_VrAnchorWidget(widget: ref<inkWidget>, worldPos: Vector4) -> Void;

// Dryverpunk_Hud indices (lib.rs `Hud`).
enum DryverpunkHudValue {
    Driving = 0,
    Gear = 1,
    Manual = 2,
    Stalled = 3,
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
    // 16 handbrake, 17 lever, 18 and 19 paddles: for the CET telemetry CSV, not the HUD.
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
}

public func Dryverpunk_Hud_Get(index: DryverpunkHudValue) -> Float {
    return Dryverpunk_Hud(EnumInt(index));
}

// Segments of one pedal meter (the rpm_empty strip, 254 wide, holds 15 bars of 10).
public func DryverpunkTachBars() -> Int32 { return 15; }
// RPM fraction where the bars turn red (ffb.rs LIMITER_START, the rev lights' red line).
public func Dryverpunk_RpmRed() -> Float { return 0.93; }

// The indicator lights' frame, left of the wheel: 2 x 2 slots. Light n (0 top left, 1 top
// right, 2 and 3 the second row, 4 and 5 the third) sits at LightX/LightY, LightSize wide.
public func DryverpunkIndicatorsWidth() -> Float { return 68.0; }
// The frames' side (cont_px_01 is 79 x 90 in the atlas; drawn square).
public func DryverpunkFrameSize() -> Float { return DryverpunkIndicatorsWidth(); }
// In the gear's frame, the gear's center and the AUTO / MANUAL label's center, from the frame's top.
public func DryverpunkGearY() -> Float { return 30.0; }
public func DryverpunkModeY() -> Float { return 68.0; }
// The frames' height: three rows of lights (the third row's lights end at 82).
public func DryverpunkFrameHeight() -> Float { return 82.0; }
public func DryverpunkLightSize() -> Float { return 22.0; }
// Centered in the frame (68 wide: 10 to the first light, 26 apart).
public func DryverpunkLightX(n: Int32) -> Float { return 10.0 + Cast<Float>(n % 2) * 26.0; }
public func DryverpunkLightY(n: Int32) -> Float { return 8.0 + Cast<Float>(n / 2) * 26.0; }
// The top row, as wide as the gauges: the indicators' frame, the wheel, and the gear's frame
// (the indicators' frame mirrored).
public func DryverpunkHeadWidth() -> Float { return DryverpunkGaugeWidth(); }
// The wheel fills what the two frames leave; the icon is 62 x 42.
public func DryverpunkWheelWidth() -> Float { return DryverpunkHeadWidth() - 2.0 * DryverpunkIndicatorsWidth() - 6.0; }
public func DryverpunkWheelHeight() -> Float { return DryverpunkWheelWidth() * 42.0 / 62.0; }
// The top row's height: the wheel and 20 below it.
public func DryverpunkRowHeight() -> Float { return MaxF(DryverpunkWheelHeight() + 20.0, DryverpunkFrameHeight() + 8.0); }

// Width of the tach and of the pedal meters together. The atlas strip is 254 wide; the meters
// are squeezed horizontally to this.
// The FFB name frame (cont_neo_01, 254 x 65) at the gauge width.
// The cue's frame, rpg_cell_fg (333 x 53) at the gauge width.
public func DryverpunkCueHeight() -> Float { return 53.0 * DryverpunkGaugeWidth() / 333.0; }

// The container around the whole stack: cont_neo_01 nine-sliced to fit, with Pad inside.
public func DryverpunkBoxPad() -> Float { return 20.0; }
// The box keeps its first width (a 200 gauge and 20 of padding each side); the gauge is wider now,
// so the side padding is what's left, 8.
public func DryverpunkBoxWidth() -> Float { return 240.0; }
public func DryverpunkBoxSidePad() -> Float { return (DryverpunkBoxWidth() - DryverpunkGaugeWidth()) / 2.0; }
// The sections below the top row, each with its margin: the tach (bit 1 of the Widgets value),
// the pedals (bit 2) and the cue (bit 3); a part that is off takes no room.
public func DryverpunkTachSpace() -> Float { return 10.0 + DryverpunkTachHeight(); }
public func DryverpunkPedalSpace() -> Float { return 16.0 + DryverpunkPedalHeight(); }
public func DryverpunkCueSpace() -> Float { return 16.0 + DryverpunkCueHeight(); }
public func DryverpunkBoxHeight(parts: Int32) -> Float {
    let h = DryverpunkRowHeight() + 2.0 * DryverpunkBoxPad();
    if (parts & 2) != 0 { h += DryverpunkTachSpace(); }
    if (parts & 4) != 0 { h += DryverpunkPedalSpace(); }
    if (parts & 8) != 0 { h += DryverpunkCueSpace(); }
    return h;
}

public func DryverpunkCueName(cue: Int32) -> String {
    switch cue {
        case 1: return "Front slip";
        case 2: return "Rear slip";
        case 3: return "Wheelspin";
        case 4: return "Impact";
        case 5: return "Stalled";
        case 6: return "Rev limiter";
        case 7: return "Road surface";
        case 8: return "Gear shift";
        case 9: return "Engine";
    }
    return "-";
}

public func DryverpunkGaugeWidth() -> Float { return 224.0; }
// The tach: the container (bars_10_l_cont, 557 x 134 in the atlas) at the gauge width, with the
// bars' mask (bars_10_l_mask, 523 x 123) at the same scale centered in it.
public func DryverpunkTachScale() -> Float { return DryverpunkGaugeWidth() / 557.0; }
public func DryverpunkTachHeight() -> Float { return 134.0 * DryverpunkTachScale(); }
public func DryverpunkTachBarsWidth() -> Float { return 523.0 * DryverpunkTachScale(); }
public func DryverpunkTachBarsHeight() -> Float { return 123.0 * DryverpunkTachScale(); }
// The bars of bars_10_l_mask, measured on a screenshot of the part (atlas units, 523 x 123; 31
// in the part, 32 here to fill the container's outline): 9.3 wide on a 16.1 pitch, all standing on the bottom edge, rising 4.3 per bar from
// 32 tall to the full 118 at the 21st and flat after.
public func DryverpunkTachBarCount() -> Int32 { return 32; }
// Where a bar's left edge is in the container (atlas units): the flipped container's outline
// spans 22 to 542 of its 557, and 32 bars at that pitch fill it with 5.8 to spare each side.
public func DryverpunkTachBarX(i: Int32) -> Float { return (27.8 + 16.1 * Cast<Float>(i)) * DryverpunkTachScale(); }
public func DryverpunkTachBarW() -> Float { return 9.3 * DryverpunkTachScale(); }
public func DryverpunkTachBarH(i: Int32) -> Float { return MinF(118.0, 32.0 + 4.3 * Cast<Float>(i)) * DryverpunkTachScale(); }

// The pedal meters: the tach's strip stood up and scaled along its length, three of them side by
// side as wide as the tach, so each is (width - 2 gaps) / 3 wide. Segments are the tach's bars
// (pitch 244 / 14) at the same length scale.
public func DryverpunkPedalScale() -> Float { return 0.6; }
public func DryverpunkPedalWidth() -> Float { return (DryverpunkGaugeWidth() - 2.0 * DryverpunkPedalGap()) / 3.0; }
public func DryverpunkPedalHeight() -> Float { return 254.0 * DryverpunkPedalScale(); }
public func DryverpunkPedalGap() -> Float { return 16.0; }
public func DryverpunkPedalsWidth() -> Float { return DryverpunkGaugeWidth(); }
public func DryverpunkPedalSegment() -> Float { return 10.0 * DryverpunkPedalScale(); }
// Top of segment k (0 the first, at the bottom).
public func DryverpunkPedalSegmentTop(k: Int32) -> Float {
    return DryverpunkPedalHeight() - DryverpunkPedalSegment() - Cast<Float>(k) * 244.0 * DryverpunkPedalScale() / Cast<Float>(DryverpunkTachBars() - 1);
}

// Bit n of a 4-bit mask (redscript has no shifts); 0 outside 0..3.
public func DryverpunkBit(n: Int32) -> Int32 {
    switch n {
        case 0: return 1;
        case 1: return 2;
        case 2: return 4;
        case 3: return 8;
    }
    return 0;
}

// NaN is the plugin's "unknown".
public func Dryverpunk_Known(v: Float) -> Bool { return v == v; }

// Runs the HUD every frame through the delay system.
public class DryverpunkHudTick extends DelayCallback {
    public let hud: wref<DryverpunkHudSystem>;

    public func Call() -> Void {
        if IsDefined(this.hud) { this.hud.Tick(); }
    }
}

public class DryverpunkHudSystem extends ScriptableSystem {
    let running: Bool;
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
    let hudRoot: wref<inkVirtualWindow>;
    let vrDashActive: Bool;
    // The Widgets bits the layout was made for, plus 1 (0: not laid out).
    let parts: Int32;

    private func OnPlayerAttach(request: ref<PlayerAttachRequest>) -> Void {
        if !this.running {
            this.running = true;
            this.Schedule();
        }
    }

    private func OnPlayerDetach(request: ref<PlayerDetachRequest>) -> Void {
        this.running = false;
        if IsDefined(this.stack) {
            if this.vrDashActive {
                Dryverpunk_VrAnchorWidget(this.stack, new Vector4(0.0, 0.0, 0.0, 0.0));
                this.vrDashActive = false;
            }
            this.stack.SetVisible(false);
            let parent = this.stack.GetParentWidget() as inkCompoundWidget;
            if IsDefined(parent) { parent.RemoveChild(this.stack); }
        }
        this.stack = null;
        this.hudRoot = null;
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

    private func Schedule() {
        let tick = new DryverpunkHudTick();
        tick.hud = this;
        GameInstance.GetDelaySystem(this.GetGameInstance()).DelayCallback(tick, 0.0, false);
    }

    public func Tick() {
        if !this.running { return; }
        this.Update();
        this.Schedule();
    }

    // Built on the first frame the HUD layer exists.
    private func Build() -> Bool {
        let layer = GameInstance.GetInkSystem().GetLayer(n"inkHUDLayer");
        if !IsDefined(layer) { return false; }
        let root = layer.GetVirtualWindow();
        if !IsDefined(root) { return false; }
        this.hudRoot = root;

        // The container: against the right edge, centered vertically, a nine-sliced cont_neo_01
        // behind the stack so it can be any height. A top margin moves a centered box down by
        // half of it, away from the mission line.
        let box = new inkCanvas();
        box.SetName(n"dryverpunk_hud");
        box.SetSize(new Vector2(DryverpunkBoxWidth(), DryverpunkBoxHeight(15)));
        box.SetAnchor(inkEAnchor.CenterRight);
        box.SetAnchorPoint(new Vector2(1.0, 0.5));
        box.SetRenderTransformPivot(new Vector2(0.5, 0.5));
        box.SetMargin(new inkMargin(0.0, 320.0, 60.0, 0.0));
        box.SetVisible(false);
        box.Reparent(root);
        this.stack = box;
        let back = new inkImage();
        back.SetName(n"dryverpunk_box");
        back.SetAtlasResource(r"base\\gameplay\\gui\\widgets\\vehicle\\common_full.inkatlas");
        back.SetTexturePart(n"cont_neo_01");
        back.SetAnchor(inkEAnchor.Fill);
        back.SetNineSliceScale(true);
        back.SetNineSliceGrid(new inkMargin(32.0, 16.0, 16.0, 16.0));
        back.SetOpacity(0.5);
        back.Reparent(box);

        // The stack: the widgets go below the wheel as more children of this panel.
        let stack = new inkVerticalPanel();
        stack.SetName(n"dryverpunk_stack");
        stack.SetAnchor(inkEAnchor.TopLeft);
        stack.SetMargin(new inkMargin(DryverpunkBoxSidePad(), DryverpunkBoxPad(), 0.0, 0.0));
        stack.Reparent(box);

        // The top row: the wheel in the middle, the gear to its right.
        let head = new inkCanvas();
        head.SetName(n"dryverpunk_head");
        // Extra 20 below the wheel.
        head.SetSize(new Vector2(DryverpunkHeadWidth(), DryverpunkRowHeight()));
        head.SetHAlign(inkEHorizontalAlign.Center);
        head.Reparent(stack);

        let image = new inkImage();
        image.SetName(n"dryverpunk_wheel");
        image.SetAtlasResource(r"base\\gameplay\\gui\\widgets\\autodrive\\autodrive.inkatlas");
        image.SetTexturePart(n"wheel");
        // The icon is 62 wide x 42 tall; drawn at 2x.
        image.SetSize(new Vector2(DryverpunkWheelWidth(), DryverpunkWheelHeight()));
        image.SetRenderTransformPivot(new Vector2(0.5, 0.5));
        image.SetAnchor(inkEAnchor.TopLeft);
        image.SetMargin(new inkMargin(DryverpunkIndicatorsWidth() + 3.0, 0.0, 0.0, 0.0));
        image.Reparent(head);
        this.wheel = image;

        // Tachometer: the bars_10_l_cont container (flipped horizontally so its slope rises to
        // the right like the bars) with 32 rectangles shaped like the bars of bars_10_l_mask,
        // dim, and opaque when lit. (An inkMask with that part as the mask crashed the game
        // when the HUD was built: "Can only FlushCounter() from the main thread", 2026-12-01.)
        this.tach = new inkCanvas();
        this.tach.SetName(n"dryverpunk_tach");
        this.tach.SetSize(new Vector2(DryverpunkGaugeWidth(), DryverpunkTachHeight()));
        this.tach.SetMargin(new inkMargin(0.0, 10.0, 0.0, 0.0));
        this.tach.SetHAlign(inkEHorizontalAlign.Center);
        this.tach.Reparent(stack);
        let cont = new inkImage();
        cont.SetName(n"dryverpunk_tach_container");
        cont.SetAtlasResource(r"base\\gameplay\\gui\\widgets\\vehicle\\common_full.inkatlas");
        cont.SetTexturePart(n"bars_10_l_cont");
        cont.SetAnchor(inkEAnchor.TopLeft);
        cont.SetSize(new Vector2(DryverpunkGaugeWidth(), DryverpunkTachHeight()));
        cont.SetBrushMirrorType(inkBrushMirrorType.Horizontal);
        cont.SetOpacity(0.5);
        cont.Reparent(this.tach);
        let offY = (DryverpunkTachHeight() - DryverpunkTachBarsHeight()) / 2.0;
        let i = 0;
        while i < DryverpunkTachBarCount() {
            let bar = new inkRectangle();
            bar.SetAnchor(inkEAnchor.TopLeft);
            let h = DryverpunkTachBarH(i);
            bar.SetMargin(new inkMargin(DryverpunkTachBarX(i), offY + DryverpunkTachBarsHeight() - h, 0.0, 0.0));
            bar.SetSize(new Vector2(DryverpunkTachBarW(), h));
            bar.SetOpacity(0.25);
            bar.Reparent(this.tach);
            ArrayPush(this.tachBars, bar);
            i += 1;
        }

        // The RPM label in the tach's top left corner, over the container's low end where the
        // bars are short.
        let rpmLabel = new inkText();
        rpmLabel.SetName(n"dryverpunk_tach_label");
        rpmLabel.SetFontFamily("base\\gameplay\\gui\\fonts\\digital_readout\\digitalreadout.inkfontfamily");
        rpmLabel.SetFontStyle(n"Regular");
        rpmLabel.SetFontSize(28);
        rpmLabel.SetFitToContent(true);
        rpmLabel.SetAnchor(inkEAnchor.TopLeft);
        rpmLabel.SetMargin(new inkMargin(8.0, 2.0, 0.0, 0.0));
        rpmLabel.SetTintColor(new HDRColor(1.0, 1.0, 1.0, 1.0));
        rpmLabel.SetText("RPM");
        rpmLabel.Reparent(this.tach);

        // The indicator lights, left of the wheel: a frame with room for 2 x 2 lights, each a
        // small icon shown when it applies. The first (top left): the check engine light.
        let frame = new inkImage();
        frame.SetName(n"dryverpunk_indicators");
        frame.SetAtlasResource(r"base\\gameplay\\gui\\widgets\\vehicle\\common_full.inkatlas");
        frame.SetTexturePart(n"cont_px_01");
        frame.SetAnchor(inkEAnchor.TopLeft);
        frame.SetMargin(new inkMargin(0.0, 4.0, 0.0, 0.0));
        frame.SetSize(new Vector2(DryverpunkFrameSize(), DryverpunkFrameHeight()));
        frame.SetOpacity(0.5);
        frame.Reparent(head);
        let engine = new inkImage();
        engine.SetName(n"dryverpunk_check_engine");
        engine.SetAtlasResource(r"base\\gameplay\\gui\\widgets\\vehicle\\common_full.inkatlas");
        engine.SetTexturePart(n"px_ic_l_23");
        engine.SetAnchor(inkEAnchor.TopLeft);
        engine.SetMargin(new inkMargin(DryverpunkLightX(0), DryverpunkLightY(0), 0.0, 0.0));
        engine.SetSize(new Vector2(DryverpunkLightSize(), DryverpunkLightSize() * 75.0 / 115.0));
        engine.SetTintColor(new HDRColor(1.0, 0.6, 0.1, 1.0));
        engine.SetVisible(false);
        engine.Reparent(head);
        this.checkEngine = engine;
        // Second (top right): the headlights, white on low beams and blue on high beams.
        let lights = new inkImage();
        lights.SetName(n"dryverpunk_headlights");
        lights.SetAtlasResource(r"base\\gameplay\\gui\\widgets\\vehicle\\common_full.inkatlas");
        lights.SetTexturePart(n"service_s_044");
        lights.SetAnchor(inkEAnchor.TopLeft);
        lights.SetMargin(new inkMargin(DryverpunkLightX(1), DryverpunkLightY(1), 0.0, 0.0));
        lights.SetSize(new Vector2(DryverpunkLightSize(), DryverpunkLightSize() * 24.0 / 26.0));
        lights.SetVisible(false);
        lights.Reparent(head);
        this.headlights = lights;
        // Third (bottom left): the parking brake. Fourth (bottom right): auto drive.
        let park = new inkImage();
        park.SetName(n"dryverpunk_parking_brake");
        park.SetAtlasResource(r"base\\gameplay\\gui\\widgets\\vehicle\\common_full.inkatlas");
        park.SetTexturePart(n"service_s_051");
        park.SetAnchor(inkEAnchor.TopLeft);
        park.SetMargin(new inkMargin(DryverpunkLightX(2), DryverpunkLightY(2), 0.0, 0.0));
        park.SetSize(new Vector2(DryverpunkLightSize(), DryverpunkLightSize() * 40.0 / 39.0));
        park.SetTintColor(new HDRColor(1.0, 0.25, 0.2, 1.0));
        park.SetVisible(false);
        park.Reparent(head);
        this.parkingBrake = park;
        let auto = new inkImage();
        auto.SetName(n"dryverpunk_auto_drive");
        auto.SetAtlasResource(r"base\\gameplay\\gui\\widgets\\vehicle\\common_full.inkatlas");
        auto.SetTexturePart(n"service_s_036");
        auto.SetAnchor(inkEAnchor.TopLeft);
        auto.SetMargin(new inkMargin(DryverpunkLightX(3), DryverpunkLightY(3), 0.0, 0.0));
        auto.SetSize(new Vector2(DryverpunkLightSize(), DryverpunkLightSize() * 37.0 / 35.0));
        auto.SetTintColor(new HDRColor(0.37, 0.96, 1.0, 1.0));
        auto.SetVisible(false);
        auto.Reparent(head);
        this.autoDrive = auto;
        // The third row, both slots wide: FLAT in amber when a tire is flat (the CSV's "has flat
        // tire"), centered on the frame, on the row's middle.
        let tire = new inkText();
        tire.SetName(n"dryverpunk_flat_tire");
        tire.SetFontFamily("base\\gameplay\\gui\\fonts\\digital_readout\\digitalreadout.inkfontfamily");
        tire.SetFontStyle(n"Regular");
        tire.SetFontSize(20);
        tire.SetFitToContent(true);
        tire.SetAnchor(inkEAnchor.Centered);
        tire.SetAnchorPoint(new Vector2(0.5, 0.5));
        tire.SetMargin(new inkMargin(DryverpunkFrameSize() / 2.0 - DryverpunkHeadWidth() / 2.0, DryverpunkLightY(4) + DryverpunkLightSize() / 2.0 - DryverpunkRowHeight() / 2.0, 0.0, 0.0));
        tire.SetTintColor(new HDRColor(1.0, 0.6, 0.1, 1.0));
        tire.SetText("");
        tire.Reparent(head);
        this.flatTire = tire;

        // The gear's frame, right of the wheel: the indicators' frame mirrored, with the gear
        // centered in it, in the same font.
        let gearFrame = new inkImage();
        gearFrame.SetName(n"dryverpunk_gear_frame");
        gearFrame.SetAtlasResource(r"base\\gameplay\\gui\\widgets\\vehicle\\common_full.inkatlas");
        gearFrame.SetTexturePart(n"cont_px_01");
        gearFrame.SetAnchor(inkEAnchor.TopLeft);
        gearFrame.SetMargin(new inkMargin(DryverpunkHeadWidth() - DryverpunkFrameSize(), 4.0, 0.0, 0.0));
        gearFrame.SetSize(new Vector2(DryverpunkFrameSize(), DryverpunkFrameHeight()));
        gearFrame.SetBrushMirrorType(inkBrushMirrorType.Horizontal);
        gearFrame.SetOpacity(0.5);
        gearFrame.Reparent(head);

        let gear = new inkText();
        gear.SetName(n"dryverpunk_gear");
        gear.SetFontFamily("base\\gameplay\\gui\\fonts\\digital_readout\\digitalreadout.inkfontfamily");
        gear.SetFontStyle(n"Regular");
        gear.SetFontSize(40);
        // Centered on the frame: anchored to the row's center with its own center as the anchor
        // point, then moved by the frame center's offset from the row center.
        gear.SetFitToContent(true);
        gear.SetAnchor(inkEAnchor.Centered);
        gear.SetAnchorPoint(new Vector2(0.5, 0.5));
        gear.SetMargin(new inkMargin(DryverpunkHeadWidth() / 2.0 - DryverpunkFrameSize() / 2.0, 4.0 + DryverpunkGearY() - DryverpunkRowHeight() / 2.0, 0.0, 0.0));
        gear.SetTintColor(new HDRColor(1.0, 1.0, 1.0, 1.0));
        gear.SetText("");
        gear.Reparent(head);
        this.gearText = gear;

        // Under the gear: AUTO or MANUAL (the manual gearbox on or off), same font. MANUAL is a little
        // wider than the 68-unit frame at this size; it centers on the frame and spills into the
        // box's side padding and the wheel's empty margin, so the box stays the size it is.
        let mode = new inkText();
        mode.SetName(n"dryverpunk_gear_mode");
        mode.SetFontFamily("base\\gameplay\\gui\\fonts\\digital_readout\\digitalreadout.inkfontfamily");
        mode.SetFontStyle(n"Regular");
        mode.SetFontSize(20);
        mode.SetFitToContent(true);
        mode.SetAnchor(inkEAnchor.Centered);
        mode.SetAnchorPoint(new Vector2(0.5, 0.5));
        mode.SetMargin(new inkMargin(DryverpunkHeadWidth() / 2.0 - DryverpunkFrameSize() / 2.0, 4.0 + DryverpunkModeY() - DryverpunkRowHeight() / 2.0, 0.0, 0.0));
        mode.SetTintColor(new HDRColor(1.0, 1.0, 1.0, 1.0));
        mode.SetText("");
        mode.Reparent(head);
        this.modeText = mode;

        // Pedals: the tach's meter (the dimmed rpm_empty strip with solid lit bars), turned to
        // stand up and shrunk, once each for clutch, brake and throttle; filling from the bottom.
        let pedals = new inkCanvas();
        pedals.SetName(n"dryverpunk_pedals");
        pedals.SetSize(new Vector2(DryverpunkPedalsWidth(), DryverpunkPedalHeight()));
        pedals.SetMargin(new inkMargin(0.0, 16.0, 0.0, 0.0));
        pedals.SetHAlign(inkEHorizontalAlign.Center);
        pedals.Reparent(stack);
        this.pedals = pedals;
        let j = 0;
        while j < 3 {
            let x = Cast<Float>(j) * (DryverpunkPedalWidth() + DryverpunkPedalGap());
            let strip = new inkImage();
            strip.SetAtlasResource(r"base\\gameplay\\gui\\widgets\\vehicle\\vcar\\car_hud.inkatlas");
            strip.SetTexturePart(n"rpm_empty");
            strip.SetAnchor(inkEAnchor.TopLeft);
            // The strip's own box is PedalHeight wide and PedalWidth tall; turned a quarter
            // turn counterclockwise about its center it fills the PedalWidth x PedalHeight slot
            // with its first bar at the bottom.
            strip.SetSize(new Vector2(DryverpunkPedalHeight(), DryverpunkPedalWidth()));
            strip.SetMargin(new inkMargin(x + (DryverpunkPedalWidth() - DryverpunkPedalHeight()) / 2.0, (DryverpunkPedalHeight() - DryverpunkPedalWidth()) / 2.0, 0.0, 0.0));
            strip.SetRenderTransformPivot(new Vector2(0.5, 0.5));
            strip.SetRotation(-90.0);
            strip.SetOpacity(0.25);
            strip.Reparent(pedals);
            let k = 0;
            while k < DryverpunkTachBars() {
                let seg = new inkRectangle();
                seg.SetAnchor(inkEAnchor.TopLeft);
                seg.SetMargin(new inkMargin(x, DryverpunkPedalSegmentTop(k), 0.0, 0.0));
                seg.SetSize(new Vector2(DryverpunkPedalWidth(), DryverpunkPedalSegment()));
                seg.SetTintColor(j == 0 ? new HDRColor(0.37, 0.96, 1.0, 1.0) : (j == 1 ? new HDRColor(1.0, 0.25, 0.2, 1.0) : new HDRColor(0.4, 1.0, 0.45, 1.0)));
                seg.SetVisible(false);
                seg.Reparent(pedals);
                ArrayPush(this.pedalFills, seg);
                k += 1;
            }
            j += 1;
        }

        // The active force feedback cue's name in a frame at the bottom.
        let cueBox = new inkCanvas();
        cueBox.SetName(n"dryverpunk_cue");
        cueBox.SetSize(new Vector2(DryverpunkGaugeWidth(), DryverpunkCueHeight()));
        cueBox.SetMargin(new inkMargin(0.0, 16.0, 0.0, 0.0));
        cueBox.SetHAlign(inkEHorizontalAlign.Center);
        cueBox.Reparent(stack);
        this.cueBox = cueBox;
        let cueFrame = new inkImage();
        cueFrame.SetAtlasResource(r"base\\gameplay\\gui\\common\\shapes\\atlas_shapes_sync.inkatlas");
        cueFrame.SetTexturePart(n"rpg_cell_fg");
        cueFrame.SetAnchor(inkEAnchor.Fill);
        cueFrame.SetOpacity(0.5);
        cueFrame.Reparent(cueBox);
        let cue = new inkText();
        cue.SetName(n"dryverpunk_cue_text");
        cue.SetFontFamily("base\\gameplay\\gui\\fonts\\digital_readout\\digitalreadout.inkfontfamily");
        cue.SetFontStyle(n"Regular");
        cue.SetFontSize(24);
        cue.SetFitToContent(true);
        cue.SetAnchor(inkEAnchor.Centered);
        cue.SetAnchorPoint(new Vector2(0.5, 0.5));
        cue.SetTintColor(new HDRColor(1.0, 1.0, 1.0, 1.0));
        cue.SetText("");
        cue.Reparent(cueBox);
        this.cueText = cue;
        return true;
    }

    // The game's autodrive: the autodrive blackboard's AutoDriveEnabled (what the game's own HUD
    // listens to; the vehicle blackboard's IsAutopilotOn never changed in game, 2026-12-01).
    private func AutodriveOn() -> Bool {
        let board = GameInstance.GetBlackboardSystem(this.GetGameInstance()).Get(GetAllBlackboardDefs().UI_AutodriveData);
        return IsDefined(board) && board.GetBool(GetAllBlackboardDefs().UI_AutodriveData.AutoDriveEnabled);
    }

    // Shows the sections that are on and gives the others no room: a section that is off is hidden
    // and squeezed to no height and margin (the panel stacks what is left), and the box shrinks.
    private func Layout(bits: Int32) {
        this.parts = bits + 1;
        this.stack.SetSize(new Vector2(DryverpunkBoxWidth(), DryverpunkBoxHeight(bits)));
        this.tach.SetVisible((bits & 2) != 0);
        this.tach.SetSize(new Vector2(DryverpunkGaugeWidth(), (bits & 2) != 0 ? DryverpunkTachHeight() : 0.0));
        this.tach.SetMargin(new inkMargin(0.0, (bits & 2) != 0 ? 10.0 : 0.0, 0.0, 0.0));
        this.pedals.SetVisible((bits & 4) != 0);
        this.pedals.SetSize(new Vector2(DryverpunkPedalsWidth(), (bits & 4) != 0 ? DryverpunkPedalHeight() : 0.0));
        this.pedals.SetMargin(new inkMargin(0.0, (bits & 4) != 0 ? 16.0 : 0.0, 0.0, 0.0));
        this.cueBox.SetVisible((bits & 8) != 0);
        this.cueBox.SetSize(new Vector2(DryverpunkGaugeWidth(), (bits & 8) != 0 ? DryverpunkCueHeight() : 0.0));
        this.cueBox.SetMargin(new inkMargin(0.0, (bits & 8) != 0 ? 16.0 : 0.0, 0.0, 0.0));
    }

    // The flat tires as a bitmask in the physics wheel order (front left, front right, rear right,
    // rear left). Only the one tire GetFlatTireIndex names is known: the toggle event
    // (vehicleToggleBrokenTireEvent) isn't visible to scripts, so more than one flat shows as
    // one until another source is found. Assumes the tire numbering is the wheel order; the CSV's
    // "flat tire mask" and "flat tire index" are there to check it.
    private func FlatMask() -> Int32 {
        let wheeled = GetMountedVehicle(GetPlayer(this.GetGameInstance())) as WheeledObject;
        if !IsDefined(wheeled) { return 0; }
        if !VehicleComponent.HasFlatTire(this.GetGameInstance(), wheeled.GetEntityID()) { return 0; }
        return DryverpunkBit(wheeled.GetFlatTireIndex());
    }

    private func RestoreFlatLayout() -> Void {
        if !IsDefined(this.stack) { return; }
        this.stack.SetAnchor(inkEAnchor.CenterRight);
        this.stack.SetAnchorPoint(new Vector2(1.0, 0.5));
        this.stack.SetRenderTransformPivot(new Vector2(0.5, 0.5));
        this.stack.SetMargin(new inkMargin(0.0, 320.0, 60.0, 0.0));
    }

    private func UnpinVrDash() -> Void {
        if this.vrDashActive && IsDefined(this.stack) {
            Dryverpunk_VrAnchorWidget(this.stack, new Vector4(0.0, 0.0, 0.0, 0.0));
            this.RestoreFlatLayout();
        }
        this.vrDashActive = false;
    }

    // Pins `this.stack` in true 3D stereo to the car's steering wheel / dash via CyberpunkVR Port's
    // world-marker projection. Returns false when the anchor is behind the headset or off canvas.
    private func UpdateVrDash(player: ref<PlayerPuppet>, vehicle: wref<VehicleObject>) -> Bool {
        if !IsDefined(vehicle) {
            if this.vrDashActive {
                Dryverpunk_VrAnchorWidget(this.stack, new Vector4(0.0, 0.0, 0.0, -1.0));
            }
            return false;
        }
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
        let rightOff = Dryverpunk_Hud_Get(DryverpunkHudValue.VrDashRight);
        let upOff = Dryverpunk_Hud_Get(DryverpunkHudValue.VrDashUp);
        let fwdOff = Dryverpunk_Hud_Get(DryverpunkHudValue.VrDashForward);
        if !Dryverpunk_Known(rightOff) { rightOff = 0.24; }
        if !Dryverpunk_Known(upOff) { upOff = 0.14; }
        if !Dryverpunk_Known(fwdOff) { fwdOff = 0.18; }
        let worldPos = basePos
            + vehicle.GetWorldRight() * rightOff
            + vehicle.GetWorldUp() * upOff
            + vehicle.GetWorldForward() * fwdOff;
        worldPos.W = 1.0;

        let screen = Dryverpunk_VrProjectPoint(worldPos);
        let onCanvas = screen.W > 0.5 && AbsF(screen.X) <= 1.0 && AbsF(screen.Y) <= 1.0;
        this.vrDashActive = true;
        if !onCanvas {
            Dryverpunk_VrAnchorWidget(this.stack, new Vector4(worldPos.X, worldPos.Y, worldPos.Z, -1.0));
            return false;
        }
        let rootW = 3840.0;
        let rootH = 2160.0;
        if IsDefined(this.hudRoot) {
            let rootSize = this.hudRoot.GetSize();
            if rootSize.X > 1.0 && rootSize.Y > 1.0 {
                rootW = rootSize.X;
                rootH = rootSize.Y;
            }
        }
        let cx = (screen.X + 1.0) * 0.5 * rootW;
        let cy = (screen.Y + 1.0) * 0.5 * rootH;
        this.stack.SetAnchor(inkEAnchor.TopLeft);
        this.stack.SetAnchorPoint(new Vector2(0.5, 0.5));
        this.stack.SetRenderTransformPivot(new Vector2(0.5, 0.5));
        this.stack.SetMargin(new inkMargin(cx, cy, 0.0, 0.0));
        Dryverpunk_VrAnchorWidget(this.stack, worldPos);
        return true;
    }

    private func Update() {
        // Every frame, even with the widgets off or out of the car: the plugin's force depends on it.
        let autopilot = this.AutodriveOn();
        Dryverpunk_SetAutodrive(autopilot);
        Dryverpunk_SetFlatTires(this.FlatMask());
        let widgets = Dryverpunk_Hud_Get(DryverpunkHudValue.Widgets);
        let bits = Dryverpunk_Known(widgets) ? Cast<Int32>(widgets) : 0;
        let on = (bits & 1) != 0;
        let show = on && Dryverpunk_Hud_Get(DryverpunkHudValue.Driving) > 0.5;
        if !IsDefined(this.stack) {
            if !show || !this.Build() { return; }
        }
        if !show {
            this.UnpinVrDash();
            this.stack.SetVisible(false);
            return;
        }
        let player = GetPlayer(this.GetGameInstance());
        let vehicle = GetMountedVehicle(player);
        let vrDash = Dryverpunk_Hud_Get(DryverpunkHudValue.VrDash) > 0.5;
        if vrDash {
            if !this.UpdateVrDash(player, vehicle) {
                this.stack.SetVisible(false);
                return;
            }
        } else {
            this.UnpinVrDash();
        }
        this.stack.SetVisible(true);
        if bits + 1 != this.parts {
            this.Layout(bits);
        }
        let scale = Dryverpunk_Hud_Get(DryverpunkHudValue.Scale);
        if !Dryverpunk_Known(scale) { scale = 1.0; }
        this.stack.SetScale(new Vector2(scale, scale));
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
                let lit_segments = RoundF(v * Cast<Float>(DryverpunkTachBars()));
                let k = 0;
                while k < DryverpunkTachBars() {
                    this.pedalFills[p * DryverpunkTachBars() + k].SetVisible(k < lit_segments);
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
        this.checkEngine.SetTintColor(level >= 3 ? new HDRColor(1.0, 0.2, 0.15, 1.0) : new HDRColor(1.0, 0.6, 0.1, 1.0));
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
        this.headlights.SetTintColor(Equals(beams, vehicleELightMode.HighBeams) ? new HDRColor(0.3, 0.55, 1.0, 1.0) : new HDRColor(1.0, 1.0, 1.0, 1.0));
        let gearValue = Dryverpunk_Hud_Get(DryverpunkHudValue.Gear);
        let gearName = "";
        if Dryverpunk_Known(gearValue) {
            let g = Cast<Int32>(gearValue);
            gearName = g < 0 ? "N" : (g == 0 ? "R" : IntToString(g));
        }
        this.gearText.SetText(gearName);
        let manual = Dryverpunk_Hud_Get(DryverpunkHudValue.Manual);
        this.modeText.SetText(Dryverpunk_Known(manual) ? (manual > 0.5 ? "MANUAL" : "AUTO") : "");
        if (bits & 8) != 0 {
            let cueValue = Dryverpunk_Hud_Get(DryverpunkHudValue.Cue);
            this.cueText.SetText(DryverpunkCueName(Dryverpunk_Known(cueValue) ? Cast<Int32>(cueValue) : 0));
        }
        let stalled = Dryverpunk_Hud_Get(DryverpunkHudValue.Stalled) > 0.5;
        this.gearText.SetTintColor(stalled ? new HDRColor(1.0, 0.25, 0.2, 1.0) : new HDRColor(1.0, 1.0, 1.0, 1.0));
        if (bits & 2) != 0 {
            let rpm = Dryverpunk_Hud_Get(DryverpunkHudValue.RpmFraction);
            // All bars are lit at the red line.
            let lit = 0;
            if Dryverpunk_Known(rpm) {
                lit = RoundF(ClampF(rpm / Dryverpunk_RpmRed(), 0.0, 1.0) * Cast<Float>(DryverpunkTachBarCount()));
            }
            let color = new HDRColor(1.0, 1.0, 1.0, 1.0);
            if Dryverpunk_Known(rpm) && rpm >= Dryverpunk_RpmRed() {
                color = new HDRColor(1.0, 0.25, 0.2, 1.0);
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

// The vehicle's damage stage (VehicleComponent.damageLevel; the CET telemetry's "damage level").
@addMethod(VehicleComponent)
public func Dryverpunk_DamageLevel() -> Int32 {
    return this.m_damageLevel;
}
