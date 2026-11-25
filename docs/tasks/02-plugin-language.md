---
type: Task
title: "Task 2: Plugin language"
description: Rust (red4ext-rs) or C++ (RED4ext SDK) for the plugin? Decided; Rust.
tags: [task, red4ext, rust]
status: stable
task_result: decided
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

**Decided: Rust**, with red4ext-rs for the plugin shell. This was a project decision; the in-game hello-world test hasn't been run. It happens on the way to [task 3](03-device-ffb-in-game.md), which needs the plugin loaded in the game. If red4ext-rs turns out to be missing something, fall back to C-ABI glue for that piece only.

# What to check while building

- A per-tick callback or hookable game-loop function
- RTTI type and function lookup (needed so we don't depend on raw offsets; see [Risks](../risks.md))
- Access to the player's vehicle and its blackboard ([task 5](05-vehicle-telemetry.md))
- Function hooking (detours) for `XInputGetState` / `XInputSetState`

# Findings
