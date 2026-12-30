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
- **Kill switch:** `Pause` key (hardcoded, always active when focused), `controls.ffb_toggle` bind, or `ffb.enabled = off`.
- **Clean shutdown:** Stop and release all DirectInput effects on plugin unload / game exit.

Implemented in `crates/core/src/ffb/safety.rs` and evaluated every tick on the device thread (`crates/plugin/src/device/`). (`gameTimeSystem.IsPausedState` is unused because it reads true while driving.)
