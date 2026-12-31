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
2. **Device thread (`crates/plugin/src/device/`, `ffb.device_rate` = 250 / 500 / 1000 Hz):** Owns the wheel. Each tick reads rim position, applies [Safety rules](safety.md), high-speed centering/damper, slew limit, output shaping, master gain, and soft lock, then writes changed DirectInput effects only (12–15 ms measured step latency at ≥250 Hz). Targets older than 100 ms trip the watchdog.

# Effects

| Effect | Mechanism |
| --- | --- |
| Aligning torque | Constant force from lateral acceleration × front-tire slip grip window (`ffb.tire_peak_deg` 12° → `ffb.tire_fade_deg` 22°, 30% floor). Mass-weighted by $`(m/1500)^p`$ (0.7–1.4); off on bikes. |
| Centering, damping, friction | DirectInput spring/damper/friction by speed (`ffb.parking_weight` at standstill) + high-speed (>10 m/s) centering & damper (`ffb.centering*`). |
| Soft lock | Linear wall + damper past `steer.range_deg` (profile ramp 10° Logitech / 20° others), added at device rate, scaled by `ffb.soft_lock` (unscaled by `ffb.gain`). |
| Vibrations | Waves worked out on the device thread and added to the constant force after the gain; the wheel's own periodic effects start over with every change, so they aren't used. The strongest cue plays, with the thump on top: road texture by surface (0.25 × its roughness, one ripple per 0.5 m: 14 to 71 Hz in 8 steps, full from 12 m/s), front understeer buzz, rear slide rumble, RPM engine buzz, shift kick, rev limiter, stall/crank shudder. |
| Braking | Front wheels' slip ratio under the brake pedal: a 22 Hz buzz from 0.10 (half strength) to 0.30 (full), fading out from 8 to 3 m/s. Off on bikes. The game brakes just short of locking a wheel, so there is no lock-up cue. |
| Wheelspin | With the throttle over 0.2, the largest slip ratio of the wheels on the ground: a 45 Hz buzz from 0.2 (half strength) to 1.0 (full). |
| Flat tire | One wobble per turn of the flat wheel, up to 12 Hz: 0.12 front, 0.06 rear. A flat front tire also pulls toward its side: 0.08 at 10 m/s, up to 2.5× at 55 m/s, doubled by a full brake, at most 0.3. Both 30% when crawling; off on bikes. |
| Bumps | 6 Hz thump from the larger of two readings: a wheel's damper force against its 0.05 s average (starts at 2 kN, clear at 8 kN) and the front suspension's speed (0.15, 1.5 m/s; half on the way out). 0.2 for a clear bump, toward 0.4 for harder ones, dying away over 0.15 s. Shares `ffb.fx.thump`. |
| Impacts & landings | Decaying directional jolts from per-tick velocity jumps; a car on its side or roof is hit like one on its wheels; light steering while airborne + landing thump. A hit has a 12 Hz square rattle (55%, dying away over 0.26 s) and a 6 Hz thump (45%, 0.35 s): 0.36 in all at 6 m/s, up to 0.6 at 20 m/s, first pulling the way the jolt does, and no other vibration plays until the rattle ends. A landing's thump is 0.4 at a 6 m/s fall, up to 0.7 at 14 m/s. The strengths are at the default `ffb.gain` (0.8), which scales jolts, hits and landings. The device friction eases while any of them plays (gone at 0.2). |

# Output shaping

Total constant force $`T`$ is clamped ($`t = \min(|T|, 1)`$), lifted past the wheel deadband $`m`$ (profile `min_force`: 0.04 Logitech, 0 DD; linear ramp below $`r = 0.04`$ to stay continuous through center), slew-limited, and scaled by `ffb.gain`:

```math
\text{out} = \operatorname{sign}(T) \begin{cases} m + (1 - m)\,t & t \ge r \\ \bigl(m + (1 - m)\,r\bigr)\,t / r & \text{otherwise} \end{cases}
```

# Autodrive rim follow

When `IsAutoDriveModeEnabled` is active, `Shaper` replaces aligning/centering with a spring (stiffness 5, cap 0.75, damper 0.0015 / (deg/s)) tracking the front wheels' mean angle mapped through `DirectSteering::rim_for` (or VR Port's cabin cubic when `vr.match_cabin_lock` is on) so taking over never jumps.
