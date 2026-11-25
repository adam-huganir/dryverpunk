---
type: Model Spec
title: FFB model v1
description: Torque from estimated front slip angle, low-speed centering, damping and jolts, shaped for the G923.
tags: [ffb, model, tuning]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Summary

The wheel's force is a sum of terms computed from vehicle state every tick, then shaped for the G923 and sent as one constant-force effect. Without tire data, aligning torque comes from an estimated front slip angle. The inputs come from [spike 5](../spikes/05-vehicle-telemetry.md); the output passes through the [safety gate](safety.md).

# Inputs

Vehicle frame, per tick: forward speed `v_x`, lateral speed `v_y`, yaw rate `r`, road-wheel steer angle `δ` (wheel position × a per-car steer ratio), wheel position `θ` (normalized −1..1) and wheel angular velocity `ω` from the device.

# Terms

**1. Estimated front slip angle** (`a` = center of mass to front axle, a tuning value per car class):

```
alpha_f = delta - atan( (v_y + a * r) / max(v_x, 1) )
```

**2. Aligning torque.** It peaks at the slip angle of peak grip, then falls off, so the wheel goes light when the front washes out:

```
s(v)    = min(1, v / v_ref)
T_align = -k_a * s(v) * sin( 2 * atan(alpha_f / alpha_peak) )
```

**3. Low-speed centering and damping.** Parking-speed weight fades out as speed rises:

```
T_low = -k_s * theta * (1 - s(v)) - c * omega
```

**4. Jolts.** A decaying pulse when the change in velocity per tick exceeds a threshold, signed by the lateral part of the hit.

# Output shaping

```
T   = T_align + T_low + T_jolt
out = |T| > eps ? sign(T) * (m + (1 - m) * min(|T|, 1)) : 0
out = slew_limit(out, prev_out, slew) * gain
```

`m` is the deadband offset ([G923 center deadband](../hardware/g923.md)); `eps` keeps tiny forces from buzzing at center.

# Tuning parameters

TOML, hot reload. The starting points are guesses to tune from, not measured values.

| Parameter | Meaning | Starting point |
| --- | --- | --- |
| `k_a` | Aligning torque gain | 0.6 |
| `alpha_peak` | Slip angle of peak grip | 6° |
| `v_ref` | Speed where full aligning torque applies | 15 m/s |
| `k_s` | Low-speed centering gain | 0.3 |
| `c` | Damping gain | 0.05 |
| `a` | Center of mass to front axle | 1.3 m |
| `steer_ratio` | Wheel degrees per road-wheel degree | 15 |
| `m` | G923 deadband offset | 0.04 |
| `eps` | Zero-force threshold | 0.01 |
| `slew` | Max output change per tick | 0.15 |
| `gain` | Master gain | 0.8 |

# Fallback

If [spike 5](../spikes/05-vehicle-telemetry.md) can't get lateral velocity, use lateral acceleration as a stand-in for aligning torque and add the slip estimate later.
