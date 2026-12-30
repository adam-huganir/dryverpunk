---
type: Risk Register
title: Risks
description: Key technical risks and mitigations.
tags: [risks]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

Top risk: **game patches moving raw memory offsets or address hashes.** All offsets live under `crates/plugin/src/game/offsets/` gated by exact exe build (2.50 / 2.51); unknown builds leave vehicle memory untouched.

| Risk | Effect | Mitigation |
| --- | --- | --- |
| Game patch shifts offsets or hashes | Wrong reads/writes or load crash | Strict build table (2.50 / 2.51); back-pointer probe for physics pointers; disable hooks on unknown exes ([Memory layout](../internals/memory-layout.md)). |
| Tire data unreadable | Aligning torque loses grip lightening and front buzz | Accepted: lateral force still plays at full weight without wheel data. |
| CyberpunkVR Port ABI changes | VR features break | Lazy symbol/shared-memory resolution with clean fallback ([VR compatibility](../using/vr-compatibility.md)). |
| Conflicting input hooks | Double/fighting inputs | Don't run alongside Limitless Bridge, x360ce, or competing steering hooks. |
| Stuck FFB after crash | Wheel holds torque | 100 ms watchdog, effect release on unload, `Pause` kill switch ([Safety rules](ffb/safety.md)). |
| Invalid memory writes (gearbox / poke) | Game crash | Validate gear values before writing; scope `Transmission::ChangeGear` hook strictly to `PLAYER_TRANSMISSION`. |
| Device index changes | Wrong wheel/axis | Match by USB VID:PID (`WheelProfile` / binds), never DirectInput index. |
| Direct writes bypass input contexts | Pedals act during locked scenes/autodrive | Focus + menu/VR/autodrive gating; refine scene checks as needed. |
