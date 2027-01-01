---
type: Architecture
title: Architecture
description: In-process RED4ext plugin data flow and components.
tags: [architecture, red4ext, input, ffb]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

Running in-process as a Rust RED4ext plugin (`red4ext-rs`) gives direct access to the game's window handle (required for exclusive DirectInput FFB), per-tick vehicle memory, and function detours. A lightweight CET Lua mod handles TweakDB startup tweaks, TweakDB car specs, and status/debug windows; redscript provides the HUD, car actions, and Mod Settings pages.

# Data flow

```
Wheel / Pedals / Shifter / USB devices (DirectInput8)
        │ axes, buttons                              ▲ force & device effects (250–1000 Hz)
        ▼                                            │
Input & Gearbox                              FFB model ──► Safety gate ──► Shaper (device thread)
  - UpdateVehicleCameraInput detour (axes)      ▲
  - XInputGetState detour (pad buttons)         │
  - Transmission hook + memory writes (gears)   │
        │                                       │
        ▼                                       │
Game vehicle ──── native memory reads ──► Telemetry (chassis, wheels, engine, motion)
                                                │
  XInputSetState detour (rumble capture) ───────┤
                                                └──► Forza UDP out & .drvp v3 recordings
```

# Components

| Component | Location | Job |
| --- | --- | --- |
| Device layer & thread | `crates/core/src/directinput/`, `crates/plugin/src/device/` | Owns DirectInput8 wheel (exclusive/background) at 250–1000 Hz: reads axes/buttons, shapes FFB, drives constant/spring/damper/friction/sine effects & Logitech rev LEDs. |
| Extra devices & binds | `crates/binds/`, `crates/plugin/src/input/` | Non-exclusive background reader for separate pedals/handbrakes/shifters, gesture engine, and `XInputGetState`/`XInputSetState` detours. |
| Hooks | `crates/plugin/src/hooks.rs` | Installs every detour at load. With `general.enabled` off at game start: none, or only `UpdateVehicleCameraInput` with the debug tools on, for recordings. Turning either on installs the rest; none are removed before the game closes. |
| Input injection | `crates/plugin/src/game/input_hook.rs`, `steer_taper.rs` | Detours `UpdateVehicleCameraInput` (`501486464`) for TurnX/throttle/brake; patches steering speed-taper; CET `startup_tweaks.lua` removes drive-model smoothing. |
| Manual gearbox & PRND | `crates/input/src/gearbox/`, `crates/plugin/src/game/gear_*.rs` | Decides gears/clutch/stall/rev-match; detours `Transmission::ChangeGear` (`2988707990`) per player car; writes gears/RPM directly to memory. |
| Telemetry & physics | `crates/plugin/src/game/wheel_phys.rs`, `engine.rs`, `player_vehicle.rs` | Reads vehicle speed, velocity, heading, per-wheel physics, engine RPM, and game pause/menu/photo-mode states. |
| FFB & safety | `crates/core/src/ffb/` | Game-frame effect calculations + device-thread shaper and [safety gate](ffb/safety.md). |
| VR bridge | `crates/plugin/src/vr.rs`, `vr_mounts.rs` | Runtime CyberpunkVR Port detection, shared-memory focus/menu/weapon flags, road-curve suppression, cabin lock match, 3D dash mounts. |
| Telemetry out & `.drvp` | `crates/input/src/telemetry/`, `crates/record/` | Rate-limited Forza UDP exporter and async compressed `.drvp` v3 writer. |
| Settings & HUD | `crates/plugin/src/settings/`, `redscript/dryverpunk/` | Schema-generated Mod Settings pages (`user.ini` migrations), Codeware HUD stack, and redscript `vehicle.*` actions. |
