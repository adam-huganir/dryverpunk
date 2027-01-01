// The flash for the mark input, to find the same moment in a video and in a .drvp recording.

public func DryverpunkMarkFlashSeconds() -> Float { return 0.5; }

public class DryverpunkMarkFlashEnd extends DelayCallback {
    public let flash: wref<inkCanvas>;

    public func Call() -> Void {
        if !IsDefined(this.flash) { return; }
        this.flash.SetVisible(false);
        let parent = this.flash.GetParentWidget() as inkCompoundWidget;
        if IsDefined(parent) { parent.RemoveChild(this.flash); }
    }
}

// Shows `text` on a white block at the top of the screen, at full brightness from its first
// frame. Called by the plugin (natives/hud.rs). False without a HUD.
public func DryverpunkMarkFlash(text: String) -> Bool {
    let layer = GameInstance.GetInkSystem().GetLayer(n"inkHUDLayer");
    if !IsDefined(layer) { return false; }
    let root = layer.GetVirtualWindow();
    if !IsDefined(root) { return false; }

    let flash = new inkCanvas();
    flash.SetName(n"dryverpunk_mark");
    flash.SetSize(Vector2(900.0, 220.0));
    flash.SetAnchor(inkEAnchor.TopCenter);
    flash.SetAnchorPoint(Vector2(0.5, 0.0));
    flash.SetMargin(inkMargin(0.0, 60.0, 0.0, 0.0));
    let block = new inkRectangle();
    block.SetAnchor(inkEAnchor.Fill);
    block.SetTintColor(DryverpunkWhite());
    block.Reparent(flash);
    let label = DryverpunkReadout(n"dryverpunk_mark_text", 130);
    label.SetAnchor(inkEAnchor.Centered);
    label.SetAnchorPoint(Vector2(0.5, 0.5));
    label.SetTintColor(HDRColor(0.0, 0.0, 0.0, 1.0));
    label.SetText(text);
    label.Reparent(flash);
    flash.Reparent(root);

    let end = new DryverpunkMarkFlashEnd();
    end.flash = flash;
    GameInstance.GetDelaySystem(GetGameInstance()).DelayCallback(end, DryverpunkMarkFlashSeconds(), false);
    return true;
}
