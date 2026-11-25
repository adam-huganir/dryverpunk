---
type: Risk Register
title: Risks
description: Known project risks, their effects and mitigations.
tags: [risks]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Top risk

The game's own steering filter was the biggest risk, and [task 4](tasks/04-xinput-steering-linearity.md) got around it (2026-11-25). The biggest open risk is now the game version: Option B writes raw field offsets for exe 3.0.88.46235 (game 2.5), and a patch would break it.

# Register

| Risk | Effect | Mitigation |
| --- | --- | --- |
| Game smooths or limits stick steering | Vague, laggy wheel | Done ([task 4](tasks/04-xinput-steering-linearity.md)): Option B writes the vehicle's inputs directly, and `startup_tweaks.lua` removes the drive model's smoothing and speed limit for every car at CET startup. |
| Game patch moves offsets | Plugin breaks, or closes the game at load (RED4ext terminates on a missing address hash) | Pin 2.5. Option B depends on raw `vehicle::BaseObject` offsets (`0x264`–`0x278`) and a sanity check that can't catch every move; keep them in `vehicle_input.rs`. Prefer RTTI lookups where they exist. |
| No tire data reachable | Aligning torque is estimated from body motion | Accept for v1. The slip estimate is good enough to feel the front wash out ([FFB model v1](ffb/model-v1.md)). |
| VR Port is experimental and changes often | Our patch to it breaks | Keep the change small and behind one flag; offer it upstream |
| Two mods hooking the same input path | Double or fighting input | Our plugin is the only XInput or steering hook; remove Limitless Bridge, x360ce and similar tools ([Mods](references/mods.md)) |
| FFB stuck on after a crash | Wheel pulls hard with no game | Watchdog, plus releasing effects on exit; G HUB resets the device on reconnect ([Safety rules](ffb/safety.md)) |
| Device enumeration order changes | Wrong device or axis | Match the G923 by VID and PID, not by index |
| Direct writes bypass the game's input contexts | Pedals move the car in scenes with locked driving or autodrive | Gated on window focus only. Scene and autodrive gating is a Phase 1 item ([task 4](tasks/04-xinput-steering-linearity.md)). |
| Steering pass-through applies to every car | Some cars may handle badly without the game's smoothing | Checked on three cars so far (2026-11-25). Per-car values are possible, since `startup_tweaks.lua` computes them from each original. |
