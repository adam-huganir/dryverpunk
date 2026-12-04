---
type: Architecture
diataxis: explanation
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
     │          │   XInputGetState hook (pad buttons)      ▲               (pause/menu/focus/watchdog)  │
     │          │   B: write vehicle steer/throttle (used)  │                                            │
     │          │          │                                 │                                            │
     │          │          ▼                                 │                                            │
     │          │   Game vehicle ──── per-tick state ──► Telemetry (speed, RPM, gear, v, yaw, slip est.)  │
     │          │                                            │                                            │
     │          │   XInputSetState hook ──► rumble ──────────┘ (captured; mixing in is Phase 3)           │
     │          │                                            └──► UDP out (Forza Data Out / dryverpunk-debug) │
     │          │ Config: Mod Settings page (game menu) → plugin settings                               │
     └──────────┴────────────────────────────────────────────────────────────────────────────────────────┘
```

# Crates

The Rust code is two crates ([Layout](../contributing/development.md#layout) lists every path). `dryverpunk` (`src/`) holds what doesn't need the game: the DirectInput device layer, the wheel profiles, the FFB model, the gearbox logic and the steering math. It builds and is tested without the game, and the bench probes (`examples/`) use it. `dryverpunk-plugin` (`plugin/`) is the RED4ext plugin: the game loop (`tick/`), what touches the game (`game/`), the other input devices (`input/`), the device thread (`device/`), the settings, and the natives the scripts call (`natives/`).

# Components

| Component | Job | Notes |
| --- | --- | --- |
| Device layer | Open wheel, pedals, shifter; read axes and buttons; play FFB | Raw DirectInput8 (`src/directinput/`), exclusive and background with the game window. Opens the first force-feedback controller, preferring one with a known profile (`src/profile.rs`); the profile and the settings give the axes, buttons, rotation and force sign ([Wheels](../using/hardware/wheels.md)). Owns a constant force, the device's spring, damper and friction condition effects, and a sine vibration; strengths are set each device tick and run in the wheel's firmware. A device thread (`plugin/src/device/`) owns the wheel and reads and drives it at 500/s, apart from the game frame ([Update rate](ffb/model.md#update-rate)). See [G923](../using/hardware/g923.md) and [task 3](../tasks/03-device-ffb-in-game.md). |
| Input injection | Get steering, throttle and brake into the game | Detour `UpdateVehicleCameraInput` and write TurnX, throttle and brake into the player vehicle each tick (`plugin/src/game/input_hook.rs`); `input.mode` is off or direct. Feeding the wheel in as an Xbox stick was dropped: it suffered the game's stick deadzone and couldn't do the soft lock or autodrive follow ([log](../log.md), 2026-12-03). The drive model's own smoothing and speed limit are removed for every car at CET startup (`cet/dryverpunk/startup_tweaks.lua`). Decided in [task 4](../tasks/04-xinput-steering-linearity.md). **Buttons** go through the `XInputGetState` hook as pad buttons whatever the input mode (`pad_buttons.rs`), so the game's own pad bindings apply; gears are written to memory instead ([Input mappings](../using/input-mappings.md)). |
| Telemetry | Read vehicle state every tick | Speed, RPM and gear are on the vehicle blackboard; linear velocity and heading come from the vehicle. Yaw rate, lateral velocity, body slip and g are derived. There's no script-visible angular velocity, steering angle or tire data. The plugin reads what the FFB and gearbox need on the game thread (`plugin/src/game/player_vehicle.rs` and `systems.rs`: speed, velocity and heading, in the air, the game's wheel slip, pause, photo mode and time dilation); CET Lua reads the rest for the CSV and the Dryverpunk window's export telemetry section (`telemetry.lua`, `vehicle_data.lua`, `export_telemetry.lua`) and passes the car's full lock, gear count and the blackboard gear and RPM to the plugin. See [task 5](../tasks/05-vehicle-telemetry.md). |
| FFB model | Turn vehicle state into torque | `src/ffb/`. The plan is [FFB model](ffb/model.md); what's built differs and is recorded per effect in [task 8](../tasks/08-ffb.md) (for example [aligning torque](../tasks/08-ffb/08.1-aligning-torque.md) from lateral acceleration and grip in use, and the device's condition effects for centering, damping and friction). |
| Safety gate | Zero or fade force outside active driving | Pause, menu, photo mode, loading, focus loss (in VR, OpenXR frame heartbeat counts as focused when `vr.allow_unfocused` is on; VR menu slot `[81]` closes the gate), not the driver, watchdog timeout. See [Safety rules](ffb/safety.md) and [VR compatibility](../using/vr-compatibility.md). |
| VR compatibility | Coexist with CyberpunkVR Port | `plugin/src/vr.rs` lazily detects `cyberpunkvrport.dll`, maps `CyberpunkVR_Hands_Shared` read-only for OpenXR heartbeat, VR menu and weapon flags, suppresses `CyberpunkVR_WheelRoadCurve` while a wheel is active (restored on disable/unload), holds center in Direct mode, and optionally matches the VR Port's 325° cabin wheel lock or hides the HUD. See [VR compatibility](../using/vr-compatibility.md). |
| Rumble capture | Hook `XInputSetState` | `plugin/src/input/xinput.rs` detours it for controller 0 and logs the two motor levels (0–65535, no direction). They're dropped by default (`input.game_rumble` off); mixing them into the force as texture is [Phase 3](overview.md#roadmap). See [task 6](../tasks/06-rumble-source.md). |
| Manual gearbox | H-shifter and clutch choose the gear | `src/gearbox.rs` decides and `plugin/src/game/transmission.rs` writes the transmission state found in memory, with the game's automatic blocked from CET. Game 2.5 only. See [task 9](../tasks/09-manual-gearbox.md). |
| Memory scan | Find state scripts can't see | `plugin/src/game/memscan.rs` and `scripts/memscan.py`. See [Memory scan](../internals/memory-scan.md). |
| Telemetry out | Stream vehicle telemetry over UDP | `src/telemetry_export/` (non-blocking, rate-limited `UdpSocket` fed from `plugin/src/tick/mod.rs`). Encodes Forza Data Out Car Dash (311 B, FM7/FM23) and Horizon Dash (324 B, FH4/FH5) for Stryder-IT SIM Dashboard and SimHub, plus Dryverpunk's `dryverpunk-debug` v1 binary format (`DRVP`, 236 B: all available Forza-equivalent channels first, followed by Dryverpunk-specific channels; also recorded per drive to `.drvp` when `debug.telemetry_dump` is on). Configured under Telemetry out in [Settings](../using/settings.md); off by default. |
| Config | Settings | The Dryverpunk page of Mod Settings in the game menu, generated from the plugin's settings list (`plugin/src/settings/`) and saved by Mod Settings. Covers the wheel mapping and buttons, rev lights, input mode and pad buttons, steering, the FFB master gain, minimum force, engine buzz and shift kick, a switch per FFB effect, the gearbox, the [external handbrake](../using/hardware/handbrake.md), the HUD widgets and the debug tools; other FFB tuning is still constants in the code. See [Settings](../using/settings.md). The kill-FFB hotkey is Pause. |

# Language

Rust with red4ext-rs ([task 2](../tasks/02-plugin-language.md)); no C++ glue has been needed so far. A CET Lua mod sits alongside for the overlays, telemetry exploration and the startup drive-model changes.
