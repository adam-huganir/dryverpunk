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
 G923 wheel ───► │ Device layer (SDL3 or DirectInput8)                                                   │
 pedals         │   - match G923 by VID/PID, read axes + shifter buttons                                │
 shifter        │   - own one constant-force effect (+ periodic effects for texture)                    │
     ▲          │          │ axes/buttons                                   ▲ force                     │
     │          │          ▼                                                │                           │
     │          │ Input injection                         FFB model ──► Safety gate ──► output shaping   │
     │          │   A: hook XInputGetState (pad 0)          ▲               (pause/menu/focus/watchdog)  │
     │          │   B: write vehicle steer/throttle         │                                            │
     │          │          │                                 │                                            │
     │          │          ▼                                 │                                            │
     │          │   Game vehicle ──── per-tick state ──► Telemetry (speed, RPM, gear, v, ω, slip?)        │
     │          │                                            │                                            │
     │          │   XInputSetState hook ──► rumble ──────────┘ (texture layer, Phase 3)                   │
     │          │                                            └──► UDP out to SimHub (Phase 6)             │
     │          │ Config: TOML, hot reload (later: in-game menu via Native Settings UI)                  │
     └──────────┴────────────────────────────────────────────────────────────────────────────────────────┘
```

# Components

| Component | Job | Notes |
| --- | --- | --- |
| Device layer | Open wheel, pedals, shifter; read axes and buttons; play FFB | SDL3 (joystick + haptic) or raw DirectInput8. Match the G923 by VID/PID. See [G923](hardware/g923.md) and [spike 3](spikes/03-device-ffb-in-game.md). |
| Input injection | Get steering, throttle and brake into the game | **A:** hook `XInputGetState` so the wheel is controller 0. Easy, but the game's steering filter sits in between. **B:** write directly into the vehicle's input state. True 1:1, but needs reverse engineering. [Spike 4](spikes/04-xinput-steering-linearity.md) decides. |
| Telemetry | Read vehicle state every tick | Speed, RPM and gear are likely on the vehicle blackboard. Linear and angular velocity come from the vehicle entity. Tire and slip data may need physics internals. See [spike 5](spikes/05-vehicle-telemetry.md). |
| FFB model | Turn vehicle state into torque | See [FFB model v1](ffb/model-v1.md). |
| Safety gate | Zero or fade force outside active driving | Pause, menu, photo mode, loading, focus loss, not the driver, watchdog timeout. See [Safety rules](ffb/safety.md). |
| Rumble capture | Hook `XInputSetState` | Two motor intensities (0–65535), no direction. Texture only. See [spike 6](spikes/06-rumble-source.md). |
| Config | Tuning | TOML with hot reload; a kill-FFB hotkey. |

# Language

RED4ext is a C++ SDK. red4ext-rs offers Rust bindings; [spike 2](spikes/02-plugin-language.md) checks how complete they are. Either way, expect some C++ or C-ABI glue around SDL and the hooks. The repo is currently a Rust crate.
