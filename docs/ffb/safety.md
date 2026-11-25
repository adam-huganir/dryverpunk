---
type: Requirements
title: Safety rules
description: When force must be zero, how it fades back in, and the watchdog and kill switch.
tags: [ffb, safety, watchdog]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Rules

- Force = 0 when: not the driver, game paused, menu or photo mode open, loading, game window not focused, or no vehicle update for more than 100 ms (watchdog).
- Fade force in over about 0.5 s after any zero-force state; never step from 0 to full.
- Clamp output to `gain` ([FFB model v1](model-v1.md)), and add a hotkey that kills FFB.
- Stop and release all effects on plugin unload and on game exit.

# Rationale

The G923's torque is low ([G923](../hardware/g923.md)), so these rules are mainly about comfort and not getting surprised. They also cover the "FFB stuck on after a crash" item in [Risks](../risks.md).
