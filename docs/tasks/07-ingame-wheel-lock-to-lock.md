---
type: Task
diataxis: record
title: "Task 7: In-game wheel lock-to-lock"
description: "What is the in-game steering wheel's lock-to-lock angle? Measured via CyberpunkVR Port: 130° vanilla (±65°), 325° with VR Port archive (±162.5°)."
tags: [task, vr, rotation]
status: stable
task_result: pass
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Question

What is the in-game steering wheel's lock-to-lock angle? [Phase 4](../design/overview.md#roadmap) needs it to match the physical [G923](../using/hardware/g923.md) angle to the in-game wheel.

# Pass

A measured degree value for 2–3 vehicle types.

# If it fails

Leave rotation matching for v2.

# Result

**Pass** (from [CyberpunkVR Port](https://github.com/dariulone/cyberpunk-vr-port)'s live measurements on game 2.5 — `docs/wheel-range-20261011.md`, `include/Anim/WheelRange.hpp`, `tools/driving_tests/wheel_ratio_graph.py`; MIT, credited in [Credits](../references/credits.md)).

Every road car shares `base/vehicles/common/gameplay/default_car_anim_graph.animgraph` (plus 39 road-car graph variants), where a single `animAnimNode_FloatTrackDirectConnConstraint` drives bone `steering_wheel_turn` on channel `RotY` from float track `steer_turn_rate` scaled by `mulFactor`:

- **Vanilla game (`mulFactor = 1.0`)**: **130° lock-to-lock (±65°)**. At drive-model turn input $`n \in [-1, 1]`$, the cabin wheel stands at $`44.95\,n + 20.05\,n^3`$ degrees, with ~0.1 s animation lag (`DampFloat` 300 units/s + `CriticalSpringDamp` `smoothTime` 0.1 s).
- **With CyberpunkVR Port's shipped `.archive` (`mulFactor = 2.5`)**: **325° lock-to-lock (±162.5°)**. At turn input $`n`$, the cabin wheel stands at $`112.375\,n + 50.125\,n^3`$ degrees, and the animation lag is removed (`smoothTime` 0.01 s, `DampFloat` 3000 units/s). Past ~165–180° per side, V's animated wrists twist because the driving animation has no hand-over-hand re-grip.

Dryverpunk's `vr.match_cabin_lock` setting ([VR compatibility](../using/vr-compatibility.md)) optionally overrides `steer.range_deg` to `325°` on cars while VR stereo is active and inverts $`112.375\,n + 50.125\,n^3`$ (`vr::cabin_input_for_angle`) so physical wheel angle matches CyberpunkVR Port's cabin wheel 1:1 with no center jump.

# Findings

| Vehicle | Type | Lock-to-lock vanilla (°) | Lock-to-lock with VR Port archive (°) |
| --- | --- | --- | --- |
| Porsche 911 Turbo (930) | Road car (sport) | 130 (±65) | 325 (±162.5) |
| Thorton Mackinaw | Road car (utility / truck) | 130 (±65) | 325 (±162.5) |
| All road cars (`default_car_anim_graph.animgraph`) | Road car (common graph) | 130 (±65) | 325 (±162.5) |
| Motorcycles | Bike (handlebars) | Native bar animation | Native bar animation (not scaled by VR Port archive) |
