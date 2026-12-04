---
type: Task
diataxis: record
title: "Task 2: Plugin language"
description: Rust (red4ext-rs) or C++ (RED4ext SDK) for the plugin? Rust; the plugin loads and ticks in game 2.5.
tags: [task, red4ext, rust]
status: stable
task_result: pass
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
verified:
  - by: human:adam
    at: 2026-11-24
---

# Question

Should the plugin be written in Rust with [red4ext-rs](../references/tools.md) or in C++ with the RED4ext SDK?

# Pass

A hello-world plugin loads and logs once per game tick.

# If it fails

Use C++ for the plugin shell. Rust can still be a static lib behind a C ABI.

# Result

**Pass: Rust**, with red4ext-rs for the plugin shell. The language was a project decision. On 2026-11-24 the plugin loaded in game 2.5 ("cyber-dryver (version: 0.1.0) has been loaded" in the RED4ext log, under the project's earlier name) and logged from the `Running` state's per-frame update until the game exited. If red4ext-rs turns out to be missing something later, fall back to C-ABI glue for that piece only.

# What to check while building

- A per-tick callback or hookable game-loop function
- RTTI type and function lookup, to depend on raw offsets as little as possible (Option B still uses raw offsets; see [Risks](../design/risks.md))
- Access to the player's vehicle and its blackboard ([task 5](05-vehicle-telemetry.md))
- Function hooking (detours) for `XInputGetState` / `XInputSetState`

# Findings

- red4ext-rs `v0.11.2` (git tag; not published on crates.io) builds a plugin that exports `Main`, `Query` and `Supports` ([Development](../contributing/development.md)).
- Per-tick hook: `SdkEnv::add_listener(StateType::Running, StateListener::default().with_on_update(..))`. `on_update` runs every frame of the main loop, menus included.
- Logging: `red4ext_rs::log::{info, warn, error}` with the plugin's `SdkEnv`, written by RED4ext.
- Hooks: `SdkEnv::attach_hook` with `hooks!` storage. Used for the `XInputGetState` detour and the `UpdateVehicleCameraInput` detour ([task 4](04-xinput-steering-linearity.md)).
- `Plugin::RUNTIME` defaults to runtime-independent. Game 2.5 compatibility is only proven by loading the plugin in the game.
- RED4ext names the plugin's log after the DLL file: `red4ext/logs/dryverpunk_plugin-<timestamp>.log`.
- `Running` updates follow the frame rate: median 47/s, up to 80/s, and as low as 5/s while the game is in the background (first session, 2026-11-24).
- On exit, `on_exit` of `Running` fires before `on_unload`, so force is released at the first of the two.
