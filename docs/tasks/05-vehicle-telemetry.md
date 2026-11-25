---
type: Task
title: "Task 5: Vehicle telemetry"
description: What vehicle state can be read every tick?
tags: [task, telemetry, vehicle]
status: draft
task_result: partial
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

# Approach

Discover what's available in Lua first, then port the fields we need into the Rust plugin for the FFB loop. `cet/cyber-dryver/telemetry.lua` draws a **cyber-dryver telemetry** CET window. For each field it shows the value, the unit and the **age**, which is the number of ticks since the value last changed. A field that updates every tick stays at age 0 while driving.

- **Direct:** the vehicle blackboard (`GetAllBlackboardDefs().Vehicle`: `SpeedValue`, `RPMValue`, `GearValue`), `GetCurrentSpeed()`, `GetLinearVelocity()`, `GetWorldForward()`, `GetAngularVelocity()` (unconfirmed), and the flags `IsSkidding`, `IsOnPavement`, `IsEngineTurnedOn`, `IsPlayerDriver` and `IsPerformingAWheelieOrEndo`. Installed mods (Authentic Shift GUI, Manual Transmission) already use the confirmed calls.
- **Derived:** forward and lateral velocity (`v_x`, `v_y`, right positive), body slip angle, yaw rate (right turn positive, from the heading change), longitudinal and lateral g (from the velocity change), and the per-tick |Δv| for collision jolts.
- **Wheel:** `CyberDryver_Steer()` from the plugin, so a recording lines up wheel input with the vehicle's response ([task 4](04-xinput-steering-linearity.md)).
- **Tools:**
  - **All blackboard entries** lists every `VehicleDef` entry, found through Codeware reflection.
  - **Dump vehicle methods** writes the vehicle class hierarchy's functions and properties to `vehicle-methods.txt`.
  - **Record CSV** writes every numeric field once per tick to `telemetry-<time>.csv`.

  Files go to `<game>/bin/x64/plugins/cyber_engine_tweaks/mods/cyber-dryver/`.

# Result

Partial. Speed, RPM, gear and linear velocity can be read every tick. Yaw rate, lateral velocity, body slip and g-forces can be derived every tick. The script API has no steering angle, angular velocity, tire or wheel data; those would need native physics internals.

# Findings

First recording, 2026-11-24: 25 s (1,110 ticks), keyboard driving, gears R/N/1–3, a few collisions. CET `onUpdate` ran every 22.5 ms median (about 44/s, the frame rate), p95 25 ms.

| Field | Source | Units | Every tick? | Notes |
| --- | --- | --- | --- | --- |
| Speed | `bb.SpeedValue`, `GetCurrentSpeed()` | m/s, signed | Yes | The two are identical. Both equal the forward velocity `v_x` (ratio 1.000), and they go negative in reverse. |
| RPM | `bb.RPMValue` (Float) | rpm | Yes, while the engine revs | Idle is 800. It changed on 69% of ticks; it holds at idle. |
| Gear | `bb.GearValue` (Int) | | On change | **0 = reverse, -1 = neutral**, 1… = forward. Confirmed by the user; the recording agrees (gear 0 with high RPM while rolling forward into reverse, -1 at rest and coasting). |
| Linear velocity | `GetLinearVelocity()` | m/s, world | Yes | World is z-up |
| Heading | `GetWorldForward()` | unit vector | Yes | |
| v_x, v_y | derived: velocity · forward and · right | m/s | Yes | Lateral is within ±2.2 m/s (p5–p95) above 5 m/s |
| Yaw rate | derived from the heading change / dt | deg/s, right + | Yes | Smooth: median change 2.4 deg/s per tick. Within ±57 deg/s (p5–p95) above 5 m/s. |
| Lateral / longitudinal g | derived from the velocity change / dt | g | Yes | Noisy: about 0.3 g change per tick, so it needs filtering. Lateral g correlates 0.80 with v·yaw rate, which confirms the signs. |
| Collision | derived per-tick \|Δv\| | m/s | Yes | Normal driving: p99 0.42 m/s. Impacts: 1.9–7.1 m/s in one tick (up to -34 g). A threshold of about 1 m/s separates them. |
| Body slip | derived: atan2(v_y, v_x) | deg | Yes | Only meaningful above about 5 m/s |
| Flags | `IsPlayerDriver()`, `IsEngineTurnedOn()` | bool | | `IsOnPavement()` read false the whole time |
| Steering angle, angular velocity, tire and wheel data | — | | — | No script getter. `GetAngularVelocity()` doesn't exist. |

The method dump (Codeware reflection, `vehicleCarBaseObject` → `vehicleWheeledBaseObject` → `vehicleBaseObject`) found more candidates. They're added to the explorer and still need a recording:

- `GetCollisionForce()` (collision vector), `GetTotalMass()`
- `IsInAir()`, `IsFlippedOver()`, `IsLeaningOnOneWheel()`, `AreFrontWheelsCentered()`
- `IsSkidding(1 param)`: the earlier call passed no argument and failed
- properties `acceleration`, `deceleration` and `burnout`, which might be throttle and brake input; and `isReversing`, `isOnGround`, `bumpedRecently`, `bumpTimestamp`, `hitTimestamp`
- `GetVehicleComponent()`, whose class the next dump covers

Notes:

- The first CSV's `wheel steer` column read 0, not empty, although the DLL running then didn't export `CyberDryver_Steer` yet. Recheck it with the current DLL.
- Codeware reflection works from CET: the `VehicleDef` blackboard listing and the class dump both ran.
