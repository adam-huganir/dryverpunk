---
type: Architecture
title: VR compatibility
description: Running alongside CyberpunkVR Port (focus, menu gate, 325° lock, 3D dash HUD).
tags: [vr, architecture, compatibility, safety]
resource: https://github.com/dariulone/cyberpunk-vr-port
status: draft
generated:
  by: antigravity/gemini-4-neon
  at: 2026-12-01
---

Dryverpunk detects [CyberpunkVR Port](https://github.com/dariulone/cyberpunk-vr-port) (`v0.2.7`, `cyberpunkvrport.dll`) at runtime (`crates/plugin/src/vr.rs`) with no hard dependency or changes to the VR mod. Verified in headset on game 2.50.

# Hook chain & integration

- **XInput:** CyberpunkVR Port patches `Cyberpunk2077.exe`'s IAT for `XInputGetState` via `cvr-loader`'s hook-safe `XINPUT9_1_0.dll` stubs. Dryverpunk detours `XInputGetState` underneath so wheel buttons merge before VR controller merge. `XInputSetState` and TweakDB drive models have no conflict.
- **Shared state:** Reads `CyberpunkVR_Hands_Shared` (read-only) slots `81` (`kMenuOpen`), `127` (`kHandsSeqlock`), `144` (`kWeaponFlag`), and `163` (`kWheelArmedMask`), plus `cyberpunkvrport.dll` exports `CyberpunkVR_StereoModuleLoaded` and `CyberpunkVR_WheelRoadCurve`.

# Active VR behaviors

| Mechanism | Behavior | Setting |
| --- | --- | --- |
| **Unfocused desktop** | Uses OpenXR `kHandsSeqlock` heartbeat (500 ms) so wheel/FFB work when the desktop mirror loses focus; `Pause` works without desktop focus, other keys (`F6`) still need it. | `vr.allow_unfocused` (on) |
| **VR menu gate** | `kMenuOpen` closes the FFB [safety gate](../design/ffb/safety.md) and pauses direct input. | `vr.enabled` (on) |
| **Road-curve suppression** | Writes `0` to `CyberpunkVR_WheelRoadCurve` while wheel + VR stereo are active (restored on disable/unload) and holds `TurnX` at center unless a weapon is drawn (`kWeaponFlag`). | `vr.suppress_hand_steering` (on) |
| **325° cabin lock match** | Overrides `steer.range_deg` to 325° (±162.5°) on cars and inverts VR Port's cubic (`112.375·n + 50.125·n³`) for 1:1 cabin wheel tracking. | `vr.match_cabin_lock` (off) |
| **3D VR dash HUD** | Spawns `vrport\ui\vr_menu.ent` (`VRSpawnTemplate`), builds the HUD in its `WorldWidgetComponent`, and attaches via `VRAttachToSlot` using `crates/plugin/data/vr-dash-mounts.txt` (fallback: Outlaw for cars, above bars for bikes). Falls back to flat HUD after 600 failed frames. | `vr.hud_dash` (on), `vr.hud_right/up/forward`, `vr.hide_hud` |

# Setup & known limits

- **Recommended:** Leave `vr.enabled`, `vr.allow_unfocused`, and `vr.suppress_hand_steering` on; disable VR Port's **Grab the wheel with the grips** (`xr_wheel_grab=0`).
- **Awake VR controllers:** VRIK pulls V's arms toward awake desk controllers until they sleep/turn off.
- **VR Port overlays:** `kMenuOpen` does not cover VR Port's own ImGui overlay or in-world VR menu; use `Pause` or the FFB toggle button if needed.
- **Hotkeys:** VR Port binds `F7`, `F8`, `F10`, `Insert`; Dryverpunk's kill switch is `Pause` to avoid collisions.
- **D-pad Left:** VR Port's XInput merge remaps D-pad Left to `RB` (Radio) in cars.
