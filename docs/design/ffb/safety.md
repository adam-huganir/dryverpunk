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
- Clamp output to `gain` ([FFB model](model.md)), and add a hotkey that kills FFB.
- Stop and release all effects on plugin unload and on game exit.

# Implementation

`crates/core/src/ffb/` and `crates/plugin/src/device/` ([task 08.10](../../tasks/08-ffb/08.10-safety-gate.md) has the gate states and the in-game checks). The gate runs on the device thread at 500/s ([Update rate](model.md#update-rate)) and closes when any of these holds:

- **Kill switch:** its key, **Pause** (game focused; fixed since 2026-12-11, so no setting can leave the kill switch without a key), or the FFB on/off bind (`controls.ffb_toggle`; the wheel's FFB toggle button by default). `ffb.enabled` off does the same, and switching it on clears the kill switch (2026-12-20). Each change is logged and shown on the HUD's warning line.
- **No focus:** the game window isn't in front. In VR with `vr.allow_unfocused` on, the OpenXR heartbeat counts as focus (`device::Frame::vr_focused`; [VR compatibility](../../using/vr-compatibility.md)).
- **Not driving:** the player isn't the driver.
- **Menus and photo mode:** the photo mode system, the `UI_System` blackboard's `IsInMenu` (pushed by the CET mod; hub menus), the world's time dilation below 0.95 (radial menu, scanner), and in VR CyberpunkVR Port's menu slot (`[81]`). All confirmed in game.
- **Watchdog:** the game's per-tick input update for the player's car hasn't run in 100 ms (pause menu, loading, a stalled game), or the game-frame target is older than 100 ms, so a hung game loop can't leave a force on.

Output is clamped and scaled by the master gain ([task 08.9](../../tasks/08-ffb/08.9-output-shaping.md)). The thread drops the wheel, stopping every effect, when the game's Running state exits.

The time system's paused state isn't used: it reads true while driving (2026-11-30). The kill switch was F8 until 2026-12-02, when it moved to Pause because CyberpunkVR Port uses F8.

# Rationale

The G923's torque is low ([G923](../../using/hardware/g923.md)), so these rules are mainly about comfort and not getting surprised. They also cover the "FFB stuck on after a crash" item in [Risks](../risks.md).
