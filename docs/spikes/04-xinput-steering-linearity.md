---
type: Spike
title: "Spike 4: XInput steering linearity"
description: Is XInput steering linear, or does the game smooth and limit it?
tags: [spike, input, steering, xinput]
status: draft
spike_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Question

Is steering through XInput linear? This spike decides between input injection Option A (hook `XInputGetState`) and Option B (write the vehicle's steering input directly). See [Architecture](../architecture.md#components) and the top item in [Risks](../risks.md).

# Pass

Sweep the stick from -1 to +1 in 0.05 steps at several speeds. The car's steering angle follows the input, with no visible smoothing and no speed-dependent limit.

# If it fails

Find where the vehicle stores its steering input and write it directly (Option B).

# Method

Needs per-tick telemetry from [spike 5](05-vehicle-telemetry.md) to log the road-wheel steer angle next to the injected stick value.

# Result

Pending.

# Findings

- Decision (A or B):
- Steering input field / call site (if B):
