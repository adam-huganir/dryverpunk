// Widget helpers for the HUD: its atlases, colors and the widgets it builds over and over.
// Each helper returns the widget unattached; the caller places it and reparents it.

// The vehicle HUD atlas (frames, tach parts, indicator icons).
public func DryverpunkVehicleAtlas() -> ResRef { return r"base\\gameplay\\gui\\widgets\\vehicle\\common_full.inkatlas"; }

public func DryverpunkWhite() -> HDRColor { return new HDRColor(1.0, 1.0, 1.0, 1.0); }
public func DryverpunkAmber() -> HDRColor { return new HDRColor(1.0, 0.6, 0.1, 1.0); }
public func DryverpunkRed() -> HDRColor { return new HDRColor(1.0, 0.25, 0.2, 1.0); }
public func DryverpunkCyan() -> HDRColor { return new HDRColor(0.37, 0.96, 1.0, 1.0); }
public func DryverpunkGreen() -> HDRColor { return new HDRColor(0.4, 1.0, 0.45, 1.0); }

// An image of `atlas`'s `part`, anchored top left.
public func DryverpunkImage(name: CName, atlas: ResRef, part: CName) -> ref<inkImage> {
    let image = new inkImage();
    image.SetName(name);
    image.SetAtlasResource(atlas);
    image.SetTexturePart(part);
    image.SetAnchor(inkEAnchor.TopLeft);
    return image;
}

// A frame of the vehicle atlas at half opacity.
public func DryverpunkFrame(name: CName, part: CName) -> ref<inkImage> {
    let frame = DryverpunkImage(name, DryverpunkVehicleAtlas(), part);
    frame.SetOpacity(0.5);
    return frame;
}

// Indicator light `n` (DryverpunkLightX/Y), an icon of the vehicle atlas `aspect` tall per unit
// wide, hidden until it applies.
public func DryverpunkLight(name: CName, part: CName, n: Int32, aspect: Float) -> ref<inkImage> {
    let light = DryverpunkImage(name, DryverpunkVehicleAtlas(), part);
    light.SetMargin(new inkMargin(DryverpunkLightX(n), DryverpunkLightY(n), 0.0, 0.0));
    light.SetSize(new Vector2(DryverpunkLightSize(), DryverpunkLightSize() * aspect));
    light.SetVisible(false);
    return light;
}

// Text in the HUD's digital readout font, white, sized to its content, empty.
public func DryverpunkReadout(name: CName, size: Int32) -> ref<inkText> {
    let text = new inkText();
    text.SetName(name);
    text.SetFontFamily("base\\gameplay\\gui\\fonts\\digital_readout\\digitalreadout.inkfontfamily");
    text.SetFontStyle(n"Regular");
    text.SetFontSize(size);
    text.SetFitToContent(true);
    text.SetTintColor(DryverpunkWhite());
    text.SetText("");
    return text;
}

// Centers `widget` on the point (x, y) of a `width` x `height` canvas.
public func DryverpunkCenterAt(widget: ref<inkWidget>, x: Float, y: Float, width: Float, height: Float) -> Void {
    widget.SetAnchor(inkEAnchor.Centered);
    widget.SetAnchorPoint(new Vector2(0.5, 0.5));
    widget.SetMargin(new inkMargin(x - width / 2.0, y - height / 2.0, 0.0, 0.0));
}
