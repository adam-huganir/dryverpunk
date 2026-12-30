---
type: Architecture
title: Split into mods
description: Crate split and future two-DLL architecture (Input+FFB vs Feel).
tags: [architecture, red4ext, crates, release]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-20
---

Dryverpunk is refactoring into modular workspace crates ([Task 16](../tasks/16-core-rewrite.md)) designed for two future RED4ext mods split **at the tires**:
- **Input (+ FFB):** Everything the driver controls (devices, binds, steering/taper, gearbox/PRND, car controls, VR, FFB, rev lights, UDP telemetry).
- **Feel (future add-on):** Vehicle physics overrides (traction, rolling resistance, air drag).

**1.0 ships as one DLL.** Separate crates stay, while the second DLL and `dryverpunk-link` shared-memory bridge wait until Feel has standalone features.

# Workspace crates

| Crate | Kind | Role |
| --- | --- | --- |
| `dryverpunk-input` | `cdylib` / `rlib` | Input mod: gearbox, UDP telemetry, `frame` stream, `hardware` meta, binds/devices/hooks (migrating). |
| `dryverpunk-ffb` | lib | FFB model, device thread, rev lights, `ffb_model` & `device` streams (linked into Input). |
| `dryverpunk-feel` | `cdylib` (later) | Feel add-on: `drag`, `resistance`, future traction mods. |
| `dryverpunk-logic` | lib | Pure shared math: `steering`, `car` (`Chassis`, `Spec`, `gear`), `time`. |
| `dryverpunk-game` | lib | Shared game memory access: offsets, physics, engine, systems, `memscan`. |
| `dryverpunk-record` | lib | `.drvp` v3 format, `Recording` lifecycle, bug report zip. |
| `dryverpunk-plumbing` | lib | Settings/natives machinery, `saved_settings`, `env_scan`, `paths`, `reveal`, `triage`. |
| `dryverpunk-link` | lib (later) | Shared memory bridge between Input and Feel DLLs. |
| `input-binds` (`crates/binds/`) | lib | Standalone, dependency-free bind & gesture crate. |
| `dryverpunk-overlay` | bin | Standalone `.drvp` video overlay renderer. |

**Decisions:** Single workspace version and release; each DLL links its own copy of small shared crates; recording streams and metadata sections live with their owning crates; old `crates/core/` and `crates/plugin/` are retired once porting finishes.
