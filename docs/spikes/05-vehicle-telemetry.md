---
type: Spike
title: "Spike 5: Vehicle telemetry"
description: What vehicle state can be read every tick?
tags: [spike, telemetry, vehicle]
status: draft
spike_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Question

What vehicle state can be read every tick? This feeds the [FFB model](../ffb/model-v1.md#inputs).

# Pass

Speed, RPM, gear, linear velocity and angular velocity are logged every tick.

# If it fails

Note which fields need physics internals (tire load, slip) and park them.

# Result

Pending.

# Findings

| Field | Source (type / blackboard key / function) | Units | Notes |
| --- | --- | --- | --- |
| Speed | | | |
| RPM | | | |
| Gear | | | |
| Linear velocity | | | |
| Angular velocity | | | |
| Steer angle | | | |
| Tire / slip | | | |
