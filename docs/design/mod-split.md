---
type: Architecture
title: Split into mods
description: Dryverpunk becomes separate downloads (input with force feedback, and feel), each its own RED4ext DLL on shared library crates, with the tires as the line between them.
tags: [architecture, red4ext, crates, release]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-20
---

# Split into mods

**Draft for the owner's review. Nothing is built yet, and the names are placeholders.**

Today Dryverpunk is one plugin ([Architecture](architecture.md)). It becomes separate downloads, each its own RED4ext DLL, built from one workspace on shared library crates. Each mod has its own version and release. Features stay as they are now.

# The parts

| Part | Ships as | What it is |
| --- | --- | --- |
| **Input** | A DLL and a mod | Controls, input-agnostic in design: devices, binds, the mapping, steering injection and its curve, the whole manual gearbox, PRND, car controls and blinkers, the steering speed-taper patch, and VR input compatibility. Pads get a place in the design, but only the wheel is built for now. |
| **FFB** | Its own crate, inside the input DLL | Force feedback: the model, the device thread and rev lights. It needs the wheel that input owns. |
| **Feel** | A DLL and a mod | Changes to how the car drives. Nothing is written yet; the first planned piece is traction. |
| **Shared** | Library crates every DLL links | Pure logic, game access, recordings and telemetry, settings and natives plumbing, diagnostics |
| **Overlay** | A separate tool, as now | |

**The line between input and feel is the tires.** Feel owns anything that changes the car's own physics: traction first, plus rolling resistance and air drag. Input owns everything the driver controls, including the manual gearbox with its stalls, clutch slip, hold and rev matching. The taper patch goes to input, because it exists for wheel steering.

# What moves where

From today's files. `tick/mod.rs` is the one file that splits across parts: each DLL gets its own tick loop.

| Part | From `src/` | From `plugin/src/` |
| --- | --- | --- |
| Shared: logic | `signal`, `car`, `steering` | |
| Shared: game access | | `game/offsets/`, `game/mem.rs`, `game/types.rs`, `game/systems.rs`, `game/player_vehicle.rs`, `game/wheel_phys.rs`, `game/engine.rs`, `game/memscan.rs` |
| Shared: recordings and telemetry | `drvp/`, `telemetry_export/`, `zip` | `tick/recording.rs`, `device/record.rs`, `natives/recording.rs`, `report.rs` |
| Shared: plumbing and diagnostics | | The settings machinery (`settings/{mod,value,reds,legacy}.rs`; each mod keeps its own `schema`), `natives/mod.rs`, `natives/index_tables.rs`, `env_scan.rs`, `triage.rs`, `log.rs`, `version.rs`, `paths.rs`, `window.rs`, `atomic.rs` |
| Input | `directinput/`, `profile/`, `input`, `pad`, `gearbox`, `clutch`; the `binds/` crate | `input/`, `tick/mapping.rs`, `tick/prnd.rs`, `tick/blinker.rs`, `game/input_hook.rs`, `game/gear_hook.rs`, `game/transmission.rs`, `game/clutch_hook.rs`, `game/shift_sound.rs`, `game/steer_taper.rs`, `vr.rs`, `vr_mounts.rs`, `natives/{input,car,hud,vr,status,settings}.rs` |
| FFB | `ffb/` | `device/mod.rs`, `rev_lights.rs`, `natives/telemetry.rs` |
| Feel | `drag` | `game/resistance.rs` |

`directinput/` belongs to input, but FFB plays its effects through the same wheel handle. Both are in one DLL, so they share it in process.

# Order

1. This page is reviewed and settled.
2. Empty crates are created in the workspace, with today's code untouched.
3. Code is ported area by area straight into its crate, following [Code style](../contributing/code-style.md) and the priority on [task 16](../tasks/16-core-rewrite.md).
4. The old `src/` and `plugin/` go when nothing uses them.

The CET Lua and the redscript stay shared for now, and split when feel ships something.

# Open questions

- **Runtime contact between DLLs.** FFB lives inside input, so input and FFB share state in process. Feel needs nothing from input. Does anything need to cross between DLLs (for example, feel's state in input's `.drvp` recordings)? If so, how: exported functions, shared memory, or redscript?
- **Runtime parts of the shared crates.** Two DLLs linking the same crate get two copies of it. Is that fine for each shared service (recordings, the offsets scan, settings), or does one DLL own a service the others use?
- **Settings pages.** Each mod gets its own Mod Settings page. How do they share the master switch and the debug tools?
- **Releases and Nexus.** Per-mod versions need per-mod tags, changelogs, `nexus/` folders and CI version checks. Is input the existing Nexus page, with feel as a new one?
- **Names.** The mods and the crates.
