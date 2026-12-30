---
type: Task
title: "Task 10: Wheel physics from memory"
description: "Can the game's per-wheel physics (road-wheel angle, suspension, slip) be read from memory, using the layout in the Let There Be Flight SDK fork?"
tags: [task, physics, wheels, memory, suspension, slip]
status: stable
task_result: pass
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-26
---

# Question

Does the vehicle physics layout in jackhumbert's RED4ext SDK fork hold on game 2.50? If so, it gives the FFB what scripts don't: the real road-wheel angle, each wheel's suspension (08.5), and a likely wheel spin or slip value for lock-up (08.7).

# Background

- [Kineticle](https://github.com/m1nsook/CP2077/tree/main/Kineticle) (m1nsook, MIT) changes a car's collision mass on game 2.50. It builds against the [SDK fork](https://github.com/jackhumbert/RED4ext.SDK) at commit `21efd42`, which it calls "the exact SDK layout used by LTBF for patch 2.5". Its testing confirms `vehicle::PhysicsData`'s mass fields and the back-pointer to the vehicle on 2.50.
- The layout, all from the fork and unconfirmed on 2.50 unless marked (kept current in [Memory layout](../internals/memory-layout.md); this table is the plan as of the start of the task):

| Path | Field | Use |
| --- | --- | --- |
| `[vehicle+0x2D0]` | `vehicle::WheeledPhysics` (cars) | Drive model and wheels |
| `… +0xC10` (fork), **`+0xC50` on 2.50** | `maxWheelTurnDeg` (f32) | **Anchor:** must equal the TweakDB value. Confirmed 2026-11-26 |
| `… +0x5E0 + i·0x188` | Wheel `i` runtime data (`physicsVehiclePhysicsInsert2`) | Per wheel, below |
| wheel `+0xF8` | `turnAngle` | Road-wheel angle (we estimate it from yaw rate today) |
| wheel `+0x114`, `+0x118`, `+0x11C`, `+0x120` | visual displacement, spring compression, swaybar displacement, damped spring force | Suspension, [08.5](08-ffb/08.5-road-suspension.md) |
| wheel `+0xB4`, `+0x12C` | "related to in air", time since touching the ground | Air and landings |
| wheel `+0xF0`, `+0xF4`, `+0xFC`, `+0x124`, `+0x128`, `+0x15C…+0x184` | Unnamed ("related to torque?") | Candidates for wheel spin speed or slip |
| wheel `+0xA0` | `physMaterial` (CName) | Surface (not read yet) |
| `[vehicle+0x2D8]` | `vehicle::PhysicsData`, the rigid body | Velocity `+0x18`, angular velocity `+0x24`; back-pointer `+0x180` (confirmed by Kineticle); total mass `+0x1BC`, chassis mass `+0x1C0` (confirmed) |

- The fork's `vehicle::Wheel` (tire radius, grip, slip multipliers, max braking torque, spring rates) and a physics-step hook (address hash `547299556`, used by Kineticle) aren't used yet.

# Implementation

- `crates/plugin/src/game/wheel_phys.rs` reads the table above each tick through `ReadProcessMemory`, so a wrong pointer gives NaN instead of a crash. It only reads.
- The overlay's `phys:` line showed the anchor check (`maxWheelTurnDeg` against TweakDB: MATCH or MISMATCH), the back-pointer check, mass and speed, and wheel 0's turn angle and spring compression. Removed 2026-11-26; the same values are in the CSV (`phys maxWheelTurnDeg` against `max wheel turn deg`, `phys data backptr ok`, `phys total mass`, `phys data |v|`).
- The CET CSV gains `phys …` columns: the car values, the physics object's steering values, and 25 floats per wheel (`phys w0 steerAngle`, `phys w0 load`, … `phys w3 u18C`). Column names come from the plugin (`Dryverpunk_PhysNames`). Since 2026-12-10 the plugin records these itself, as the `.drvp` recording's `phys` stream ([format](../design/drvp-format.md)), with the same names without the `phys ` prefix; the CSV and `Dryverpunk_PhysNames` are gone.
- [Memory scan](../internals/memory-scan.md) poke preset **1: physics check** watches the same anchors without writing; **2: find maxWheelTurnDeg 45** searches for the anchor's value.

# Test

1. Deploy, get in a car and record (F6). In the CSV, `phys maxWheelTurnDeg` should equal `max wheel turn deg`, `phys data backptr ok` should be 1, and `phys total mass` should look like a car (1,000–3,000 kg).
2. Record a CSV (F6) with:
   - full left and right lock at a standstill: `turnAngle` should swing on two wheels, which shows the front wheels and the order
   - a slow drive over curbs or bumps: spring compression should move per wheel
   - a jump
   - wheelspin (reverse, floor it) and a hard stop that would lock the wheels: look for unnamed floats that move
3. Try a second car: the anchors should hold.

## Wheel load range

How far the wheel loads go over the car's weight sets the load limit in `plausible()` (`crates/plugin/src/game/wheel_phys.rs`), the check that the wheel blocks are this layout. The FFB doesn't use the loads themselves.

**Driving** (11 recordings from 2026-12-02 to 12-05, 21,210 rows, 6 cars of 1,100–1,930 kg, up to 144 km/h): the four loads sum to 1.00 m·g on five of the cars at every speed. On the sixth (1,875 kg) downforce raises the sum from about 50 km/h: over 1.1 m·g in 12% of rows at 50–80 km/h, 30% at 80–120 and all of them at 120–160, reaching **1.40 m·g** and staying flat there from 120 km/h, which hints at a cap on downforce. No recording had a landing.

| Speed (km/h) | Rows | Median | 99th percentile | Max | Over 1.1 m·g |
| --- | --- | --- | --- | --- | --- |
| 0–20 | 13,211 | 1.00 | 1.00 | 1.15 | 0% |
| 20–50 | 1,861 | 1.00 | 1.05 | 1.19 | 1% |
| 50–80 | 2,265 | 1.00 | 1.16 | 1.24 | 12% |
| 80–120 | 3,114 | 1.00 | 1.31 | 1.31 | 30% |
| 120–160 | 759 | 1.37 | 1.40 | 1.40 | 100% |

**Drops** (2026-12-06, `telemetry-20261206-222007.csv`, 1,800 kg car, 153 s): the car was teleported straight up from CET (`GetTeleportationFacility():Teleport`, 3 m per press, stacked) and dropped onto flat ground 16 times, 0.35–12 s in the air, landing at up to 45 m/s. **Landings don't raise `load`**: the sum stays at most 1.00 m·g across the file. Each wheel's `load` is its share of the static weight while its `contact` is 1 (here fronts about 5,440 N, rears 3,390 N) and 0 in the air; when wheels lift, the others don't take their share. On the hardest landing the car went from −45.3 to +8.6 m/s in one 20 ms frame: the loads read 1.00 m·g, then 0.62 as the rears lifted, then 0 as it bounced. The impact shows only in `dampedSpringForce` (28,000 N on each front there, up to 81,758 N, 4.6 m·g on one wheel, after a 3.5 s fall) and `springCompression` (0.185).

**One wheel:** across all 28,601 rows (driving and drops), no wheel carried more than **0.395 m·g** (the 1,875 kg car at speed, sum 1.28).

So `load` goes over m·g only through downforce. A limit of 2 m·g on the sum, or 1 m·g on each wheel, keeps every read seen; `plausible()` uses the per-wheel range (0 to m·g each), which needs no tuning for downforce.

# Result

**Pass** (2026-11-26). The fork's layout holds on 2.50 with corrections: the wheeled physics' parameters sit 0x40 later, and the per-wheel runtime blocks (road-wheel angle, contact, suspension, damper force, spin) were placed and confirmed on three cars. The FFB uses them since 2026-11-26. Current offsets are in [Memory layout](../internals/memory-layout.md). Still open: a per-car tire friction or grip limit (below). The run history follows.

**First load** (2026-11-26, user's car, standstill):
- `PhysicsData` holds on 2.50: back-pointer ok, mass 1,750 kg, speed 0.0.
- `maxWheelTurnDeg` at `[vehicle+0x2D0]+0xC10` read **0.03 against TweakDB 45: MISMATCH**. Either the physics object's layout moved in 2.50 or `+0x2D0` isn't it, so the wheel offsets are suspect too (wheel 0 turn and spring both 0.005).

**Find** (preset 2, 2026-11-26): 14 hits for 45.0 under the vehicle. `[vehicle+0x2D0]+0xC50` is followed by 2000 and 2000, `wheelTurnMaxAdd/SubPerSecond` as our steering override sets them, so **`maxWheelTurnDeg` is at `+0xC50` on 2.50**, 0x40 later than the fork. `+0xC68` (45, then 1.58 and 1) fits `turnUpdateMaxSpeedThreshold` and the two turn multipliers 0x40 later too. The same object appears again at `[vehicle+0x8]+0x1980` and `[vehicle+0xD20]+0x1990` (likely the containing component). Other hits are in the engine block (`[vehicle+0x5F8]+0x34C`: 45, then 4100 and 9000).

The fork itself records +0x40 on later fields (`driveHelpers` `D68 → DA8`). Still open: whether the 0x40 bytes sit before the wheel blocks (all moved by 0x40), inside them (each 0x10 longer), or between them and the parameters (no change). Preset 1 now watches turnAngle at each candidate; the memory scan records `[vehicle+0x2D0]` as one 0x1000-byte block, so `task memscan -- --ref steer` can place it too.

**Wheel blocks placed** (2026-11-26, memory scan `memscan-1795714431`, 7.5 s: steering lock to lock, then slow driving up to 6 m/s):
- The rigid body pointer, at block `+0x40` in the fork, appears at `0x620`, `0x7B0`, `0x940` and `0xAD0`. So the blocks still start at `0x5E0`, but each is **`0x190` bytes**, not `0x188`.
- **Steering angle at block `+0x104`** (the fork's offset + 8): corr 0.98 with the wheel. Front left runs from +54.4 to −37.9 and front right mirrors it, so the inside wheel turns more (Ackermann). Rear wheels read 0. The two values the user watched (`0x6D8`, `0x860`) are other fields.
- The fork's later fields fit at their offset + 8 by range: wheel rotation 0–360°, spring compression 0–0.25, swaybar mirrored left and right, damped spring force up to 12,500.
- `[vehicle+0x2D0]` also holds the commanded angle and input (`+0xF4`/`+0xF8`, again at `+0xE40`/`+0xE44`) and the inner and outer wheel angles (`+0xE38`/`+0xE3C`).

`wheel_phys.rs` now uses this layout; the CSV columns are renamed to match (`steerAngle`, `rotation`, and so on). Full table in [Memory layout](../internals/memory-layout.md#wheel-runtime-data).

**Drive** (2026-11-26, `telemetry-20261126-124021.csv`, 47 s: up to 40 m/s, reverse to 18 m/s, a jump, wheelspin at 32 m/s, full braking from 27 m/s):
- **Load per wheel** (`+0xFC`, N): the four sum to the car's weight (17,568 against 17,168 N), front 4,100–4,150 each, rear 4,880–4,900, 0 in the air. **Contact** (`+0x100`, 0/1) and **time in the air** (`+0x134`) also behave as named.
- **Brake torque?** (`+0xE8`): about 7,000 × the brake pedal on each wheel. **Drive torque?** (`+0xEC`): rises with throttle.
- **Slip?** (`+0x118`): 0 rolling, 0.6–2 in wheelspin. **Ground speed?** (`+0xF4`): tracks the car's forward speed, not the wheel's spin.
- **No lock-up on this car:** under full braking the slip stays 0 on all four wheels and the wheels keep turning with the ground (but see the third car).
- The fork's "related to in air" (`+0xBC`) is always 0.
- Tire radius from the rotation angle: 0.365 m front, 0.385 m rear.

The CSV columns are renamed to these meanings (`load`, `contact`, `slip?`, `brakeTorque?`, …).

**Second car** (2026-11-26, `telemetry-20261126-124722.csv`, 960 kg, 102 s: full lock, full braking, wheelspin, two jumps), to check the first wasn't special:
- Loads sum to m·g exactly when stopped (9,418 N); contact, steering order and Ackermann (62.4/34.1° at 45° lock) hold; time in the air matched both jumps (0.75 and 0.52 s for 0.70 and 0.48 s).
- **No braking slip on this car either:** slip within ±0.1 under full braking on all four wheels, wheels turning with the ground (the third car differs).
- Brake torque differs per car (about 2,000 × pedal front and 2,300 rear here, against 7,000 all round on car 1), so the first car did have stronger brakes, but neither locks.
- Load moves forward under braking. Landings don't raise it: each wheel reads its static share while touching ([wheel load range](#wheel-load-range)), and the landing impact shows in the damper force (up to 25,000).
- Tire size: radius 0.21–0.25 m from rotation; the `+0x178` pair scales with it.

**Third car** (2026-11-26, `telemetry-20261126-130038.csv`, the Delamain on a fresh character, 1,930 kg, 46 s of braking and rough surfaces):
- Loads sum to m·g exactly (18,933 N); steering order and Ackermann hold (62.8/43.6° at its 52° lock, reached at 61% wheel input while stopped).
- **Braking slip exists on this car:** in a straight full stop from 18 m/s the front `slip?` rose from 0.34 to 0.94 (rears 0.05–0.13) and `IsSkidding` read 0.2–0.5, where cars 1 and 2 stayed within ±0.1 and the [08.7](08-ffb/08.7-slip-effects.md) car read 0. The fronts still turned at about 87% of road speed at a reading of 0.89, so `slip?` isn't a plain slip ratio. In one bumpy stretch of medium braking with a downshift, all four went negative (−1.1 to −1.8). Scale and sign are open.
- **Single wheels lift on rough ground:** 21 lifts of 0.1–0.4 s, and two diagonal wheels off for 1.6 s while crossed up on an obstacle, all while `IsInAir` stayed false. Per-wheel `contact` and `airTime` catch what `IsInAir` misses.
- `groundSpeed?` and `brakeTorque?` spike briefly at hard contacts (for example −92 m/s).
- The surface wasn't read in this run. Its scan shows the wheel's `physMaterial` CName at block `+0xA0` (the fork's offset, so the +8 shift starts after it): 4–6 values per wheel, changing about 25 times. It's now in the CSV as `phys w0 surface` … `w3`, as text, and on the overlay, to tell whether braking slip comes from the car or the ground.

**FFB switched to engine values** (2026-11-26, not yet driven): first checked offline in the memory scans:
- Body velocity (`[vehicle+0x2D8]+0x18`): matches speed, corr 1.000.
- Yaw rate: the fork's angular velocity z at `+0x2C` matches the heading from the wheel positions (corr 0.97 and 0.99, ratio 1.0). The fork's orientation at `+0x30` is wrong on 2.50.
- Wheel world positions (block `+0x00`) give the wheelbase (3.20 m car 1, 3.37 m car 3, against the 2.8 m we assumed) and the rear order: **w2 rear right, w3 rear left**.
- The body's world position (`+0x170`) is the center of mass: 0.461 of the wheelbase from the rear axle on car 1, its front load share exactly.

Now used by `crates/core/src/ffb/` through `car::Chassis`, falling back to the old estimates when unreadable:

| Was | Now |
| --- | --- |
| Yaw rate from the heading change, smoothed over 50 ms | Engine yaw rate, unsmoothed |
| Road-wheel angle = wheel input × TweakDB lock | Mean of the two front wheels' steering angles (front slip angle, CSV); a motorcycle's front wheel |
| `IsInAir` | No wheel in contact; [aligning torque](08-ffb/08.1-aligning-torque.md) off when both fronts are off the ground (a motorcycle's front wheel) |
| Axles 1.4 m each side of the center of mass | From the wheel positions and the center of mass (kept from the last tick all four were readable); on a motorcycle from its two wheels |

The overlay's aligning line showed `chassis engine (axles front/rear m)` or `estimated` (removed 2026-11-26; a blank `phys yaw rate left+` in the CSV means the estimates were used). The CSV adds `phys yaw rate left+`, `phys front axle m` and `phys rear axle m`.

**Next: tire friction.** The fork's `vehicle::Wheel` struct (tire radius, friction coefficient, grip, slip multipliers, braking torque, spring rates) would give a per-car grip limit, but isn't located on 2.50. A per-car limit now comes another way: the steering goes light at each car's own front slip angle, read from the wheel block ([08.1 version 4](08-ffb/08.1-aligning-torque.md#version-4-grip-from-the-tires)). The CET mod now reads the car's wheel presets from TweakDB (front and back, from `vehWheelDimensionsSetup` and the drive model's `wheelSetup`; listed under Drive model) and poke set 5 searches memory for them with `findset`. The flat names follow the fork's field names; any that don't exist in TweakDB are skipped, and the Drive model section shows which resolved.

**Wheel setup found** (2026-11-26, poke set 5 on the Delamain): the engine's copy of the car's TweakDB wheel presets is inside the wheeled physics, four `vehicle::Wheel` structs at `+0x110 + i·0x130` (the fork's size), fronts first. Dimensions and rolling resistance sit at the fork's offsets. The rest were named from the TweakDB values (the Archer Hella's `wheel-presets` file gives the flat names, the Delamain's struct dump the offsets): the two values after rolling resistance are the friction multipliers (the fork calls them dampers), the wheel mass is at `+0x94`, tire grip 1.805 at `+0x98`, and spring and swaybar stiffness are stored × 1,635. `+0x8C`/`+0x90` differ front to rear and aren't TweakDB values: the next lead for a grip limit. Table in [Memory layout](../internals/memory-layout.md#wheel-setup).

**Drive with engine values** (2026-11-26, `telemetry-20261126-133437.csv`, Delamain, 54 s):
- The FFB ran on engine values the whole time; the engine yaw rate matched CET's heading-derived one (corr 0.991, ratio 1.004).
- Surfaces resolve to names: concrete, asphalt, dirt, grass, metal, metal catwalk, and `default_material` for about a third of the drive.
- Axle distances summed to the wheelbase but the split drifted (front 1.29–1.72 m) while moving, because the wheel and body positions update at different moments. Now measured near standstill and held per car.

**For the FFB:** the front wheels' real steering angle and load (aligning torque, weight transfer), per-wheel slip (wheelspin, instead of the `IsSkidding` sweep), contact and time in the air (landings, curb drops), and spring compression and damper force (road feel, 08.5).
