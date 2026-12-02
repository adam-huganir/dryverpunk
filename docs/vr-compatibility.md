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

# How Dryverpunk and CyberpunkVR Port coexist

Dryverpunk detects **[CyberpunkVR Port](https://github.com/dariulone/cyberpunk-vr-port)** (`v0.2.7`, MIT) at runtime (`plugin/src/vr.rs`) with no hard dependency and no modifications to the VR mod. When `cyberpunkvrport.dll` is not loaded, VR compatibility stays dormant.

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
    VehCam --> DryVeh["Dryverpunk vehicle_input::detour"]

    CVRShare["CyberpunkVR_Hands_Shared (read-only)"] -. slots 81, 127, 144, 163 .-> DryVR["Dryverpunk vr.rs"]
    CVRExports["cyberpunkvrport.dll exports"] <-. StereoModuleLoaded, WheelRoadCurve .-> DryVR
```

- **`XInputSetState`**: CyberpunkVR Port uses OpenXR haptics and does not hook `XInputSetState`, so Dryverpunk's rumble suppression works unchanged.
- **TweakDB (`vehDriveModelData`)**: CyberpunkVR Port intentionally leaves TweakDB drive models untouched, so `cet/dryverpunk/startup_tweaks.lua` has no conflict.
- **HUD (`redscript/dryverpunk/hud.reds`)**: Attached to `inkHUDLayer`'s `VirtualWindow`, which CyberpunkVR Port captures and composites into both eyes automatically. Set `vr.hide_hud` if you prefer the car's own dashboard in VR.

# What Dryverpunk does when VR is active

| Mechanism | How it works | Setting |
| --- | --- | --- |
| **Runtime detection** | Lazily resolves `cyberpunkvrport.dll` (`GetModuleHandleW`) and reads its exported `CyberpunkVR_StereoModuleLoaded` flag (`!= 0`). Exposed to scripts via `Dryverpunk_VrActive()`. | `vr.enabled` (on) |
| **Unfocused desktop window** | Maps `CyberpunkVR_Hands_Shared` read-only and watches slot `127` (`kHandsSeqlock`, `u32`). While stereo is active and the OpenXR frame counter advances within 500 ms, Dryverpunk treats the session as focused for steering, pedals, gearbox, buttons and FFB (forwarding `vr_focused` to the device thread via `device::Frame`) even if the desktop mirror window loses focus. Desktop keyboard hotkeys (`F6`, `F8`, `F10`, `F11`) still require real desktop window focus. | `vr.allow_unfocused` (on) |
| **VR menu / world-map gate** | Reads slot `81` (`kMenuOpen`, `u32`) from `CyberpunkVR_Hands_Shared`. When nonzero, closes the FFB safety gate (`paused`) and pauses Direct-mode pedal and steering injection. | `vr.enabled` (on) |
| **Live steering-curve suppression** | Saves and writes `0` to `cyberpunkvrport.dll`'s exported `CyberpunkVR_WheelRoadCurve` while VR stereo and a physical wheel are active so CyberpunkVR Port's `steer_curve.rs` cannot overwrite `maxWheelTurnDeg` (`+0xC50`) or `useAlternativeTurnUpdate` (`+0xC5C`). Automatically restores the saved value when disabled, disconnected, flat-screen or unloaded. | `vr.suppress_hand_steering` (on) |
| **Direct-mode center hold** | In Direct mode while VR stereo is active and no weapon is drawn (slot `144`, `kWeaponFlag`), writes `TurnX = wheel` unconditionally even inside `CENTER_EPSILON` (0.002), preventing VR hand-grab input or stick noise from steering around center. When a weapon is drawn in the driver seat, center passthrough resumes so VR left-stick driver combat stays usable. | `vr.suppress_hand_steering` (on) |
| **Cabin wheel lock matching** | CyberpunkVR Port's animation archive sets road-car cabin steering wheels to **±162.5° (325° lock-to-lock)** with lag removed ([task 7](tasks/07-ingame-wheel-lock-to-lock.md)). Turning this on overrides `steer.range_deg` to `325°` while VR stereo is active so physical full lock matches the in-game wheel. | `vr.match_cabin_lock` (off) |
| **Hide HUD in VR** | Clears `Hud::Widgets` to `0` while VR stereo is active. | `vr.hide_hud` (off) |

When `vr.enabled` is on and `cyberpunkvrport.dll` is detected, the CET Dryverpunk window's status text includes a `vr:` line showing stereo state, OpenXR heartbeat (`xr-active`), VR menu flag, road-curve suppression state, and whether VR hands are near the rim (`hand-at-rim`). Turning `vr.enabled` off restores any override, resets heartbeat state and hides the line.

# Recommended VR setup

1. Leave `vr.enabled`, `vr.allow_unfocused` and `vr.suppress_hand_steering` enabled (the defaults).
2. In CyberpunkVR Port's Driving settings, uncheck **Grab the wheel with the grips** (`xr_wheel_grab=0`) if you keep your VR controllers nearby while driving so grips do not arm on the wheel rim.
3. Turn `vr.match_cabin_lock` on if you want physical full lock (±162.5°) to match the VR Port's 325° in-game cabin wheel; leave it off to keep your configured `steer.range_deg` (default 540°).

# Known limits (without modifying CyberpunkVR Port)

- **V's animated hands while controllers are awake:** CyberpunkVR Port's VRIK hands an arm back to the driving animation only when controllers are untracked/asleep or gripping the wheel. If awake VR controllers sit on a desk, VRIK pulls V's arms toward the desk until the controllers sleep or are turned off.
- **VR ImGui overlay and in-world VR menu:** `CyberpunkVR_Hands_Shared[81]` (`kMenuOpen`) covers the game menu and world map, not CyberpunkVR Port's own live overlay or in-world VR menu (`cvr_vrui_captures_input` / `cvr_vrmenu_captures_buttons`). Use the wheel's FFB toggle button (G923 `+`) or `F8` if you want zero force while adjusting VR Port settings in a moving car.
- **D-pad Left in cars:** CyberpunkVR Port's `cvr_xinput_merge` runs after Dryverpunk's `XInputGetState` detour and remaps `st.pad.buttons & DPAD_LEFT` to `RB` (Radio) in cars, so the G923's D-pad Left triggers Radio instead of Headlights/CrystalCoat in VR ([Input mappings](input-mappings.md)).
