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
     │          │   XInputGetState hook (pad buttons)      ▲               (pause/menu/focus/watchdog)  │
     │          │   B: write vehicle steer/throttle (used)  │                                            │
     │          │          │                                 │                                            │
     │          │          ▼                                 │                                            │
     │          │   Game vehicle ──── per-tick state ──► Telemetry (speed, RPM, gear, v, yaw, slip est.)  │
     │          │                                            │                                            │
     │          │   XInputSetState hook ──► rumble ──────────┘ (captured; mixing in is Phase 3)           │
     │          │                                            └──► UDP out (Forza Data Out) & .drvp dump      │
     │          │ Config: Mod Settings page (game menu) → plugin settings                               │
     └──────────┴────────────────────────────────────────────────────────────────────────────────────────┘
```

# Crates

The Rust code is two crates ([Layout](../contributing/development.md#layout) lists every path). `dryverpunk` (`crates/core/src/`) holds what doesn't need the game: the DirectInput device layer, the wheel profiles, the FFB model, the gearbox logic and the steering math. It builds and is tested without the game, and the bench probes (`crates/core/examples/`) use it. `dryverpunk-plugin` (`crates/plugin/`) is the RED4ext plugin: the game loop (`tick/`), what touches the game (`game/`), the other input devices (`input/`), the device thread (`device/`), the settings, and the natives the scripts call (`natives/`).

# Components

| Component | Job | Notes |
| --- | --- | --- |
| Device layer | Open wheel, pedals, shifter; read axes and buttons; play FFB | Raw DirectInput8 (`crates/core/src/directinput/`), exclusive and background with the game window. Opens the first force-feedback controller, preferring one with a known profile (`crates/core/src/profile/`); the profile and the settings give the axes, buttons, rotation and force sign ([Wheels](../using/hardware/wheels.md)). Owns a constant force, the device's spring, damper and friction condition effects, and a sine vibration; strengths are set each device tick and run in the wheel's firmware. A device thread (`crates/plugin/src/device/`) owns the wheel and reads and drives it at 500/s, apart from the game frame ([Update rate](ffb/model.md#update-rate)). See [G923](../using/hardware/g923.md) and [task 3](../tasks/03-device-ffb-in-game.md). |
| Input injection | Get steering, throttle and brake into the game | Detour `UpdateVehicleCameraInput` and write TurnX, throttle and brake into the player vehicle each tick (`crates/plugin/src/game/input_hook.rs`), active whenever `general.enabled` is on. Feeding the wheel in as an Xbox stick was dropped (2026-12-03), and the remaining `input.mode` setting was removed (2026-12-04) since `general.enabled` already disables wheel input ([log](../log.md)). The drive model's own smoothing and speed limit are removed for every car at CET startup (`cet/dryverpunk/startup_tweaks.lua`). Decided in [task 4](../tasks/04-xinput-steering-linearity.md). **Buttons** go through the `XInputGetState` hook as pad buttons (`pad_buttons.rs`), so the game's own pad bindings apply; gears are written to memory instead ([Input mappings](../using/input-mappings.md)). |
| Telemetry | Read vehicle state every tick | Speed, RPM and gear are on the vehicle blackboard; linear velocity and heading come from the vehicle. Yaw rate, lateral velocity, body slip and g are derived. There's no script-visible angular velocity, steering angle or tire data. The plugin reads what the FFB and gearbox need on the game thread (`crates/plugin/src/game/player_vehicle.rs` and `systems.rs`: speed, velocity and heading, in the air, the game's wheel slip, pause, photo mode and time dilation); CET Lua reads the rest for the `.drvp` recording's `cet` stream and the Dryverpunk debug window's export telemetry section (`telemetry.lua`, `vehicle_data.lua`, `export_telemetry.lua`) and passes the car's full lock, gear count and the blackboard gear and RPM to the plugin. See [task 5](../tasks/05-vehicle-telemetry.md). |
| FFB model | Turn vehicle state into torque | `crates/core/src/ffb/`. The plan is [FFB model](ffb/model.md); what's built differs and is recorded per effect in [task 8](../tasks/08-ffb.md) (for example [aligning torque](../tasks/08-ffb/08.1-aligning-torque.md) from lateral acceleration and the grip in use from the front tires' slip angle, and the device's condition effects for centering, damping and friction). |
| Safety gate | Zero or fade force outside active driving | Pause, menu, photo mode, loading, focus loss (in VR, OpenXR frame heartbeat counts as focused when `vr.allow_unfocused` is on; VR menu slot `[81]` closes the gate), not the driver, watchdog timeout. See [Safety rules](ffb/safety.md) and [VR compatibility](../using/vr-compatibility.md). |
| VR compatibility | Coexist with CyberpunkVR Port | `crates/plugin/src/vr.rs` lazily detects `cyberpunkvrport.dll`, maps `CyberpunkVR_Hands_Shared` read-only for OpenXR heartbeat, VR menu and weapon flags, suppresses `CyberpunkVR_WheelRoadCurve` while a wheel is active (restored on disable/unload), holds center in Direct mode, and optionally matches the VR Port's 325° cabin wheel lock or hides the HUD. See [VR compatibility](../using/vr-compatibility.md). |
| Rumble capture | Hook `XInputSetState` | `crates/plugin/src/input/xinput.rs` detours it for controller 0 and logs the two motor levels (0–65535, no direction). They're dropped by default (`input.game_rumble` off); mixing them into the force as texture is [Phase 3](overview.md#roadmap). See [task 6](../tasks/06-rumble-source.md). |
| Manual gearbox | H-shifter and clutch choose the gear | `crates/core/src/gearbox.rs` decides and `crates/plugin/src/game/transmission.rs` writes the transmission state found in memory, with the game's automatic blocked from CET. Game 2.50 only. See [task 9](../tasks/09-manual-gearbox.md). |
| Memory scan | Find state scripts can't see | `crates/plugin/src/game/memscan.rs` and `scripts/memscan.py`. See [Memory scan](../internals/memory-scan.md). |
| Telemetry out & debug dump | Stream Forza UDP telemetry & record `.drvp` dumps | `crates/input/src/telemetry/` (non-blocking, rate-limited `UdpSocket` fed from `crates/plugin/src/tick/mod.rs`). UDP encodes Forza Data Out Car Dash (311 B, FM7/FM23) and Horizon Dash (324 B, FH4/FH5) for Stryder-IT SIM Dashboard and SimHub (configured under Telemetry out in [Settings](../using/settings.md); off by default). Per-drive debug recordings (`debug.telemetry_dump`, or the record key) are [`.drvp` v3](drvp-format.md) files: one-time JSON metadata (game/mod versions, PC specs, DirectInput/XInput hardware, settings), then self-describing streams written by a writer thread (`crates/record/src/drvp/`) so the game and device threads only build rows: `frame` (the car, every FFB value, raw inputs, and the game's own driving input: the axes the input hook reads before writing the wheel's and actions from the redscript input listener `redscript/dryverpunk/input_actions.reds` via `Dryverpunk_GameAction`; no keyboard polling, so overlay typing can't leak), `phys`, `device`, `cet`, and `log`, `setting` and `marker` events. Decoded with `task telemetry:decode`. The environment scan (`crates/plumbing/src/env_scan.rs`) and the controller list (`crates/plugin/src/input/attached.rs`) run on background threads at load. |
| Config | Settings | Two Mod Settings pages in the game menu (**Dryverpunk** and **Dryverpunk: Advanced**), generated from the plugin's settings list (`crates/plugin/src/settings/`) and saved by Mod Settings. **Dryverpunk** holds everyday driving, transmission, HUD, wheel preferences, hotkeys, VR and UDP telemetry; **Dryverpunk: Advanced** holds FFB and driving feel tuning, a switch per FFB effect, custom wheel overrides, separate pedals, the [external handbrake](../using/hardware/handbrake.md), VR overrides and the debug tools. See [Settings](../using/settings.md). The kill-FFB hotkey is Pause. |

# Language

Rust with red4ext-rs ([task 2](../tasks/02-plugin-language.md)); no C++ glue has been needed so far. A CET Lua mod sits alongside for the overlays, telemetry exploration and the startup drive-model changes.
