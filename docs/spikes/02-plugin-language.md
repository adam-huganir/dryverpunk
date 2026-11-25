---
type: Spike
title: "Spike 2: Plugin language"
description: Rust (red4ext-rs) or C++ (RED4ext SDK) for the plugin?
tags: [spike, red4ext, rust]
status: draft
spike_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Question

Should the plugin be written in Rust with [red4ext-rs](../references/tools.md) or in C++ with the RED4ext SDK?

# Pass

A hello-world plugin loads and logs once per game tick.

# If it fails

Use C++ for the plugin shell. Rust can still be a static lib behind a C ABI.

# What to check

- A per-tick callback or hookable game-loop function
- RTTI type and function lookup (needed so we don't depend on raw offsets; see [Risks](../risks.md))
- Access to the player's vehicle and its blackboard ([spike 5](05-vehicle-telemetry.md))
- Function hooking (detours) for `XInputGetState` / `XInputSetState`

# Result

Pending.

# Findings
