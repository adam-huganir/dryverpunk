// Dryverpunk HUD widgets (docs/tasks/11-hud-widgets.md): an FFB meter, a steering wheel that
// turns with the rim, and a drivetrain panel, drawn with the game's own UI (ink widgets) on the
// HUD layer while driving. Values come from the plugin each frame (Dryverpunk_Hud,
// Dryverpunk_Ffb); which widgets show and their scale are plugin settings (hud.*).
//
// Needs Codeware (the HUD layer: GameInstance.GetInkSystem, inkWidget.Reparent). Installed by
// `task deploy` to r6/scripts/dryverpunk/.
//
// Layout units are the HUD's virtual 3840 x 2160 screen. The panel sits at the bottom center:
// FFB meter on the left, the wheel in the middle, the drivetrain on the right.

// Plugin natives (plugin/src/lib.rs).
native func Dryverpunk_Hud(index: Int32) -> Float;
native func Dryverpunk_Ffb(index: Int32) -> Float;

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
}

// Dryverpunk_Ffb indices (lib.rs `set_ffb_values`).
enum DryverpunkFfbValue {
    Force = 1,
    Gate = 2,
    Fade = 3,
    Clipped = 4,
    SoftLock = 5,
    Spring = 6,
    Damper = 7,
    Friction = 8,
    Aligning = 10,
    Vibration = 16,
    VibrationHz = 17,
    Impact = 18,
    Cue = 28,
}

// Vibration strength that fills the bar: the impact thump caps at 0.4 (ffb.rs THUMP_GAIN),
// the other cues are 0.05-0.2.
public func Dryverpunk_VibrationFull() -> Float { return 0.4; }
// RPM fraction where the bar turns red (ffb.rs LIMITER_START).
public func Dryverpunk_RpmRed() -> Float { return 0.93; }

public func Dryverpunk_Hud_Get(index: DryverpunkHudValue) -> Float {
    return Dryverpunk_Hud(EnumInt(index));
}

public func Dryverpunk_Ffb_Get(index: DryverpunkFfbValue) -> Float {
    return Dryverpunk_Ffb(EnumInt(index));
}

// NaN is the plugin's "unknown".
public func Dryverpunk_Known(v: Float) -> Bool { return v == v; }

public func Dryverpunk_Color(r: Float, g: Float, b: Float, a: Float) -> HDRColor {
    return new HDRColor(r, g, b, a);
}

public func Dryverpunk_Rect(parent: ref<inkCompoundWidget>, x: Float, y: Float, w: Float, h: Float, color: HDRColor) -> ref<inkRectangle> {
    let rect = new inkRectangle();
    rect.SetAnchor(inkEAnchor.TopLeft);
    rect.SetMargin(new inkMargin(x, y, 0.0, 0.0));
    rect.SetSize(new Vector2(w, h));
    rect.SetTintColor(color);
    rect.Reparent(parent);
    return rect;
}

public func Dryverpunk_Text(parent: ref<inkCompoundWidget>, x: Float, y: Float, size: Int32, color: HDRColor) -> ref<inkText> {
    let text = new inkText();
    text.SetFontFamily("base\\gameplay\\gui\\fonts\\raj\\raj.inkfontfamily");
    text.SetFontStyle(n"Medium");
    text.SetFontSize(size);
    text.SetAnchor(inkEAnchor.TopLeft);
    text.SetMargin(new inkMargin(x, y, 0.0, 0.0));
    text.SetTintColor(color);
    text.SetText("");
    text.Reparent(parent);
    return text;
}

public func Dryverpunk_Canvas(parent: ref<inkCompoundWidget>, x: Float, y: Float, w: Float, h: Float) -> ref<inkCanvas> {
    let canvas = new inkCanvas();
    canvas.SetAnchor(inkEAnchor.TopLeft);
    canvas.SetMargin(new inkMargin(x, y, 0.0, 0.0));
    canvas.SetSize(new Vector2(w, h));
    canvas.Reparent(parent);
    return canvas;
}

// A horizontal bar centered at zero: value -1..1 fills left or right of the middle.
public class DryverpunkCenterBar {
    let fill: ref<inkRectangle>;
    let x: Float;
    let w: Float;

    public static func Create(parent: ref<inkCompoundWidget>, x: Float, y: Float, w: Float, h: Float, color: HDRColor) -> ref<DryverpunkCenterBar> {
        let bar = new DryverpunkCenterBar();
        bar.x = x;
        bar.w = w;
        Dryverpunk_Rect(parent, x, y, w, h, Dryverpunk_Color(0.0, 0.0, 0.0, 0.45));
        bar.fill = Dryverpunk_Rect(parent, x + w / 2.0, y, 0.0, h, color);
        Dryverpunk_Rect(parent, x + w / 2.0 - 2.0, y - 4.0, 4.0, h + 8.0, Dryverpunk_Color(1.0, 1.0, 1.0, 0.8));
        return bar;
    }

    public func Set(value: Float) {
        if !Dryverpunk_Known(value) { value = 0.0; }
        let v = ClampF(value, -1.0, 1.0);
        let half = this.w / 2.0;
        let left = this.x + half + MinF(v, 0.0) * half;
        let margin = this.fill.GetMargin();
        this.fill.SetMargin(new inkMargin(left, margin.top, 0.0, 0.0));
        this.fill.SetSize(new Vector2(AbsF(v) * half, this.fill.GetHeight()));
    }

    public func SetColor(color: HDRColor) { this.fill.SetTintColor(color); }
}

// A bar filling from the left (horizontal) or the bottom (vertical), value 0..1.
public class DryverpunkBar {
    let fill: ref<inkRectangle>;
    let x: Float;
    let y: Float;
    let w: Float;
    let h: Float;
    let vertical: Bool;

    public static func Create(parent: ref<inkCompoundWidget>, x: Float, y: Float, w: Float, h: Float, vertical: Bool, color: HDRColor) -> ref<DryverpunkBar> {
        let bar = new DryverpunkBar();
        bar.x = x;
        bar.y = y;
        bar.w = w;
        bar.h = h;
        bar.vertical = vertical;
        Dryverpunk_Rect(parent, x, y, w, h, Dryverpunk_Color(0.0, 0.0, 0.0, 0.45));
        bar.fill = Dryverpunk_Rect(parent, x, y, 0.0, 0.0, color);
        return bar;
    }

    public func Set(value: Float) {
        if !Dryverpunk_Known(value) { value = 0.0; }
        let v = ClampF(value, 0.0, 1.0);
        if this.vertical {
            this.fill.SetMargin(new inkMargin(this.x, this.y + this.h * (1.0 - v), 0.0, 0.0));
            this.fill.SetSize(new Vector2(this.w, this.h * v));
        } else {
            this.fill.SetMargin(new inkMargin(this.x, this.y, 0.0, 0.0));
            this.fill.SetSize(new Vector2(this.w * v, this.h));
        }
    }

    public func SetColor(color: HDRColor) { this.fill.SetTintColor(color); }
}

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
    let panel: ref<inkCanvas>;

    let ffb: ref<inkCanvas>;
    let gateText: ref<inkText>;
    let force: ref<DryverpunkCenterBar>;
    let aligning: ref<DryverpunkCenterBar>;
    let softLock: ref<DryverpunkCenterBar>;
    let impact: ref<DryverpunkCenterBar>;
    let vibText: ref<inkText>;
    let vibration: ref<DryverpunkBar>;
    let spring: ref<DryverpunkBar>;
    let damper: ref<DryverpunkBar>;
    let friction: ref<DryverpunkBar>;

    let wheel: ref<inkCanvas>;
    let rim: ref<inkCanvas>;
    let roadWheel: ref<inkRectangle>;
    let wheelText: ref<inkText>;

    let drive: ref<inkCanvas>;
    let gearText: ref<inkText>;
    let modeText: ref<inkText>;
    let rpm: ref<DryverpunkBar>;
    let clutch: ref<DryverpunkBar>;
    let brake: ref<DryverpunkBar>;
    let throttle: ref<DryverpunkBar>;

    private func OnPlayerAttach(request: ref<PlayerAttachRequest>) -> Void {
        if !this.running {
            this.running = true;
            this.Schedule();
        }
    }

    private func OnPlayerDetach(request: ref<PlayerDetachRequest>) -> Void {
        this.running = false;
        this.generation += 1;
        if IsDefined(this.panel) { this.panel.SetVisible(false); }
        this.panel = null;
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

    // Built on the first frame the HUD layer exists.
    private func Build() -> Bool {
        let layer = GameInstance.GetInkSystem().GetLayer(n"inkHUDLayer");
        if !IsDefined(layer) { return false; }
        let root = layer.GetVirtualWindow();
        if !IsDefined(root) { return false; }

        let white = Dryverpunk_Color(1.0, 1.0, 1.0, 0.9);
        let dim = Dryverpunk_Color(1.0, 1.0, 1.0, 0.55);
        let cyan = Dryverpunk_Color(0.37, 0.96, 1.0, 0.9);
        let amber = Dryverpunk_Color(1.0, 0.75, 0.2, 0.9);

        this.panel = new inkCanvas();
        this.panel.SetName(n"dryverpunk_hud");
        this.panel.SetAnchor(inkEAnchor.BottomCenter);
        this.panel.SetAnchorPoint(new Vector2(0.5, 1.0));
        this.panel.SetMargin(new inkMargin(0.0, 0.0, 0.0, 120.0));
        this.panel.SetSize(new Vector2(1560.0, 360.0));
        this.panel.SetVisible(false);
        this.panel.Reparent(root);

        // FFB meter (left).
        this.ffb = Dryverpunk_Canvas(this.panel, 0.0, 0.0, 580.0, 360.0);
        Dryverpunk_Text(this.ffb, 0.0, 0.0, 34, dim).SetText("FFB");
        this.gateText = Dryverpunk_Text(this.ffb, 90.0, 0.0, 34, white);
        this.force = DryverpunkCenterBar.Create(this.ffb, 0.0, 56.0, 580.0, 40.0, cyan);
        this.aligning = DryverpunkCenterBar.Create(this.ffb, 0.0, 112.0, 580.0, 12.0, Dryverpunk_Color(0.37, 0.96, 1.0, 0.6));
        this.softLock = DryverpunkCenterBar.Create(this.ffb, 0.0, 132.0, 580.0, 12.0, Dryverpunk_Color(1.0, 0.35, 0.3, 0.8));
        this.impact = DryverpunkCenterBar.Create(this.ffb, 0.0, 152.0, 580.0, 12.0, amber);
        this.vibText = Dryverpunk_Text(this.ffb, 0.0, 180.0, 30, white);
        this.vibration = DryverpunkBar.Create(this.ffb, 0.0, 222.0, 580.0, 18.0, false, amber);
        Dryverpunk_Text(this.ffb, 0.0, 256.0, 26, dim).SetText("SPRING          DAMPER          FRICTION");
        this.spring = DryverpunkBar.Create(this.ffb, 0.0, 296.0, 180.0, 14.0, false, white);
        this.damper = DryverpunkBar.Create(this.ffb, 200.0, 296.0, 180.0, 14.0, false, white);
        this.friction = DryverpunkBar.Create(this.ffb, 400.0, 296.0, 180.0, 14.0, false, white);

        // Steering wheel (middle): a ring of segments, three spokes and a top mark, turned
        // as one canvas; the car's front wheel angle as a small bar below.
        this.wheel = Dryverpunk_Canvas(this.panel, 620.0, 0.0, 320.0, 360.0);
        this.rim = Dryverpunk_Canvas(this.wheel, 10.0, 0.0, 300.0, 300.0);
        this.rim.SetRenderTransformPivot(new Vector2(0.5, 0.5));
        let i = 0;
        while i < 36 {
            let a = Cast<Float>(i) * 10.0 * 0.0174533;
            Dryverpunk_Rect(this.rim, 150.0 + 132.0 * SinF(a) - 9.0, 150.0 - 132.0 * CosF(a) - 9.0, 18.0, 18.0, white);
            i += 1;
        }
        Dryverpunk_Rect(this.rim, 24.0, 142.0, 252.0, 16.0, white);
        Dryverpunk_Rect(this.rim, 142.0, 150.0, 16.0, 126.0, white);
        Dryverpunk_Rect(this.rim, 141.0, 6.0, 18.0, 36.0, Dryverpunk_Color(1.0, 0.25, 0.2, 1.0));
        this.roadWheel = Dryverpunk_Rect(this.wheel, 150.0, 300.0, 20.0, 56.0, cyan);
        this.roadWheel.SetRenderTransformPivot(new Vector2(0.5, 0.5));
        this.wheelText = Dryverpunk_Text(this.wheel, 190.0, 310.0, 26, dim);

        // Drivetrain (right).
        this.drive = Dryverpunk_Canvas(this.panel, 980.0, 0.0, 580.0, 360.0);
        this.gearText = Dryverpunk_Text(this.drive, 0.0, 10.0, 150, white);
        this.modeText = Dryverpunk_Text(this.drive, 0.0, 200.0, 30, dim);
        this.rpm = DryverpunkBar.Create(this.drive, 0.0, 260.0, 400.0, 30.0, false, cyan);
        Dryverpunk_Text(this.drive, 440.0, 0.0, 26, dim).SetText("C   B   T");
        this.clutch = DryverpunkBar.Create(this.drive, 440.0, 40.0, 30.0, 250.0, true, white);
        this.brake = DryverpunkBar.Create(this.drive, 490.0, 40.0, 30.0, 250.0, true, Dryverpunk_Color(1.0, 0.3, 0.25, 0.9));
        this.throttle = DryverpunkBar.Create(this.drive, 540.0, 40.0, 30.0, 250.0, true, Dryverpunk_Color(0.4, 1.0, 0.45, 0.9));
        return true;
    }

    private func Update() {
        let widgets = Cast<Int32>(Dryverpunk_Hud_Get(DryverpunkHudValue.Widgets));
        let driving = Dryverpunk_Hud_Get(DryverpunkHudValue.Driving) > 0.5;
        let show = driving && Dryverpunk_Known(Dryverpunk_Hud_Get(DryverpunkHudValue.Widgets)) && widgets != 0;
        if !IsDefined(this.panel) {
            if !show || !this.Build() { return; }
        }
        this.panel.SetVisible(show);
        if !show { return; }
        let scale = Dryverpunk_Hud_Get(DryverpunkHudValue.Scale);
        if !Dryverpunk_Known(scale) { scale = 1.0; }
        this.panel.SetScale(new Vector2(scale, scale));

        this.ffb.SetVisible((widgets & 1) != 0);
        this.drive.SetVisible((widgets & 2) != 0);
        this.wheel.SetVisible((widgets & 4) != 0);
        if (widgets & 1) != 0 { this.UpdateFfb(); }
        if (widgets & 2) != 0 { this.UpdateDrive(); }
        if (widgets & 4) != 0 { this.UpdateWheel(); }
    }

    private func UpdateFfb() {
        let gate = Cast<Int32>(Dryverpunk_Ffb_Get(DryverpunkFfbValue.Gate));
        let fade = Dryverpunk_Ffb_Get(DryverpunkFfbValue.Fade);
        if gate == 0 && fade < 1.0 {
            this.gateText.SetText("FADING IN " + IntToString(Cast<Int32>(fade * 100.0)) + "%");
        } else {
            this.gateText.SetText(this.GateName(gate));
        }
        let clipped = Dryverpunk_Ffb_Get(DryverpunkFfbValue.Clipped) > 0.5;
        this.force.Set(Dryverpunk_Ffb_Get(DryverpunkFfbValue.Force));
        this.force.SetColor(clipped ? Dryverpunk_Color(1.0, 0.25, 0.2, 1.0) : Dryverpunk_Color(0.37, 0.96, 1.0, 0.9));
        this.aligning.Set(Dryverpunk_Ffb_Get(DryverpunkFfbValue.Aligning));
        this.softLock.Set(Dryverpunk_Ffb_Get(DryverpunkFfbValue.SoftLock));
        this.impact.Set(Dryverpunk_Ffb_Get(DryverpunkFfbValue.Impact));

        let vib = Dryverpunk_Ffb_Get(DryverpunkFfbValue.Vibration);
        let cue = Cast<Int32>(Dryverpunk_Ffb_Get(DryverpunkFfbValue.Cue));
        if cue == 0 || !(vib > 0.0) {
            this.vibText.SetText("VIBRATION  -");
        } else {
            this.vibText.SetText("VIBRATION  " + this.CueName(cue) + "  " + IntToString(Cast<Int32>(Dryverpunk_Ffb_Get(DryverpunkFfbValue.VibrationHz))) + " Hz");
        }
        this.vibration.Set(vib / Dryverpunk_VibrationFull());
        this.spring.Set(Dryverpunk_Ffb_Get(DryverpunkFfbValue.Spring));
        this.damper.Set(Dryverpunk_Ffb_Get(DryverpunkFfbValue.Damper));
        this.friction.Set(Dryverpunk_Ffb_Get(DryverpunkFfbValue.Friction));
    }

    private func UpdateWheel() {
        let rim = Dryverpunk_Hud_Get(DryverpunkHudValue.RimDeg);
        let road = Dryverpunk_Hud_Get(DryverpunkHudValue.RoadWheelDeg);
        this.rim.SetRotation(Dryverpunk_Known(rim) ? rim : 0.0);
        this.roadWheel.SetRotation(Dryverpunk_Known(road) ? road : 0.0);
        let text = Dryverpunk_Known(rim) ? "RIM " + IntToString(Cast<Int32>(rim)) : "NO WHEEL";
        if Dryverpunk_Known(road) {
            text = text + "   FRONT " + FloatToStringPrec(road, 1);
        }
        this.wheelText.SetText(text);
    }

    private func UpdateDrive() {
        let gear = Dryverpunk_Hud_Get(DryverpunkHudValue.Gear);
        let stalled = Dryverpunk_Hud_Get(DryverpunkHudValue.Stalled) > 0.5;
        let manual = Dryverpunk_Hud_Get(DryverpunkHudValue.Manual) > 0.5;
        let name = "-";
        if Dryverpunk_Known(gear) {
            let g = Cast<Int32>(gear);
            name = g < 0 ? "N" : (g == 0 ? "R" : IntToString(g));
        }
        this.gearText.SetText(name);
        this.gearText.SetTintColor(stalled ? Dryverpunk_Color(1.0, 0.25, 0.2, 1.0) : Dryverpunk_Color(1.0, 1.0, 1.0, 0.9));
        let mode = manual ? "MANUAL" : "AUTO";
        if stalled { mode = "STALLED"; }
        this.modeText.SetText(mode);
        let rpm = Dryverpunk_Hud_Get(DryverpunkHudValue.RpmFraction);
        this.rpm.Set(rpm);
        this.rpm.SetColor(Dryverpunk_Known(rpm) && rpm >= Dryverpunk_RpmRed() ? Dryverpunk_Color(1.0, 0.25, 0.2, 1.0) : Dryverpunk_Color(0.37, 0.96, 1.0, 0.9));
        this.clutch.Set(Dryverpunk_Hud_Get(DryverpunkHudValue.Clutch));
        this.brake.Set(Dryverpunk_Hud_Get(DryverpunkHudValue.Brake));
        this.throttle.Set(Dryverpunk_Hud_Get(DryverpunkHudValue.Throttle));
    }

    // ffb.rs `Gate`, by number.
    private func GateName(gate: Int32) -> String {
        switch gate {
            case 0: return "ON";
            case 1: return "NO WHEEL";
            case 2: return "UNFOCUSED";
            case 3: return "NOT DRIVING";
            case 4: return "WATCHDOG";
            case 5: return "KILLED (F8)";
            case 6: return "PAUSED";
            default: return "OFF";
        }
    }

    // ffb.rs `Cue`, by number.
    private func CueName(cue: Int32) -> String {
        switch cue {
            case 1: return "FRONT GRIP";
            case 2: return "REAR SLIDE";
            case 3: return "WHEELSPIN";
            case 4: return "IMPACT";
            case 5: return "STALL";
            case 6: return "LIMITER";
            case 7: return "ROAD";
            case 8: return "SHIFT";
            case 9: return "ENGINE";
            default: return "-";
        }
    }
}
