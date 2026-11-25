---
type: Spike
title: "Spike 3: Device and FFB in game"
description: Can the plugin open the G923 and play FFB from inside the game?
tags: [spike, g923, ffb, directinput, sdl3]
status: draft
spike_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Question

Can the plugin open the [G923](../hardware/g923.md) and play force feedback from inside the game process?

# Pass

SDL3 or DirectInput8 plays a constant force on a key press while the game has focus.

# If it fails

Try exclusive vs non-exclusive cooperative level, and the game's window handle.

# Result

Pending.

# Findings

- VID/PID, axis indices and shifter button indices (copy into [G923](../hardware/g923.md#device-map-to-measure)):
- Cooperative level that works:
