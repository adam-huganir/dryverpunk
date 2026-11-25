---
type: Architecture
title: Architecture
description: One RED4ext plugin in the game process that owns the wheel device, input injection, telemetry, the FFB model and the safety gate.
tags: [architecture, red4ext, input, ffb]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Why in-process

One RED4ext plugin, loaded into the game process. Running in-process gives the game's window handle (DirectInput needs it for exclusive FFB access), per-tick access to vehicle state, and one place for every hook.

# Data flow

```
                 ┌────────────────────────── RED4ext plugin (in game process) ──────────────────────────┐
 G923 wheel ───► │ Device layer (DirectInput8)                                                           │
 pedals         │   - match G923 by VID/PID, read axes + shifter buttons                                │
 shifter        │   - own one constant-force effect (+ periodic effects for texture)                    │
     ▲          │          │ axes/buttons                                   ▲ force                     │
     │          │          ▼                                                │                           │
     │          │ Input injection                         FFB model ──► Safety gate ──► output shaping   │
     │          │   A: hook XInputGetState (pad 0, unused)  ▲               (pause/menu/focus/watchdog)  │
     │          │   B: write vehicle steer/throttle (used)  │                                            │
     │          │          │                                 │                                            │
     │          │          ▼                                 │                                            │
     │          │   Game vehicle ──── per-tick state ──► Telemetry (speed, RPM, gear, v, yaw, slip est.)  │
     │          │                                            │                                            │
     │          │   XInputSetState hook ──► rumble ──────────┘ (texture layer, Phase 3)                   │
     │          │                                            └──► UDP out to SimHub (Phase 6)             │
     │          │ Config: TOML, hot reload (later: in-game menu via Native Settings UI)                  │
     └──────────┴────────────────────────────────────────────────────────────────────────────────────────┘
```

# Components

| Component | Job | Notes |
| --- | --- | --- |
| Device layer | Open wheel, pedals, shifter; read axes and buttons; play FFB | Raw DirectInput8 (`src/wheel.rs`), exclusive and background with the game window. Matches the G923 by VID/PID. See [G923](hardware/g923.md) and [task 3](tasks/03-device-ffb-in-game.md). |
| Input injection | Get steering, throttle and brake into the game | **B (the default):** detour `UpdateVehicleCameraInput` and write TurnX, throttle and brake into the player vehicle each tick (`plugin/src/vehicle_input.rs`). **A** (hook `XInputGetState`, the wheel as controller 0; `xinput.rs`) stays selectable but suffers the game's stick deadzone. The drive model's own smoothing and speed limit are removed for every car at CET startup (`cet/dryverpunk/startup_tweaks.lua`). Decided in [task 4](tasks/04-xinput-steering-linearity.md). |
| Telemetry | Read vehicle state every tick | Speed, RPM and gear are on the vehicle blackboard; linear velocity and heading come from the vehicle. Yaw rate, lateral velocity, body slip and g are derived. There's no script-visible angular velocity, steering angle or tire data. Read in CET Lua for now (`telemetry.lua`, `export_telemetry.lua`); the FFB loop will need them in the plugin. See [task 5](tasks/05-vehicle-telemetry.md). |
| FFB model | Turn vehicle state into torque | See [FFB model v1](ffb/model-v1.md). |
| Safety gate | Zero or fade force outside active driving | Pause, menu, photo mode, loading, focus loss, not the driver, watchdog timeout. See [Safety rules](ffb/safety.md). |
| Rumble capture | Hook `XInputSetState` | Two motor intensities (0–65535), no direction. Texture only. See [task 6](tasks/06-rumble-source.md). |
| Config | Tuning | TOML with hot reload; a kill-FFB hotkey. |

# Language

Rust with red4ext-rs ([task 2](tasks/02-plugin-language.md)); no C++ glue has been needed so far. A CET Lua mod sits alongside for the overlays, telemetry exploration and the startup drive-model changes.
