---
type: Reference
title: Memory layout
description: Struct offsets, hooks, and build RVAs (game 2.50 / 2.51).
tags: [memory, offsets, reverse-engineering, red4ext, vehicle]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-26
---

Code mirror: `crates/plugin/src/game/offsets/` (`mod.rs` for shared offsets/hashes, `build.rs` for per-build exe versions and RVAs). Unknown exe versions disable all hooks and memory access.

# Status marks

Each table row says how its offsets were checked. Don't write to a field marked Exe, Fork or Fits before checking it in game.

- **Confirmed:** checked in game, by a recording, a memory scan or a write test.
- **Driven:** read from the exe, and the plugin code that uses it works in game; the value itself wasn't checked.
- **Fits:** recorded values fit the meaning, which isn't proven.
- **Exe:** only read from the 2.50 exe in Ghidra.
- **Fork:** from jackhumbert's [RED4ext SDK fork](https://github.com/jackhumbert/RED4ext.SDK), not checked.

The marks are for 2.50. On 2.51 the fields the plugin uses are at the same offsets in the exe, and the inputs, steering taper, physics reads, transmission, engine tick and gear-change sound passed in game (2026-12-17).

# Supported builds & hooks

| Build | Exe file version | `UpdateVehicleCameraInput` (`501486464`) | `Transmission::ChangeGear` (`2988707990`) |
| --- | --- | --- | --- |
| 2.50 | `3.0.88.46235` | Verified | RVA `0x81DB9C` |
| 2.51 | `3.0.88.65183` | RVA `0x2623BD0` | RVA `0x26B8970` |

**Adding a build** (after a game patch):

1. Add an entry to `BUILDS` in `build.rs` with the exe's numeric file version (not its string FileVersion, which reads `3.0.5832351` on 2.51). Keep `enabled: false` until its checks pass in game.
2. Check that both hooks' address hashes are in the new `bin/x64/cyberpunk2077_addresses.json`.
3. Find the steering taper's code again, and the other [code RVAs](#code-rvas-offsetsbuildrs-byte-checked-before-use). The exe's function table (`.pdata`) gives each function's start.
4. Check each table here with a [memory scan](memory-scan.md). An offset that moved goes into `Build`, with a value per build.

# `vehicle::BaseObject`

| Offset | Type | Meaning | Status |
| --- | --- | --- | --- |
| `+0x264`, `+0x268`, `+0x270`, `+0x278` | f32 | Accelerate (0..1), Decelerate (0..1), Forward axis (-1..1), TurnX (-1..1, right +). Written in `UpdateVehicleCameraInput`. | Confirmed |
| `+0x2B0`, `+0x2B4` | f32 | `throttleCap` (default `1.0`), `throttleApplied` (0..1 engine throttle input). | `+0x2B0` Exe; `+0x2B4` Driven |
| `+0x2B8`, `+0x2BC`, `+0x2C0`, `+0x2C4` | f32 | `handbrakeOverride`, `brakeOverride`, `brakeApplied`, `brakeTarget`. | Exe |
| `+0x2D0`, `+0x2D8` | ptr | `WheeledPhysics` and `PhysicsData` (rigid body). `wheel_phys::locate` verifies `[+0x2D8]+0x180 == vehicle`, scanning `+0x200..+0x400` as fallback. | Confirmed |
| `+0x2E0`, `+0x538`, `+0x5F0` | ptr | Steering curves getter; secondary object checked by `IsForceBraking` (`+0x68` bit 2); `VehicleState` kinematics. | `+0x2E0`, `+0x5F0` Confirmed; `+0x538` Exe |
| `+0x5F8`, `+0x608` | ptr | Entity/exhaust effect object (do not use for transmission); car audio object. | Driven |
| `+0x6C5`, `+0x6F0`, `+0x6F1`, `+0xBE0`, `+0xBE4` | u8 | `isPlayerVehicle`, `isForceBrakesQuickhackActive`, `isAccelerateQuickhackActive`, `canFlattenTires`, `ignoreFlatTires`. | Exe |
| `+0xBC0`, `+0xBC8`, `+0xBD0` | ptr | `PedalController`, `Transmission`, and `Engine` state. | `+0xBC0` Exe; `+0xBC8`, `+0xBD0` Confirmed |

# `PedalController` (`[vehicle+0xBC0]`)

Validated by `[+0x00] == vehicle` and `+0x20` in `0..=1`. `WheeledObject::IsForceBraking` returns true when `+0x20 != 0` or `[vehicle+0x538]+0x68` bit 2 is set; `input_hook.rs` leaves the game's zeroed pedal inputs untouched while active.

| Offset | Type | Meaning | Status |
| --- | --- | --- | --- |
| `+0x00` | ptr | Back-pointer to `vehicle::BaseObject`. | Exe |
| `+0x08`, `+0x0C` | u8 / f32 | `stopWhenStill` (`1` for `ForceBrakesUntilStoppedOrFor`), remaining duration (s). | Exe |
| `+0x10` | `Handle` | `vehicleForceBrakesCallbackListener` handle (16 bytes). | Exe |
| `+0x20` | u8 | `forceBrakesActive` (`0` inactive, `1` active). | Exe |

# `Transmission` (`[vehicle+0xBC8]`)

Validated by `[+0x00] == vehicle`, `gears[0].isReverse == 1`, `gearCount` in `2..=8`.

| Offset | Type | Meaning | Status |
| --- | --- | --- | --- |
| `+0x00` | ptr | Back-pointer to `vehicle::BaseObject`. | Confirmed |
| `+0x18` | `GearData[8]` | Stride `0x30` (0 = R, 1.. = forward): `+0x00` minSpeed, `+0x04` maxSpeed, `+0x08` minRPM, `+0x0C` maxRPM, `+0x10` torqueMul, `+0x14`/`+0x18` min/max wheel RPM, `+0x1C`/`+0x20` RPM line intercept/slope, `+0x2C` `isReverse` (u8). `gear_ratios.rs` sets intercept=0 for real gear ratios while manual is on. | Confirmed; `+0x14` Exe, `+0x18`..`+0x20` Driven |
| `+0x198`, `+0x1A0`, `+0x1A8` | i32 / f32 / f32 | Gear count (incl. R), driven tire radius (m), `finalGearTorqueDecimationScalor`. | Confirmed; `+0x1A0` Exe, `+0x1A8` Fits |
| `+0x1AC`, `+0x1B0`, `+0x1B4`, `+0x1BC` | f32 | Shift timer (`-FLT_MAX` idle), `gearChangeTime`, cooldown timer, reverse delay timer. | Confirmed; the other three Exe |
| `+0x1C4`, `+0x1C8`, `+0x1CC`, `+0x1D0` | i32×3, f32 | Target gear (-1 N, 0 R, 1..), engaged gear (-1 N/shifting), previous gear, post-shift RPM. | Confirmed |

- **Crash rule:** Never write `targetGear (+0x1C4) = -1` while `engagedGear != -1` or `shiftTimer > 0` (`Engine_Update` indexes `gears[targetGear]` out of bounds). Safe only when `engagedGear == -1 && shiftTimer <= 0`.
- **Hook:** `Transmission::ChangeGear` (`2988707990`) filters shifts for `PLAYER_TRANSMISSION`: blocks all while manual is on; in PRND, with the wheel driving, passes on neutral (`-1`) for reverse (`0`) in D, forward (`1..`) in R, and any gear (`0..`) in N/P. `ChangeGear(-1, instant)` sets both gears to `-1` and clears `shiftTimer`, so it is a safe way to neutral at any speed.
- **Dash speed:** True speed is ~1 m/s per unit; the HUD multiplies it via `vehicle_ui/speed_to_multiplier` (1.06× near 0 up to 2.06× ≥100 mph).

# `Engine` (`[vehicle+0xBD0]`)

| Offset | Type | Meaning | Status |
| --- | --- | --- | --- |
| `+0x00` | ptr | Back-pointer to `vehicle::BaseObject`. | Confirmed |
| `+0x14`, `+0x18`, `+0x1C` | f32 | Live physics RPM, smoothed display RPM, driven wheel target RPM. | Confirmed; `+0x18` Exe, `+0x1C` Driven |
| `+0x20`, `+0x24`, `+0x28`, `+0x2C` | f32 | Driven inertia, engine torque × ratio, ground reaction torque, brake torque. | Driven |
| `+0x34`, `+0x38`, `+0x60` | f32 / u8 / u8 | Clutch share (0..1), clutch state (0–3), engine running flag (0/1). | Driven; `+0x38` Exe, `+0x60` Confirmed |
| `+0x64`, `+0x68`, `+0x6C`, `+0x74`, `+0x78` | f32 | Max torque, `minRPM`, `maxRPM`, drivetrain ratio divisor, flywheel inertia. | `+0x68`, `+0x6C` Confirmed; the rest Driven |

# `WheeledPhysics` (`[vehicle+0x2D0]`)

Cars have `wheelCount = 4` (even visual 6-wheel cars like Alvarado); bikes have `wheelCount = 2` (w0 front, w1 rear; bike contact `+0x100` can reach 1.13 so validator accepts up to 1.5).

| Offset | Type | Meaning | Status |
| --- | --- | --- | --- |
| `+0xE4`, `+0xE8`, `+0xEC` | f32 | Wheelbase (m), track width (m), static front weight share. | Exe |
| `+0xF4`, `+0xF8` | f32 | Commanded steering angle (deg), steering input (-1..1). | Confirmed (`+0xF8` cars only) |
| `+0x110 + i·0x130` | `WheelSetup[4]` | TweakDB wheel presets (`+0x6C..+0x78` tire/rim/width/offset, `+0x80` rolling resistance, `+0x84..+0x88` friction muls, `+0x94` mass, `+0x98/+0x9C` tireGrip/inv, `+0xA0` maxBrakingTorque, `+0xA4..+0xC8` spring/swaybar/damping, `+0xE0` `isDrive`, `+0xE2` `isHandbrake`). Read into `Spec`. | Confirmed by value; `+0x98`/`+0x9C` Fork, `+0xE0`/`+0xE2` Exe; which of `+0x84`/`+0x88` is long or lat is open |
| `+0x5D0`, `+0xC20` | u32 | Active `WheelSetup` count and `WheelRuntime` count (`4` car, `2` bike). | Confirmed; `+0xC20` Exe |
| `+0x5E0 + i·0x190` | `WheelRuntime[4]` | Per-wheel live data (w0 FL, w1 FR, w2 RR, w3 RL), below. | Confirmed |
| `+0xC50`, `+0xC54`, `+0xC58`, `+0xC5C` | f32 | `maxWheelTurnDeg`, `wheelTurnMaxAdd/SubPerSecond`, `useAlternativeTurnUpdate`. | Confirmed; `+0xC5C` Driven |
| `+0xC90`, `+0xC98` | f32 | `airResistanceFactor` (~1.15 N/unit·v²); `lowVelStoppingDeceleration` (zeroed by `gearbox.free_roll`). | Confirmed; `+0xC98` Driven |
| `+0xCA0`, `+0xCA4`, `+0xE38`, `+0xE3C` | f32 | Long/lat weight transfer; inner/outer front wheel angles (deg). | `+0xCA0`, `+0xCA4` Exe; `+0xE38`, `+0xE3C` Confirmed (cars only) |

## `WheelRuntime` (stride `0x190` from `[vehicle+0x2D0]+0x5E0`)

| Offset | Type | Meaning | Status |
| --- | --- | --- | --- |
| `+0x00`, `+0x14`, `+0x40` | Vec3 / f32 / ptr | World pos (`inf` airborne), contact normal Z, `PhysicsData*`. | Confirmed; `+0x14` Exe |
| `+0xA0` | CName | Touched `physMaterial` (84 materials in `surfaces.rs`). | Confirmed |
| `+0xE4` | f32 | Wheel angular velocity (rad/s). | Confirmed |
| `+0xE8`, `+0xEC`, `+0xF0` | f32 | Applied long force, raw lat force, applied lat force (N). | Exe |
| `+0xF4`, `+0xF8` | f32 | Contact-patch ground speed along / across wheel (slip angle = `atan(across/along)`). | Fits |
| `+0xFC`, `+0x100`, `+0x104`, `+0x108` | f32 | Vertical load (N, up to ~1.4 m·g with downforce), ground contact (0..1; ≤1.5 bike), steering angle (deg, left +), wheel rotation (0–360°). | Confirmed; `+0x108` Fits |
| `+0x114`, `+0x118` | f32 | Longitudinal slip (+ spin / - brake; soft ABS caps braking >8 m/s), lateral slip. | Exe |
| `+0x120`, `+0x124`, `+0x128`, `+0x134` | f32 | Spring compression, swaybar disp, damped spring force (drives road FFB), air time (s). | Fits; `+0x134` Confirmed |
| `+0x158` | u8 | `isFlat` (`0` intact, `1` flat; read for all 4 wheels by `wheel_phys::flat_tires`). | Confirmed |

# `PhysicsData` (`[vehicle+0x2D8]`) & `VehicleState` (`[vehicle+0x5F0]`)

- **`PhysicsData`:** `+0x18` world velocity (Vec3), `+0x24` angular velocity (Vec3; `+0x2C` = yaw rate rad/s CCW), `+0x170` world CoM pos (Vec3), `+0x180` back-pointer (`vehicle`), `+0x1B4`/`+0x1B8` alt mass/flag, `+0x1BC` total mass, `+0x1C0` chassis mass, `+0x1C8` inertia scale, `+0x1D4` CoM offset. (`+0x30` orientation is invalid on 2.50.) **Status:** Confirmed: velocity, yaw rate, back-pointer and total mass. Confirmed by the Kineticle mod, not by us: `+0x1B4`, `+0x1B8`, `+0x1C0`. Fits: `+0x170`, `+0x1C8`, `+0x1D4`. Fork: the other two angular velocity axes.
- **`VehicleState`:** `+0x20` orientation (Quat), `+0x30` linear vel (Vec4), `+0x80` linear accel (Vec4), `+0xB0` angular vel (Vec4), `+0xC8` signed planar speed, `+0xCC` speed scalar (used by `steer_taper.rs`), `+0xDC` long accel, `+0xF8` aero downforce, `+0xFC` gravity multiplier. **Status:** `+0xCC` Confirmed; all the others Exe.

# Code RVAs (`offsets/build.rs`, byte-checked before use)

All three rows work in game on both builds.

| Function / table | 2.50 | 2.51 | Used by |
| --- | --- | --- | --- |
| Turn update / curve eval / key table / curves getter | `0x61F538` / `0x62008C` / `0x3D0FDD0` / `0x6E3954` | `0x26C6405` / `0xE17710` / `0x4D70C48` / `0x2623040` | `steer_taper.rs` (`steer.linear_lock`) |
| `Engine_Update` / torque tick / torque curve | `0x6E01E8` / `0x6E35A8` / `0x6E3AAC` | `0x26B9CB0` / `0x26B95D0` / `0x26B8D90` | `clutch_hook.rs` (`gearbox.clutch_slip`) |
| Exhaust shift FX / audio param / post event / emitter CName | `0x12E5D78` / `0x622228` / `0x9E8CA0` / `0x3BF74C0` | `0x26F5FB0` / `0x264C010` / `0xA028D0` / `0x500C008` | `shift_sound.rs` (`gearbox.shift_sound`; audio `[vehicle+0x608]`: `+0x138->+0x48` id, `+0x198` emitter, `+0x1B0/+0x1B8` sound sets `+0x238..+0x250`, `+0x4A4` gear) |
