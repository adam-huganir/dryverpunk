---
type: Architecture
title: Split into mods
description: Dryverpunk becomes two RED4ext DLLs on shared library crates, input (with force feedback) and a feel add-on, with the tires as the line between them.
tags: [architecture, red4ext, crates, release]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-20
---

# Split into mods

**Draft. The open questions are answered and the crates exist. `signal`, `car` and `steering` have moved into `dryverpunk-logic`.**

Today Dryverpunk is one plugin ([Architecture](architecture.md)). It becomes two RED4ext DLLs, input and feel, built from one workspace on shared library crates. Input is the main mod, and feel is an add-on to it. Features stay as they are now.

**1.0 ships as one DLL.** The crates stay separate, but the feel DLL and `dryverpunk-link` wait until feel has code of its own. Until then, rolling resistance and air drag ship in the one DLL.

# The parts

| Part | Ships as | What it is |
| --- | --- | --- |
| **Input** | A DLL and a mod | Controls, input-agnostic in design: devices, binds, the mapping, steering injection and its curve, the whole manual gearbox, PRND, car controls and blinkers, the steering speed-taper patch, and VR input compatibility. Pads get a place in the design, but only the wheel is built for now. |
| **FFB** | Its own crate, inside the input DLL | Force feedback: the model, the device thread and rev lights. It needs the wheel that input owns. |
| **Feel** | A DLL and a mod | Changes to how the car drives. Nothing is written yet; the first planned piece is traction. |
| **Shared** | Library crates every DLL links | Pure logic, game access, recordings and telemetry, settings and natives plumbing, diagnostics |
| **Overlay** | A separate tool, as now | |

**The line between input and feel is the tires.** Feel owns anything that changes the car's own physics: traction first, plus rolling resistance and air drag. Input owns everything the driver controls, including the manual gearbox with its stalls, clutch slip, hold and rev matching. The taper patch goes to input, because it exists for wheel steering.

# Crates

| Crate | Folder | Kind | Holds |
| --- | --- | --- | --- |
| `dryverpunk-input` | `crates/input/` | `cdylib`, `dryverpunk_input.dll` | The input mod |
| `dryverpunk-ffb` | `crates/ffb/` | Library, linked by input | Force feedback |
| `dryverpunk-feel` | `crates/feel/` | `cdylib`, `dryverpunk_feel.dll` | The feel mod |
| `dryverpunk-logic` | `crates/logic/` | Library | Pure logic |
| `dryverpunk-game` | `crates/game/` | Library | Game access |
| `dryverpunk-record` | `crates/record/` | Library | Recordings: the `.drvp` format, each drive's file, its metadata, bug reports |
| `dryverpunk-plumbing` | `crates/plumbing/` | Library | Settings and natives machinery, diagnostics |
| `dryverpunk-link` | `crates/link/` | Library | The shared memory between the DLLs |

The dependencies, added as code lands: input on FFB, binds and every shared crate; FFB and the other shared crates on logic; feel on logic, game, plumbing and link.

Both DLLs link the shared crates, so each gets its own copy. That's fine while the crates stay small. One workspace version and one release keep the copies from drifting apart.

# What moves where

From today's files. `tick/mod.rs` is the one file that splits across parts: each DLL gets its own tick loop.

| Part | From `crates/core/src/` | From `crates/plugin/src/` |
| --- | --- | --- |
| Shared: logic | `signal`, `car`, `steering` | |
| Shared: game access | | `game/offsets/`, `game/mem.rs`, `game/types.rs`, `game/systems.rs`, `game/player_vehicle.rs`, `game/wheel_phys.rs`, `game/engine.rs`, `game/memscan.rs` |
| Shared: recordings | `drvp/` and `zip` (moved), `telemetry_export/recorder` (moved: `Recording`) | `report.rs` (moved; `reveal` went to plumbing) |
| Shared: plumbing and diagnostics | | The settings machinery (`settings/{mod,value,reds}.rs`; each mod keeps its own `schema` and `migrations`; `saved_settings` is there already), `natives/mod.rs`, `natives/index_tables.rs`, `env_scan.rs` (moved, without the controller list), `triage.rs`, `log.rs`, `version.rs`, `paths.rs` (moved), `window.rs` |
| Input | `directinput/`, `profile/`, `input`, `pad`, `gearbox`, `clutch`, `telemetry_export/{frame,forza,sender}` and `Sample` (moved, with the `hardware` section); the `crates/binds/` crate | `input/`, `natives/recording.rs`, `tick/recording.rs`, `tick/mapping.rs`, `tick/prnd.rs`, `tick/blinker.rs`, `game/input_hook.rs`, `game/gear_hook.rs`, `game/transmission.rs`, `game/clutch_hook.rs`, `game/shift_sound.rs`, `game/steer_taper.rs`, `vr.rs`, `vr_mounts.rs`, `natives/{input,car,hud,vr,status,settings}.rs` |
| FFB | `ffb/`, `telemetry_export/model.rs` (moved) | `device/mod.rs`, `device/record.rs`, `rev_lights.rs`, `natives/telemetry.rs` |
| Feel | `drag` | `game/resistance.rs` |

**Recordings.** `record` knows the format and when a drive's file opens and closes, but not the car: each stream lives with the crate that owns its data (`frame` and the UDP telemetry in input, `ffb_model` and `device` in FFB, `phys` in game access) and registers itself through the file's `Sink`. The metadata has a section per owner (`recording` from `record`, `environment` and `settings` from plumbing, `hardware` from input, `car` with its `Spec` from game access); the section types live with their owners. The meta and schema chunks stay JSON in the binary file.

`directinput/` belongs to input, but FFB plays its effects through the same wheel handle. Both are in one DLL, so they share it in process.

# Order

1. This page is reviewed and settled.
2. Empty crates are created in the workspace, with today's code untouched.
3. Code is ported area by area straight into its crate, following [Code style](../contributing/code-style.md) and the priority on [task 16](../tasks/16-core-rewrite.md).
4. The old `crates/core/src/` and `crates/plugin/` go when nothing uses them.

The CET Lua and the redscript stay shared for now, and split when feel ships something.

# Decisions

- **1.0 is one DLL:** a second DLL needs shared memory and its own tick loop, and gives players nothing until feel has code. The decisions below on two DLLs apply from then.
- **Runtime contact:** what crosses between the DLLs goes through shared memory (`dryverpunk-link`). Input and FFB share state in process.
- **Shared crates:** each DLL links its own copy. Fine while the crates stay small, with the versions kept in step.
- **Versions and Nexus:** one workspace version and one release for both DLLs, and one Nexus page. Input is the main mod and feel an optional add-on to it. Feel may become independent later.
- **Names:** input and feel for now.

# Open questions

- **Settings pages.** Each mod gets its own Mod Settings page. They probably don't need to share the master switch or the debug tools; to be settled when feel has settings.
- **What crosses the link.** Nothing yet: feel has no code. Decided when feel needs something from input, or input records something from feel.
