---
type: Task
title: "Task 6: Rumble source"
description: How is controller rumble produced, and can it be tied to in-game events?
tags: [task, rumble, xinput, texture]
status: draft
task_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Question

How is rumble produced? Can `XInputSetState` calls be tied to in-game events (collision, road surface, weapons)? This feeds the Phase 3 texture layer ([Overview](../design/overview.md#roadmap)).

# Pass

Logged `XInputSetState` calls are matched to in-game events.

# If it fails

Treat rumble as unlabeled intensity only.

# Result

Pending.

# Findings

- Event names or call sites that produce rumble:
- 2026-11-30: the plugin detours `XInputSetState` for controller 0 (`crates/plugin/src/input/xinput.rs`). The game's two motor levels are in the [telemetry CSV](05-vehicle-telemetry.md) (`game rumble left`, `game rumble right`) and `.drvp` recordings (`xinput_rumble`; the plugin log's tick line until 2026-12-19), and they're dropped by default (`input.game_rumble` off), because the [G923](../using/hardware/g923.md) Xbox edition may turn them into rim torque ([08.2](08-ffb/08.2-centering.md#high-speed-centering)). The recorded levels are a start for tying rumble to events.
