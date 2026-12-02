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

# Implementation

`plugin/src/ffb.rs` ([task 08.10](../tasks/08-ffb/08.10-safety-gate.md)): the gate and fade are in place, the kill switch is **Pause** (formerly F8; moved on 2026-12-02 to avoid colliding with CyberpunkVR Port's `xr_menu_rect` hotkey), and the watchdog watches the game's per-tick input update for the player's car. That update stops in the pause menu and while loading but keeps running in photo mode and the hub menus (map, inventory, progress), so the gate also asks the photo mode system each tick (confirmed; the time system's paused state isn't used since 2026-11-30, because it reads true while driving), takes the `UI_System` blackboard's `IsInMenu` from the CET mod for the hub menus (confirmed), closes when the world's time dilation drops below 0.95 (radial menu, scanner; confirmed), and closes when CyberpunkVR Port's `kMenuOpen` slot (`[81]`) is nonzero in VR. Output is clamped and scaled by the master gain ([task 08.9](../tasks/08-ffb/08.9-output-shaping.md)). Since 2026-11-30 the gate runs on the device thread at 500/s ([Update rate](model-v1.md#update-rate)): focus (the desktop window, or `device::Frame::vr_focused` from the OpenXR heartbeat when `vr.allow_unfocused` is on; [VR compatibility](../vr-compatibility.md)) and the kill switch are checked every device tick, and a game-frame target older than 100 ms also closes the gate (`watchdog`), so a stopped or hung game loop can't leave a force on. The thread drops the wheel, stopping every effect, when the game's Running state exits.

# Rationale

The G923's torque is low ([G923](../hardware/g923.md)), so these rules are mainly about comfort and not getting surprised. They also cover the "FFB stuck on after a crash" item in [Risks](../risks.md).
