---
type: Architecture
title: VR compatibility
description: How Dryverpunk runs alongside CyberpunkVR Port (focus handling, VR menu safety gate, steering-curve suppression, 325° cabin wheel lock matching and known limits).
tags: [vr, architecture, compatibility, safety, steering]
status: draft
resource: https://github.com/dariulone/cyberpunk-vr-port
generated:
  by: antigravity/gemini-4-neon
  at: 2026-12-01
---

# In short

- Dryverpunk works alongside [CyberpunkVR Port](https://github.com/dariulone/cyberpunk-vr-port) (`v0.2.7`) without changing it. It detects the VR mod at runtime and does nothing extra when it isn't loaded.
- In VR, the wheel and force feedback keep working when the desktop mirror window loses focus. VR menus and the world map cut the force, and the VR Port's own steering curve and hand steering are held off while a wheel is in use.
- Optional: `vr.match_cabin_lock` makes full lock on your wheel match the in-game cabin wheel's 325°. The HUD can be pinned to the car's dash (`vr.hud_dash`) or hidden (`vr.hide_hud`).
- The FFB kill switch is **Pause**, because the VR Port uses F7, F8 and F10. Everything here passed an in-headset walkthrough on 2026-12-02; see the [recommended setup](#recommended-vr-setup) and [known limits](#known-limits-without-modifying-cyberpunkvr-port).

# How Dryverpunk and CyberpunkVR Port coexist

Dryverpunk detects **[CyberpunkVR Port](https://github.com/dariulone/cyberpunk-vr-port)** (`v0.2.7`, MIT) at runtime (`crates/plugin/src/vr.rs`) with no hard dependency and no modifications to the VR mod. When `cyberpunkvrport.dll` is not loaded, VR compatibility stays dormant.

## Hook chain

CyberpunkVR Port ships a proxy `bin/x64/XINPUT9_1_0.dll` (`cvr-loader`) whose exports are 16-byte hook-safe stubs designed for inline detours, and `cyberpunkvrport.dll` patches `Cyberpunk2077.exe`'s IAT entry for `XInputGetState`. Dryverpunk inline-detours `XInputGetState` and `XInputSetState` on `XINPUT9_1_0.dll`.

```mermaid
flowchart TD
    Game["Cyberpunk2077.exe"] --> IAT["IAT: XInputGetState"]
    IAT --> CVRHook["cyberpunkvrport.dll::hooked_get_state"]
    CVRHook --> Loader["bin/x64/XINPUT9_1_0.dll (cvr-loader stub)"]
    Loader --> DryXInput["Dryverpunk xinput::detour"]
    DryXInput --> RealXInput["System32/xinput9_1_0.dll"]
    RealXInput --> DryMerge["Dryverpunk ORs wheel buttons"]
    DryMerge --> CVRMerge["cvr_xinput_merge (ORs VR controllers)"]

    Game --> VehCam["UpdateVehicleCameraInput"]
    VehCam --> DryVeh["Dryverpunk input_hook::detour"]

    CVRShare["CyberpunkVR_Hands_Shared (read-only)"] -. slots 81, 127, 144, 163 .-> DryVR["Dryverpunk vr.rs"]
    CVRExports["cyberpunkvrport.dll exports"] <-. StereoModuleLoaded, WheelRoadCurve .-> DryVR
```

- **`XInputSetState`**: CyberpunkVR Port uses OpenXR haptics and does not hook `XInputSetState`, so Dryverpunk's rumble suppression works unchanged.
- **TweakDB (`vehDriveModelData`)**: CyberpunkVR Port intentionally leaves TweakDB drive models untouched, so `cet/dryverpunk/startup_tweaks.lua` has no conflict.
- **HUD (`redscript/dryverpunk/hud.reds`, `vr_dash.reds`)**: On flat screen, attached to `inkHUDLayer`'s `VirtualWindow` in the bottom right (`BottomRight`, left of the weapon panel). Because CyberpunkVR Port's floating VR HUD panel only captures built-in separate-window HUD entries, that placement sits outside the headset's lenses. With `vr.hud_dash` on (default), Dryverpunk spawns a dedicated 3D `WorldWidgetComponent` surface (`vrport\ui\vr_menu.ent` from CyberpunkVR Port's archive) and attaches it to the driver's seat slot (`OccupantSlots` `seat_front_left` via `VRAttachToSlot`), placed from `steering_wheel` at the car's mount (or above the handlebars on bikes) so it moves in lockstep with the car's interior with zero script lag, vibration, or speed-dependent scaling; set `vr.hide_hud` if you prefer the car's own dashboard in VR.

# What Dryverpunk does when VR is active

| Mechanism | How it works | Setting |
| --- | --- | --- |
| **Runtime detection** | Lazily resolves `cyberpunkvrport.dll` (`GetModuleHandleW`) and reads its exported `CyberpunkVR_StereoModuleLoaded` flag (`!= 0`). Exposed to scripts via `Dryverpunk_VrActive()`. | `vr.enabled` (on) |
| **Unfocused desktop window** | Maps `CyberpunkVR_Hands_Shared` read-only and watches slot `127` (`kHandsSeqlock`, `u32`). While stereo is active and the OpenXR frame counter advances within 500 ms, Dryverpunk treats the session as focused for steering, pedals, gearbox, buttons and FFB (forwarding `vr_focused` to the [device thread](../design/ffb/model.md#update-rate) via `device::Frame`) even if the desktop mirror window loses focus. Desktop keyboard hotkeys (`F6`, `Pause`) still require real desktop window focus. | `vr.allow_unfocused` (on) |
| **VR menu / world-map gate** | Reads slot `81` (`kMenuOpen`, `u32`) from `CyberpunkVR_Hands_Shared`. When nonzero, closes the FFB [safety gate](../design/ffb/safety.md) (`paused`) and pauses Direct-mode pedal and steering injection. | `vr.enabled` (on) |
| **Live steering-curve suppression** | Saves and writes `0` to `cyberpunkvrport.dll`'s exported `CyberpunkVR_WheelRoadCurve` while VR stereo and a physical wheel are active so CyberpunkVR Port's `steer_curve.rs` cannot overwrite `maxWheelTurnDeg` (`+0xC50`) or `useAlternativeTurnUpdate` (`+0xC5C`). Automatically restores the saved value when disabled, disconnected, flat-screen or unloaded. | `vr.suppress_hand_steering` (on) |
| **Direct-mode center hold** | In Direct mode while VR stereo is active and no weapon is drawn (slot `144`, `kWeaponFlag`), writes `TurnX = wheel` unconditionally even inside `CENTER_EPSILON` (0.002), preventing VR hand-grab input or stick noise from steering around center. When a weapon is drawn in the driver seat, center passthrough resumes so VR left-stick driver combat stays usable. | `vr.suppress_hand_steering` (on) |
| **Cabin wheel lock matching** | CyberpunkVR Port's animation archive sets road-car cabin steering wheels to **±162.5° (325° lock-to-lock)** along `112.375·n + 50.125·n³` with lag removed ([task 7](../tasks/07-ingame-wheel-lock-to-lock.md)). Turning this on (for cars, not bikes) overrides `steer.range_deg` to `325°` and inverts that cubic in `CabinWheel::steer_input_for` (ignoring `steer.curve` and `CENTER_EPSILON`) so physical wheel angle matches the in-game cabin wheel 1:1 from 0° to ±162.5° with zero jump. | `vr.match_cabin_lock` (off) |
| **3D car-attached VR HUD** | Spawns CyberpunkVR Port's transparent 3200 × 1600 UI quad (`vrport\ui\vr_menu.ent`, `0.60 × 0.30 m` times the mount's `scale`, with `hud.scale` sizing the widgets inside it, backed by a dedicated `DynamicTexture` via `MenuSurface`) through `VRSpawnTemplate`, builds the HUD widget tree directly inside its `IWorldWidgetComponent` root canvas, and attaches the entity directly to the car's driver seat slot (`OccupantSlots` `seat_front_left`, else the body's root bone `vehicle_slots` `Base`, else the `Chassis` component; names checked on the Caliburn) via `VRAttachToSlot` at the car's mount from `steering_wheel`: its line in `crates/plugin/data/vr-dash-mounts.txt` (right, up, forward in meters, a fixed yaw and pitch or `auto`, and a size multiple `scale`), else the Herrera Outlaw's mount for a car, or for a motorcycle `(-0.25, 0, 0)` m from a point 1.15 m up and 0.45 m forward of the rider at size 1; `vr.hud_right`, `vr.hud_up` and `vr.hud_forward` add fine adjustments on top. VR only: with stereo off the VR Port doesn't register `VRSpawnTemplate`. Mounts are tuned in game with a debug build's numpad editor ([Development](../contributing/development.md#tuning-vr-dash-mounts)). Because the engine's own transform pass moves the surface with the car, there is no 1-frame script lag, vibration, or speed-dependent size growth. Waits for `VRMenuSurfaceReady` before showing the mesh, updates local position live when offsets change, and detaches/despawns cleanly on dismount, car change, toggle off, or detach. If it hasn't mounted after 600 frames in a row (`DryverpunkVrDashGiveUpFrames`), the flat HUD shows instead for the rest of that drive; the plugin log then lacks `VR dash HUD spawned` / `attached to vehicle slot`. | `vr.hud_dash` (on), `vr.hud_right` (0.0 m), `vr.hud_up` (0.0 m), `vr.hud_forward` (0.0 m) |
| **Hide HUD in VR** | Clears `Hud::Widgets` to `0` while VR stereo is active. | `vr.hide_hud` (off) |

When `vr.enabled` is on and `cyberpunkvrport.dll` is detected, the plugin status text in the CET **Dryverpunk debug** window (debug tools on) includes a `vr:` line showing stereo state, OpenXR heartbeat (`xr-active`), VR menu flag, road-curve suppression state, and whether VR hands are near the rim (`hand-at-rim`). Turning `vr.enabled` off restores any override, resets heartbeat state and hides the line.

# Recommended VR setup

1. Leave `vr.enabled`, `vr.allow_unfocused` and `vr.suppress_hand_steering` enabled (the defaults).
2. In CyberpunkVR Port's Driving settings, uncheck **Grab the wheel with the grips** (`xr_wheel_grab=0`) if you keep your VR controllers nearby while driving so grips do not arm on the wheel rim.
3. Turn `vr.match_cabin_lock` on if you want physical full lock (±162.5°) to match the VR Port's 325° in-game cabin wheel; leave it off to keep your configured `steer.range_deg` (default 540°).

# Known limits (without modifying CyberpunkVR Port)

- **V's animated hands while controllers are awake:** CyberpunkVR Port's VRIK hands an arm back to the driving animation only when controllers are untracked/asleep or gripping the wheel. If awake VR controllers sit on a desk, VRIK pulls V's arms toward the desk until the controllers sleep or are turned off.
- **VR ImGui overlay and in-world VR menu:** `CyberpunkVR_Hands_Shared[81]` (`kMenuOpen`) covers the game menu and world map, not CyberpunkVR Port's own live overlay or in-world VR menu (`cvr_vrui_captures_input` / `cvr_vrmenu_captures_buttons`). Use the wheel's FFB toggle button ([G923](hardware/g923.md) `+`) or `Pause` if you want zero force while adjusting VR Port settings in a moving car.
- **Keyboard hotkeys:** CyberpunkVR Port binds `F7` (recenter headset), `F8` (flat menu panel / `xr_menu_rect`), and `F10` / `Insert` (VR settings overlay) globally. Dryverpunk's FFB kill switch uses `Pause` (moved from `F8`, with the old `F10`/`F11` debug test push removed) so none of Dryverpunk's default keys collide with VR Port. The keys can be changed (`keys.*`); avoid F7, F8, F10 and Insert.
- **D-pad Left in cars:** CyberpunkVR Port's `cvr_xinput_merge` runs after Dryverpunk's `XInputGetState` detour and remaps `st.pad.buttons & DPAD_LEFT` to `RB` (Radio) in cars, so the G923's D-pad Left triggers Radio instead of Headlights/CrystalCoat in VR ([Input mappings](input-mappings.md)).

# In-headset verification (2026-12-02)

Tested on Cyberpunk 2077 2.50 with CyberpunkVR Port `v0.2.7` and a Logitech G923:

- [x] Runtime detection, `CyberpunkVR_Hands_Shared` read-only mapping, `Dryverpunk_VrActive()`, and CET `vr:` status line
- [x] Unfocused desktop mirror focus handling (`vr.allow_unfocused`), OpenXR heartbeat, and desktop-only hotkey gating (`Pause` kill switch)
- [x] VR menu / world-map FFB safety gate and Direct-mode input pause (`kMenuOpen` slot `81`)
- [x] Live steering-curve suppression (`CyberpunkVR_WheelRoadCurve = 0`) and Direct-mode center hold
- [x] 325° cabin wheel lock matching (`vr.match_cabin_lock`) — works with caveat (follow-up pending)
- [x] VR HUD auto-hide toggle (`vr.hide_hud`)
- [x] Disable / regression toggles (`vr.enabled` off restores `CyberpunkVR_WheelRoadCurve` and clears VR state)
