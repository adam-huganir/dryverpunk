---
type: Requirements
title: Safety rules
description: Zero-force gate, fade-in, watchdog, and kill switch.
tags: [ffb, safety, watchdog]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Rules

- **Zero force** whenever: not driving, game paused/loading, menu or photo mode open, time dilation <0.95 (radial/scanner), desktop window unfocused (unless VR OpenXR heartbeat is active with `vr.allow_unfocused`), VR menu open (`CyberpunkVR_Hands_Shared[81]`), kill switch active, or **100 ms watchdog** expired (no vehicle tick or stale frame target).
- **Fade-in:** Ramp force back smoothly over ~0.5 s after any zero-force state; never step abruptly.
- **Kill switch:** `Pause` key (hardcoded, works in any window while the game runs) or the `controls.ffb_toggle` bind stops the force; a second press brings it back. It isn't saved, and each press shows a HUD message and is logged.
- **`ffb.enabled = off`:** no force, and the kill switch does nothing (its message says so). Switching it back on always gives force, also after a kill (`crates/plugin/src/tick/ffb_switch.rs`).
- **Clean shutdown:** Stop and release all DirectInput effects on plugin unload / game exit.

Implemented in `crates/core/src/ffb/safety.rs` and evaluated every tick on the device thread (`crates/plugin/src/device/`). (`gameTimeSystem.IsPausedState` is unused because it reads true while driving.)
