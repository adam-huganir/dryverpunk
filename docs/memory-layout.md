---
type: Reference
title: Memory layout
description: Every game memory offset Dryverpunk reads, writes or has found, per struct, with what it means, how sure we are, where it came from and what not to write.
tags: [memory, offsets, reverse-engineering, red4ext, vehicle]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-26
---

# How to use this page

This page is the source of truth for game memory offsets. The code's constants and the task pages point here; test narratives stay in their task pages and in [Memory scan](memory-scan.md).

- **Game:** Cyberpunk 2077 **2.5**, exe 3.0.88.46235. Offsets change between patches; recheck them all after an update.
- **Paths** are written the way the poke box takes them: `[vehicle+0x2D0]+0xC50` is `0x2d0 0xc50` (each offset but the last read as a pointer). `vehicle` is the player car's `vehicle::BaseObject` (`vehicle_input::player_vehicle_ptr`).
- **Status:**
  - **Confirmed**: checked in game on 2.5, with the date and how.
  - **Fork**: from the [SDK fork](#sources), not yet checked on 2.5.
  - **Wrong on 2.5**: the fork's offset doesn't hold.
- **When adding:** put the offset in the right table with its status and source, log it in [the log](log.md), and credit an outside source in [credits](references/credits.md).

# Vehicle

`vehicle::BaseObject`, the player car.

| Offset | Type | Meaning | Status | Source | Used by |
| --- | --- | --- | --- | --- | --- |
| `+0x264` | f32 | Accelerate input, 0..1 | Confirmed (task 4: direct mode drives the car) | Immersive Driving | `vehicle_input.rs` writes |
| `+0x268` | f32 | Decelerate input, 0..1 | Confirmed (task 4) | Immersive Driving | `vehicle_input.rs` writes |
| `+0x270` | f32 | Forward axis (accelerate − decelerate, plus what the game mixes in), −1..1 | Confirmed (task 4) | Immersive Driving | `vehicle_input.rs` writes |
| `+0x278` | f32 | Steering input TurnX, −1..1, right positive | Confirmed (task 4) | Immersive Driving | `vehicle_input.rs` writes |
| `+0x2D0` | ptr | `vehicle::WheeledPhysics` (cars): drive model and wheels, [below](#wheeled-physics) | Confirmed 2026-11-26 (`maxWheelTurnDeg` found in it) | Fork | `wheel_phys.rs` |
| `+0x2D8` | ptr | `vehicle::PhysicsData`, the rigid body, [below](#rigid-body) | Confirmed 2026-11-26 (back-pointer, mass) | Fork, Kineticle | `wheel_phys.rs` |
| `+0x5F8` | ptr | Transmission state, [below](#transmission) | Confirmed 2026-11-25 (memory scan, write tests) | Our scan | `gearbox.rs` |
| `+0xBC8` | ptr | The transmission state's containing object: the same struct at its `+0x1E0` | Seen in the scan | Our scan | — |
| `+0x8`, `+0xD20` | ptr | Objects holding another copy of the wheeled physics (at `+0x1980` and `+0x1990`) | Seen 2026-11-26 (find) | Our scan | — |

Hook: `vehicle::BaseObject::UpdateVehicleCameraInput`, address hash `501486464`, `void (vehicle::BaseObject*)`. Fills the input fields above each tick; direct mode writes them after it (`vehicle_input.rs`). Source: Immersive Driving.

# Transmission

At `[vehicle+0x5F8]`.

| Offset | Type | Meaning | Status | Source |
| --- | --- | --- | --- | --- |
| `+0x38C` | f32 | Shift timer: −inf idle, a small positive value for about two frames during a shift | Confirmed (scan) | Our scan |
| `+0x3A4` | i32 | Target gear: −1 N, 0 R, 1–6 | Confirmed (write tests 1–4) | Our scan |
| `+0x3A8` | i32 | Engaged gear, the one that drives; −1 during a shift or in neutral | Confirmed (write tests 2–4) | Our scan |
| `+0x3AC` | i32 | Previous gear | Confirmed (scan) | Our scan |
| `+0x3B0` | f32 | RPM after a shift; the automatic's downshift attempts set it and surge the car | Confirmed (test 3) | Our scan |
| `+0x34C` | f32 | 45 on the user's car, then 4100 and 9000 (likely engine RPM figures) | Seen (find) | Our scan |

**Don't write:** `+0x3A4` = −1 while moving **crashes the game** (it indexes the gear table). Neutral is engaged `+0x3A8` = −1 with a real target gear. Details in [Memory scan](memory-scan.md#transmission-state-2026-11-25) and [task 9](tasks/09-manual-gearbox.md).

# Wheeled physics

`vehicle::WheeledPhysics` at `[vehicle+0x2D0]`.

| Offset | Type | Meaning | Status | Source |
| --- | --- | --- | --- | --- |
| `+0xC50` | f32 | `maxWheelTurnDeg`, equals the TweakDB value | Confirmed 2026-11-26 (find: 45, then the two turn rates) | Fork (`+0xC10` there) |
| `+0xC54`, `+0xC58` | f32 | `wheelTurnMaxAddPerSecond`, `wheelTurnMaxSubPerSecond` | Confirmed 2026-11-26 (2000 each, our override) | Fork, +0x40 |
| `+0xC68` | f32 | Likely `turnUpdateMaxSpeedThreshold`, then the mid-speed turn change and turn multipliers (`+0xC6C`, `+0xC70`) | Fits (45, 1.58, 1 with our override) | Fork, +0x40 |
| `+0xC10` | — | `maxWheelTurnDeg` in the fork | **Wrong on 2.5** (reads 0.03) | Fork |
| Others from `+0xC10` | f32 | The fork's drive model parameters (turn update, braking friction, weight transfer, slip curve scales) | Fork; probably +0x40 like the ones above | Fork |
| `+0xF4` | f32 | Commanded steering angle (deg), ±`maxWheelTurnDeg` | Confirmed 2026-11-26 (scan: corr 0.98 with the wheel) | Our scan |
| `+0xF8` | f32 | Steering input, −1..1 | Confirmed 2026-11-26 (scan) | Our scan |
| `+0xE38`, `+0xE3C` | f32 | Inner and outer front wheel angle (deg; ±54.4 and ±37.9 on the user's car at 45° lock) | Confirmed 2026-11-26 (scan) | Our scan |
| `+0xE40`, `+0xE44` | f32 | Commanded angle and input again | Confirmed 2026-11-26 (scan) | Our scan |
| `+0x5E0 + i·0x190` | struct | Wheel `i` runtime data, [below](#wheel-runtime-data). The fork has `0x188` per wheel | Confirmed 2026-11-26: each block's rigid body pointer found at `0x620`, `0x7B0`, `0x940`, `0xAD0` | Fork, our scan |

# Wheel runtime data

`physicsVehiclePhysicsInsert2` in the fork. On 2.5 each block is `0x190` bytes (fork `0x188`), starting at `[vehicle+0x2D0]+0x5E0`. Up to the rigid body pointer the fork's offsets hold; after it, fields sit **8 bytes later** than the fork's. Offsets below are inside the block, on 2.5. Wheels: w0 front left, w1 front right (from the steering angles), w2 and w3 rear (steer 0), order of the rear pair not yet known.

Checked against one recording (`memscan-1795714431`: steering lock to lock, slow driving to 6 m/s).

| Offset (2.5) | Fork | Type | Meaning | Status |
| --- | --- | --- | --- | --- |
| `+0x00` | `+0x00` | Vector3 | Wheel world position | Fits (car position) |
| `+0x40` | `+0x40` | ptr | The rigid body (`[vehicle+0x2D8]`) | **Confirmed** |
| `+0xA8` | `+0xA0` | CName | `physMaterial`, the surface | Fork + 8, not read |
| `+0xBC` | `+0xB4` | f32 | Related to in air | Fork + 8 (0 throughout, no jump yet) |
| `+0x104` | `+0xFC` | f32 | **Steering angle** (deg, left positive; inner wheel turns more) | **Confirmed** (corr 0.98 with the wheel; the fork calls `+0xF8` `turnAngle`) |
| `+0x108` | `+0x100` | f32 | Likely the wheel's rotation angle (0–360°), so its spin speed by differencing | Fits |
| `+0x11C` | `+0x114` | f32 | Visual displacement (0.36–0.57) | Fits |
| `+0x120` | `+0x118` | f32 | Logical spring compression (0–0.25) | Fits |
| `+0x124` | `+0x11C` | f32 | Swaybar displacement (mirrored between left and right) | Fits well |
| `+0x128` | `+0x120` | f32 | Damped spring force (−2,700 to 12,500) | Fits |
| `+0x134` | `+0x12C` | f32 | Time since touching the ground | Fits (0–0.25) |
| `+0xE8`…`+0x100`, `+0x118`, `+0x12C`, `+0x130`, `+0x164`…`+0x18C` | | f32 | Unnamed; some up to 9,000–11,000 (torques or speeds?) | Candidates for wheel spin or slip, 08.7 |

# Rigid body

`vehicle::PhysicsData` at `[vehicle+0x2D8]`.

| Offset | Type | Meaning | Status | Source |
| --- | --- | --- | --- | --- |
| `+0x00` | Vector3 | Force accumulator | Fork | Fork |
| `+0x0C` | Vector3 | Torque accumulator | Fork | Fork |
| `+0x18` | Vector3 | Velocity (world) | Plausible (0.0 at a standstill) | Fork |
| `+0x24` | Vector3 | Angular velocity | Fork | Fork |
| `+0x30` | Quaternion | Orientation | Fork | Fork |
| `+0x40` | f32 | Inverse mass | Fork | Fork |
| `+0x180` | ptr | Back-pointer to the vehicle | Confirmed 2026-11-26 (equals `vehicle`) | Fork, Kineticle |
| `+0x1B4` | f32 | Alternative chassis mass; flag `+0x1B8` (u8) selects it | Confirmed by Kineticle | Fork, Kineticle |
| `+0x1BC` | f32 | Total mass | Confirmed 2026-11-26 (1,750 kg) | Fork, Kineticle |
| `+0x1C0` | f32 | Chassis mass | Confirmed by Kineticle | Fork, Kineticle |
| `+0x1C8`, `+0x1D4` | Vector3 | Moment of inertia scale, centre of mass | Fork | Fork |

Hook seen in Kineticle: the physics step, address hash `547299556`, `void (void*, void* chassis, PhysicsData*, float, float dt)`. Not used.

# Sources

- **Our scan:** [Memory scan](memory-scan.md) recordings and pokes.
- **Fork:** jackhumbert's [RED4ext SDK fork](https://github.com/jackhumbert/RED4ext.SDK) (Let There Be Flight, MIT), commit `21efd42`: `vehicleBaseObject.hpp`, `vehiclePhysics.hpp`, `vehiclePhysicsData.hpp`, `vehiclePhysicsInsert1/2.hpp`.
- **Kineticle:** [m1nsook/CP2077 Kineticle](https://github.com/m1nsook/CP2077/tree/main/Kineticle) (MIT), which uses the fork on 2.5.
- **Immersive Driving:** ArthurHub (GPL-3.0; facts only, no code), the input hook and fields ([task 4](tasks/04-xinput-steering-linearity.md)).

All are credited in [credits](references/credits.md).
