---
type: Task
title: "Task 10: Wheel physics from memory"
description: "Can the game's per-wheel physics (road-wheel angle, suspension, slip) be read from memory, using the layout in the Let There Be Flight SDK fork?"
tags: [task, physics, wheels, memory, suspension, slip]
status: draft
task_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-26
---

# Question

Does the vehicle physics layout in jackhumbert's RED4ext SDK fork hold on game 2.5? If so, it gives the FFB what scripts don't: the real road-wheel angle, each wheel's suspension (08.5), and a likely wheel spin or slip value for lock-up (08.7).

# Background

- [Kineticle](https://github.com/m1nsook/CP2077/tree/main/Kineticle) (m1nsook, MIT) changes a car's collision mass on game 2.5. It builds against the [SDK fork](https://github.com/jackhumbert/RED4ext.SDK) at commit `21efd42`, which it calls "the exact SDK layout used by LTBF for patch 2.50". Its testing confirms `vehicle::PhysicsData`'s mass fields and the back-pointer to the vehicle on 2.5.
- The layout, all from the fork and unconfirmed on 2.5 unless marked:

| Path | Field | Use |
| --- | --- | --- |
| `[vehicle+0x2D0]` | `vehicle::WheeledPhysics` (cars) | Drive model and wheels |
| `… +0xC10` | `maxWheelTurnDeg` (f32) | **Anchor:** must equal the TweakDB value |
| `… +0x5E0 + i·0x188` | Wheel `i` runtime data (`physicsVehiclePhysicsInsert2`) | Per wheel, below |
| wheel `+0xF8` | `turnAngle` | Road-wheel angle (we estimate it from yaw rate today) |
| wheel `+0x114`, `+0x118`, `+0x11C`, `+0x120` | visual displacement, spring compression, swaybar displacement, damped spring force | Suspension, 08.5 |
| wheel `+0xB4`, `+0x12C` | "related to in air", time since touching the ground | Air and landings |
| wheel `+0xF0`, `+0xF4`, `+0xFC`, `+0x124`, `+0x128`, `+0x15C…+0x184` | Unnamed ("related to torque?") | Candidates for wheel spin speed or slip |
| wheel `+0xA0` | `physMaterial` (CName) | Surface (not read yet) |
| `[vehicle+0x2D8]` | `vehicle::PhysicsData`, the rigid body | Velocity `+0x18`, angular velocity `+0x24`; back-pointer `+0x180` (confirmed by Kineticle); total mass `+0x1BC`, chassis mass `+0x1C0` (confirmed) |

- The fork's `vehicle::Wheel` (tire radius, grip, slip multipliers, max braking torque, spring rates) and a physics-step hook (address hash `547299556`, used by Kineticle) aren't used yet.

# Implementation

- `plugin/src/wheel_phys.rs` reads the table above each tick through `ReadProcessMemory`, so a wrong pointer gives NaN instead of a crash. It only reads.
- The overlay's `phys:` line shows the anchor check (`maxWheelTurnDeg` against TweakDB: MATCH or MISMATCH), the back-pointer check, mass and speed, and wheel 0's turn angle and spring compression.
- The CET CSV gains `phys …` columns: the car values and 23 floats per wheel (`phys w0 turnAngle` … `phys w3 u184`). Column names come from the plugin (`Dryverpunk_PhysNames`).
- Memory scan poke preset **1: physics check** watches the same anchors without writing.

# Test

1. Deploy, get in a car. The `phys:` line should read **MATCH** and back-pointer **ok**, and the mass should look like a car (1,000–3,000 kg).
2. Record a CSV (F6) with:
   - full left and right lock at a standstill: `turnAngle` should swing on two wheels, which shows the front wheels and the order
   - a slow drive over kerbs or bumps: spring compression should move per wheel
   - a jump
   - wheelspin (reverse, floor it) and a hard stop that would lock the wheels: look for unnamed floats that move
3. Try a second car: the anchors should hold.

# Result

Pending.
