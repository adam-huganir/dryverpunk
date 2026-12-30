// The HUD's sizes and positions, in the HUD's virtual 3840 x 2160
// units unless noted, and the VR dash panel's size and mount.

// Segments of one pedal meter (the rpm_empty strip, 254 wide, holds 15 bars of 10).
public func DryverpunkPedalSegments() -> Int32 { return 15; }
// RPM fraction where the bars turn red (`crates/core/src/ffb/vibration.rs` LIMITER_START, the rev lights' red line).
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

// The cue's frame, rpg_cell_fg (333 x 53) at the gauge width.
public func DryverpunkCueHeight() -> Float { return 53.0 * DryverpunkGaugeWidth() / 333.0; }

// Flat HUD position: in from the right edge past the weapon panel (ammo count and weapon icon),
// and up from the bottom edge level with the panel's bottom.
public func DryverpunkFlatRightMargin() -> Float { return 340.0; }
public func DryverpunkFlatBottomMargin() -> Float { return 90.0; }

// The container around the whole stack: cont_neo_01 nine-sliced to fit, with Pad inside.
public func DryverpunkBoxPad() -> Float { return 20.0; }
// The box's width; the side padding is what the gauge leaves.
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
        case 10: return "Starter";
        case 11: return "Brake slip";
        case 12: return "Wheels locked";
        case 13: return "Wall grind";
    }
    return "-";
}

// The word under the gear. `engine`: 0 running, 1 stalling, 2 stalled, 3 starting, 4 switched off.
// `refused`: 0 no, 1 needs the clutch, 2 too fast for the gear, 3 rolling forward into R.
// `cruise`: cruise control's set speed, 0 while off.
public func DryverpunkGearLabel(engine: Int32, refused: Int32, manual: Bool, strict: Bool, cruise: Int32) -> String {
    switch engine {
        case 1: return "STALLED";
        case 2: return "STALLED";
        case 3: return "STARTING";
        case 4: return "OFF";
    }
    switch refused {
        case 1: return "CLUTCH";
        case 2: return "SPEED";
        case 3: return "ROLLING";
    }
    if cruise > 0 { return "SET " + IntToString(cruise); }
    if strict { return "STRICT"; }
    return manual ? "MANUAL" : "AUTO";
}

// Smaller for the words longer than MANUAL, so they stay in the box.
public func DryverpunkGearLabelSize(label: String) -> Int32 { return StrLen(label) > 6 ? 16 : 20; }

public func DryverpunkGaugeWidth() -> Float { return 224.0; }
// The tach: the container (bars_10_l_cont, 557 x 134 in the atlas) at the gauge width, with the
// bars' mask (bars_10_l_mask, 523 x 123) at the same scale centered in it.
public func DryverpunkTachScale() -> Float { return DryverpunkGaugeWidth() / 557.0; }
public func DryverpunkTachHeight() -> Float { return 134.0 * DryverpunkTachScale(); }
public func DryverpunkTachBarsHeight() -> Float { return 123.0 * DryverpunkTachScale(); }
// The bars of bars_10_l_mask (atlas units, 523 x 123; one more than the part has, to fill the
// container's outline): 9.3 wide on a 16.1 pitch, all standing on the bottom edge, rising 4.3
// per bar from 32 tall to the full 118 at the 21st and flat after.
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
    return DryverpunkPedalHeight() - DryverpunkPedalSegment() - Cast<Float>(k) * 244.0 * DryverpunkPedalScale() / Cast<Float>(DryverpunkPedalSegments() - 1);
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

// Physical size (m) of the car-attached 3D VR dash quad (vrport\ui\vr_menu.ent, 3200 x 1600 canvas,
// exact 2:1 aspect ratio so pixels stay square and unpainted margins are 100% transparent).
public func DryverpunkVrDashQuadW() -> Float { return 0.60; }
public func DryverpunkVrDashQuadH() -> Float { return 0.30; }
// Base ink scale of the stack on the 3200 x 1600 world canvas (~11 cm tall at the default hud.scale
// 0.75, ~14.8 cm at 1.0, ~29.5 cm at 2.0 while staying inside the 1600 px canvas height).
public func DryverpunkVrDashCanvasScale() -> Float { return 1.9; }
// Frames the VR dash HUD may take to mount before the flat HUD is used instead (several
// seconds; the entity spawn alone may wait 180 frames).
public func DryverpunkVrDashGiveUpFrames() -> Int32 { return 600; }
