---
type: Model Spec
title: FFB model
description: Two-stage FFB pipeline, effect summary, output shaping, and autodrive follow.
tags: [ffb, model, tuning]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Two-stage pipeline

1. **Game frame (`crates/core/src/ffb/`, 30–80 Hz):** `Ffb::effects` computes forces from vehicle state (aligning torque, impacts, vibration cues, and device spring/damper/friction targets).
2. **Device thread (`crates/plugin/src/device/`, `ffb.device_rate` = 250 / 500 / 1000 Hz):** Owns the wheel. Each tick reads rim position, applies [Safety rules](safety.md), high-speed centering/damper, slew limit, output shaping and soft lock, plays the result with the hits and vibrations on the [mixer](mixer.md), then writes changed DirectInput effects only (12–15 ms measured step latency at ≥250 Hz). Targets older than 100 ms trip the watchdog.

The frame stage only says what happens and how hard, from 0 to 1. How it feels (wave, pitch, decay, volume) is its track in `crates/core/src/ffb/sounds.rs`. Hits wait in a queue, so each plays exactly once.

# Effects

| Effect | Mechanism |
| --- | --- |
| Aligning torque | Constant force from lateral acceleration × front-tire slip grip window (`ffb.tire_peak_deg` 12° → `ffb.tire_fade_deg` 22°, 30% floor). Mass-weighted by $`(m/1500)^p`$ (0.7–1.4); off on bikes. |
| Centering, damping, friction | DirectInput spring/damper/friction by speed (`ffb.parking_weight` at standstill) + high-speed (>10 m/s) centering & damper (`ffb.centering*`). |
| Soft lock | Linear wall + damper past `steer.range_deg` (profile ramp 10° Logitech / 20° others), on its own track at full volume, scaled by `ffb.soft_lock` and `ffb.gain`. |
| Vibrations | Sent as constant force; the wheel's own periodic effects start over with every change, so they aren't used. All play together, the three strongest in full ([mixer rules](mixer.md#rules)): road texture by surface (one ripple per 0.5 m: 14 to 56 Hz in 7 steps, full from 12 m/s), front understeer buzz, rear slide rumble, RPM engine buzz, shift kick, stall/crank shudder. |
| Braking | Front wheels' slip ratio under the brake pedal: a 22 Hz buzz from 0.10 (half strength) to 0.30 (full), fading out from 8 to 3 m/s. Off on bikes. The game brakes just short of locking a wheel, so there is no lock-up cue. |
| Wheelspin | With the throttle over 0.2, the largest slip ratio of the wheels on the ground: a 60 Hz buzz from 0.2 (half strength) to 1.0 (full). |
| Flat tire | One wobble per turn of the flat wheel, up to 12 Hz: 0.12 front, 0.06 rear. A flat front tire also pulls toward its side: 0.08 at 10 m/s, up to 2.5× at 55 m/s, doubled by a full brake, at most 0.3. Both 30% when crawling; off on bikes. |
| Bumps | 6 Hz thump from the larger of two readings: a wheel's damper force against its 0.05 s average (starts at 2 kN, clear at 8 kN) and the front suspension's speed (0.15, 1.5 m/s; half on the way out). Under 30% of a clear bump is the road, not a bump. Half strength for a clear bump, rising toward full for harder ones. Shares `ffb.fx.thump`. |
| Impacts & landings | Directional jolts from per-tick velocity jumps or the game's collision force; a car on its side or roof is hit like one on its wheels; light steering while airborne. A hit plays three tracks, jolt, rattle and thump, all first pulling toward the side that was hit: 60% at 6 m/s, full at 20 m/s. A landing thumps 57% at a 6 m/s fall, full at 14 m/s. One crash can hit in several frames: a hit only adds what is stronger than what is left of the last one on its track. The device friction eases while a rattle or thump plays (gone at 0.2). |

# Output shaping

Total constant force $`T`$ is clamped ($`t = \min(|T|, 1)`$), lifted past the wheel deadband $`m`$ (profile `min_force`: 0.04 Logitech, 0 DD; linear ramp below $`r = 0.04`$ to stay continuous through center), and slew-limited:

```math
\text{out} = \operatorname{sign}(T) \begin{cases} m + (1 - m)\,t & t \ge r \\ \bigl(m + (1 - m)\,r\bigr)\,t / r & \text{otherwise} \end{cases}
```

The mixer adds the hits and vibrations. `ffb.gain` and the fade-in are its volume, and scale the wheel's own spring, damper and friction too.

# Autodrive rim follow

When `IsAutoDriveModeEnabled` is active, `Shaper` replaces aligning/centering with a spring (stiffness 5, cap 0.75, damper 0.0015 / (deg/s)) tracking the front wheels' mean angle mapped through `DirectSteering::rim_for` (or VR Port's cabin cubic when `vr.match_cabin_lock` is on) so taking over never jumps.
