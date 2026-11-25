---
type: Risk Register
title: Risks
description: Known project risks, their effects and mitigations; the game's steering filter is the biggest.
tags: [risks]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Top risk

The biggest risk is the game's own steering filter. If it can't be bypassed, the wheel will feel vague whatever the FFB does, so [spike 4](spikes/04-xinput-steering-linearity.md) comes first.

# Register

| Risk | Effect | Mitigation |
| --- | --- | --- |
| Game smooths or limits stick steering | Vague, laggy wheel | Option B: write steering into the vehicle input directly ([Architecture](architecture.md)) |
| Game patch moves offsets | Plugin breaks | Pin 2.31; use RTTI type and function lookups, not raw offsets; keep hooks in one module |
| No tire data reachable | Aligning torque is estimated from body motion | Accept for v1. The slip estimate is good enough to feel the front wash out ([FFB model v1](ffb/model-v1.md)). |
| VR Port is experimental and changes often | Our patch to it breaks | Keep the change small and behind one flag; offer it upstream |
| Two mods hooking the same input path | Double or fighting input | Our plugin is the only XInput or steering hook; remove Limitless Bridge, x360ce and similar tools ([Mods](references/mods.md)) |
| FFB stuck on after a crash | Wheel pulls hard with no game | Watchdog, plus releasing effects on exit; G HUB resets the device on reconnect ([Safety rules](ffb/safety.md)) |
| Device enumeration order changes | Wrong device or axis | Match the G923 by VID and PID, not by index |
