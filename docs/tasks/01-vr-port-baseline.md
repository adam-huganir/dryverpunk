---
type: Task
diataxis: record
title: "Task 1: VR Port baseline"
description: Does the game run with the VR Port and all its dependencies? Done; it works on 2.5.
tags: [task, vr, setup]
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

Does Cyberpunk 2077 run with the [CyberpunkVR Port](../references/mods.md) and all its dependencies (RED4ext, CET, redscript, ArchiveXL, TweakXL, Codeware 1.20+, Input Loader and others)?

# Pass

Driving works in the headset with hand steering.

# If it fails

Pin to whatever game version the port's latest commit targets.

# Result

**Pass.** The VR Port works on game version 2.5, confirmed by the user from their own setup. The project targets 2.5 instead of the 2.31 the original plan assumed.

# Findings

- Game version: 2.5
- Dependency versions: not recorded yet
