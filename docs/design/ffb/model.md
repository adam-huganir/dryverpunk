---
type: Model Spec
title: FFB model
description: How the force is built as shipped, effect by effect, the two-stage update rate and the shaping for the G923, plus the original v1 plan it replaced.
tags: [ffb, model, tuning]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Summary

The wheel's force is built in two stages ([Update rate](#update-rate)). Each game frame, `Ffb::effects` (`crates/core/src/ffb/`) computes the effects from vehicle state. A device thread at 500/s then shapes them for the wheel and sends them, behind the [safety gate](safety.md).

| Effect | How it's played | Details |
| --- | --- | --- |
| Aligning torque | Constant force, from the measured lateral acceleration and the grip in use (from the front tires' own slip angle) | [08.1](../../tasks/08-ffb/08.1-aligning-torque.md) |
| Centering, damping, friction | The device's own spring, damper and friction effects, by speed | [08.2](../../tasks/08-ffb/08.2-centering.md), [08.3](../../tasks/08-ffb/08.3-damping-friction.md) |
| Soft lock | A wall at the car's full lock, at the device rate | [08.4](../../tasks/08-ffb/08.4-soft-lock.md) |
| Road, slip, engine, gear shifts | Sine vibrations | [08.5](../../tasks/08-ffb/08.5-road-suspension.md), [08.7](../../tasks/08-ffb/08.7-slip-effects.md), [08.8](../../tasks/08-ffb/08.8-engine-drivetrain.md) |
| Impacts and landings | Decaying jolts | [08.6](../../tasks/08-ffb/08.6-impacts.md) |

Most strengths are settings (`ffb.*`, [Settings](../../using/settings.md)); the rest are constants in `crates/core/src/ffb/`.

The sections from Inputs to Tuning parameters are the original plan (2026-11-24). The build changed it: the slip-angle estimate followed the commanded wheel angle instead of grip, so aligning torque uses lateral acceleration, with the grip in use from the front tires' slip angle read from memory ([08.1 version 4](../../tasks/08-ffb/08.1-aligning-torque.md#version-4-grip-from-the-tires)), and centering and damping became device effects instead of terms in the constant force. Output shaping, Update rate and Autodrive describe the current code.

# Inputs

Vehicle frame, per tick: forward speed `v_x`, lateral speed `v_y`, yaw rate `r`, road-wheel steer angle `δ` (with the [task 4](../../tasks/04-xinput-steering-linearity.md) pass-through the game responds linearly, so δ ≈ the injected TurnX × the car's `maxWheelTurnDeg`; TurnX is the wheel over ±270°, linear by default since 2026-12-02), wheel position `θ` (normalized −1..1) and wheel angular velocity `ω` from the device.

# Terms (original plan)

**1. Estimated front slip angle** (`a` = center of mass to front axle, a tuning value per car class):

```math
\alpha_f = \delta - \arctan\frac{v_y + a\,r}{\max(v_x,\ 1)}
```

**2. Aligning torque.** It peaks at the slip angle of peak grip, then falls off, so the wheel goes light when the front washes out:

```math
s(v) = \min\left(1,\ \frac{v}{v_\text{ref}}\right) \qquad
T_\text{align} = -k_a\, s(v)\, \sin\left(2 \arctan\frac{\alpha_f}{\alpha_\text{peak}}\right)
```

**3. Low-speed centering and damping.** Parking-speed weight fades out as speed rises:

```math
T_\text{low} = -k_s\,\theta\,\bigl(1 - s(v)\bigr) - c\,\omega
```

**4. Jolts.** A decaying pulse when the change in velocity per tick exceeds a threshold, signed by the lateral part of the hit.

# Output shaping

```math
T = T_\text{align} + T_\text{low} + T_\text{jolt}
```

```math
t = \min(|T|,\ 1) \qquad
\text{out} = \operatorname{sign}(T) \begin{cases} m + (1 - m)\,t & t \ge r \\ \bigl(m + (1 - m)\,r\bigr)\,t / r & \text{otherwise} \end{cases}
```

```math
\text{out} \leftarrow \text{gain} \cdot \operatorname{slew\_limit}(\text{out},\ \text{out}_\text{prev},\ \text{slew})
```

`m` is the deadband offset ([G923 center deadband](../../using/hardware/g923.md)): the wheel profile's (0.04 on Logitech wheels, 0 on others, which have no weak zone), or the setting `wheel.min_force`. Below `r` (0.04) the curve ramps linearly from zero, so it's continuous through center and tiny forces stay tiny. Until 2026-11-30 it was a step at `eps` = 0.01, which turned noise near center into ±0.05 steps ([08.9](../../tasks/08-ffb/08.9-output-shaping.md)).

# Update rate

Since 2026-11-30 the FFB runs in two stages at two rates (`crates/core/src/ffb/`, `crates/plugin/src/device/`):

- **Game frame** (30–80/s, the game's frame rate): `Ffb::effects` reads the car and computes the effects: aligning torque, impacts, vibration cues, spring, damper and friction strengths. These only change when the game's data does, and the ones built on per-frame differences (yaw rate from heading, impacts from the velocity jump) need the frame's own time step.
- **Device thread** (setting `ffb.device_rate`: 250, 500 (default) or 1000 per second): owns the wheel. Each device tick it reads the wheel, runs `Shaper` on the latest frame's target against the position just read (gate, fade-in, slew limit, gain, soft lock) and sends the force and the device effects. It also adds the high-speed centering from the rim position read that tick ([08.2](../../tasks/08-ffb/08.2-centering.md#high-speed-centering)), which needs no game data beyond the frame's strength. The slew limit now smooths the frame-rate steps of the force, the soft lock wall reacts at the device rate, and alt-tab or the kill switch cut the force within one device tick. A frame target older than the 100 ms watchdog closes the gate, so a stopped or hung game loop can't leave a force on ([Safety](safety.md)).

The game-frame tick takes the wheel's latest state from the device thread for steering, pedals and buttons, so input reaches the game no later than before. Unchanged force magnitudes aren't re-sent to the device (`crates/core/src/directinput/wheel.rs`), like the condition and vibration effects already. The thread held 500/s in the first drives (2026-11-30). Its cost shows in `.drvp` recordings (`device_busy`, `device_write_max_ms`; the plugin log's tick line until 2026-12-19, which read `device 500/s busy 2.1% write max 0.40 ms`): the share of each second it spent working (reading the wheel, shaping, sending; the rest is asleep on Windows' high-resolution timer), and the longest send to the wheel. Measured 2026-11-30: busy 0.3% and the longest send 0.03 ms at 500/s in a drive; and on the bench (`task probe:latency`, game closed, hands off) the rim starts moving 12–15 ms after a force step whether the writes come 250, 500 or 1000 times a second (60/s: about 23 ms, waiting for the next write), with no growth over the run. So the driver doesn't queue writes it can't keep up with. Not measured: whether the rev lights stutter at 1000/s. On a slower machine, or if the force stutters, 250/s keeps the smoothing, the centering and the damper at several times the frame rate. A tick that runs late doesn't queue up: the thread starts its schedule again from that moment.

# Tuning parameters

The original plan's starting points (guesses, not measured values). The plan was TOML with hot reload; the Mod Settings page took its place ([Settings](../../using/settings.md)), and the built model has different parameters.

| Parameter | Meaning | Starting point |
| --- | --- | --- |
| `k_a` | Aligning torque gain | 0.6 |
| `alpha_peak` | Slip angle of peak grip | 6° |
| `v_ref` | Speed where full aligning torque applies | 15 m/s |
| `k_s` | Low-speed centering gain | 0.3 |
| `c` | Damping gain | 0.05 |
| `a` | Center of mass to front axle | 1.3 m |
| `steer_ratio` | Wheel degrees per road-wheel degree. Not needed if δ comes from TurnX and `maxWheelTurnDeg` (see Inputs); about 6 at full lock on the Caliburn (270° / 45°), more near center | 15 |
| `m` | G923 deadband offset | 0.04 |
| `eps` | Zero-force threshold | 0.01 |
| `slew` | Max output change per tick | 0.15 |
| `gain` | Master gain | 0.8 |

# Fallback

[Task 5](../../tasks/05-vehicle-telemetry.md) gets lateral velocity and yaw rate every tick, so this isn't needed: had lateral velocity been missing, lateral acceleration would have stood in for aligning torque.

## Autodrive: the rim follows the tires

While the game's autodrive steers (the car's own `IsAutoDriveModeEnabled`, read each tick through RTTI, so it works when the redscript doesn't compile; the HUD script's `UI_AutodriveData.AutoDriveEnabled` report only if that call fails, as it was the only source until 2026-12-19), the wheel turns itself to the front tires' angle, as if hands were on it. The device stage (`ffb::Shaper`) drops the aligning torque and the speed centering and instead applies a spring toward the matching rim position (`Target::follow`): the engine's mean front road-wheel angle as a fraction of the car's full lock, mapped linearly to the steering range (`DirectSteering::rim_for`, without the steering curve). With VR cabin-lock matching (`vr.match_cabin_lock` in VR, on a car) direct steering sends the inverse of VR Port's cabin cubic instead, so the follow target runs that fraction through the cubic (`cabin_deg(n) / 162.5°` of the range) and taking over doesn't jump the steering. Stiffness 5 per unit of rim position, capped at 0.75 so a hand can overpower it, with a damper of 0.0015 per deg/s. Needs the chassis read and the car's full lock (set by the CET telemetry); without them the wheel stays as before. Direct input mode only (in off mode Dryverpunk doesn't steer, so the rim isn't driven). Tried in game.
