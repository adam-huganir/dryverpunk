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

# In short

- Every game memory offset Dryverpunk reads or writes, found on Cyberpunk 2077 **2.50** and used on 2.51 too ([Game builds](#game-builds)). Recheck them all after a game patch.
- Everything starts at the player car's `vehicle::BaseObject`: the driving inputs written directly ([Vehicle](#vehicle)), the [transmission](#transmission) at `[vehicle+0xBC8]`, the [wheeled physics](#wheeled-physics) at `[vehicle+0x2D0]` (drive model, per-wheel runtime data and wheel setup) and the [rigid body](#rigid-body) at `[vehicle+0x2D8]`. [Motorcycles](#motorcycles) differ.
- Each row has a status (confirmed in game, or from the SDK fork and unchecked) and a source. Don't write any field a table says not to.

# How to use this page

This page is the source of truth for game memory offsets. The code's copy is one module, `crates/plugin/src/game/offsets/`: every offset and the hook's address hash in `mod.rs`, and in `build.rs` each known game build with its exe version and what differs on it. The code and the task pages point here; test narratives stay in their task pages and in [Memory scan](memory-scan.md).

- **Game:** the tables were found on Cyberpunk 2077 **2.50**, exe 3.0.88.46235. Offsets can change between patches; [Game builds](#game-builds) says what holds on each build.
- **Paths** are written the way the poke box takes them: `[vehicle+0x2D0]+0xC50` is `0x2d0 0xc50` (each offset but the last read as a pointer). `vehicle` is the player car's `vehicle::BaseObject` (`player_vehicle::player_vehicle_ptr`).
- **Status:**
  - **Confirmed**: checked in game on 2.50, with the date and how.
  - **Fork**: from the [SDK fork](#sources), not yet checked on 2.50.
  - **Wrong on 2.50**: the fork's offset doesn't hold.
- **When adding:** put the offset in the right table with its status and source and the constant in `crates/plugin/src/game/offsets/`, log it in [the log](../log.md), and credit an outside source in [credits](../references/credits.md).

# Game builds

The plugin knows each game build by its exe's numeric file version and picks the running one at load (`crates/plugin/src/game/offsets/build.rs`). The game's string FileVersion is something else (`3.0.5832351` on 2.51), so it isn't used. The offsets on this page hold on every known build; what differs between builds, so far the [steering taper](#steering-speed-taper-code)'s code addresses, is per build in `build.rs`.

On an exe that matches no enabled build, `on_load` logs an error, publishes it as the status and returns without installing hooks or starting the tick loop.

| Build | Exe | Status |
| --- | --- | --- |
| 2.50 | 3.0.88.46235 | Every row's status below is for 2.50 |
| 2.51 | 3.0.88.65183 (Steam build 27201887) | **Enabled (`enabled: true` in `build.rs`), statically verified in the 2.51 exe (2026-12-17), in-game checks pending ([In-game checks](../contributing/in-game-checks.md#game-251)).** Built against merged [WopsS/RED4ext.SDK#241](https://github.com/WopsS/RED4ext.SDK/pull/241) (`a8387fdd`) via [adam-huganir/red4ext-rs](https://github.com/adam-huganir/red4ext-rs) (`c43a3eb`, [jac3km4/red4ext-rs#112](https://github.com/jac3km4/red4ext-rs/pull/112) + `CScriptNativeFunctionMap` hashes): all 84/84 embedded SDK and hook address hashes resolve on both 2.50 and 2.51. Statically verified unchanged in the 2.51 exe: input hook `501486464` (`0x2623BD0`), `Transmission::ChangeGear` `2988707990` (`0x26B8970`), driving inputs (`+0x264`…`+0x278`), `Transmission` (`[+0xBC8]`: `+0x00`, `+0x18` `GearData[8]` stride `0x30`, `+0x198`, `+0x1AC`, `+0x1C4`…`+0x1D0`), `Engine` (`[+0xBD0]`: `+0x00`, `+0x14`, `+0x18`, `+0x34`, `+0x38`, `+0x60`, `+0x68`, `+0x6C`), `WheeledPhysics` (`[+0x2D0]`: `+0x60`, `+0x108`, `+0xF4`/`+0xF8`, `+0x110` `WheelSetup[4]` stride `0x130` with `+0xE0` `isDrive`, `+0x5D0` `wheelCount`, `+0x5E0` `WheelRuntime[4]` stride `0x190` with `+0xA0` `SURFACE`, `+0xE4` `angularVel`, `+0xE8`…`+0x120`, `+0x158` `isFlat`, `+0xC20`, `+0xC50` `maxWheelTurnDeg`, `+0xC5C`), `PhysicsData` (`[+0x2D8]`: `+0x18`, `+0x24`/`+0x2C`, `+0x170`, `+0x180`, `+0x1BC`), and all 9 steering taper code witnesses ([#76](https://github.com/adam-huganir/dryverpunk/pull/76)). The decompiled scripts (flibdev's fork of the script dump, commit `ffb0f959`) change no vehicle or driving script from 2.50 |

**Adding a build:** add an entry to `BUILDS` in `build.rs` with the exe's numeric file version. Check that the input hook's address hash is in the new `bin/x64/cyberpunk2077_addresses.json` (symbol `vehicle::BaseObject::UpdateVehicleCameraInput`), find the steering taper's code again (the exe's function table, `.pdata`, gives each function's start), then check each table here with a [memory scan](memory-scan.md). An offset that moved goes into `Build`, with a value per build.

# Vehicle

`vehicle::BaseObject`, the player car.

| Offset | Type | Meaning | Status | Source | Used by |
| --- | --- | --- | --- | --- | --- |
| `+0x264` | f32 | Accelerate input, 0..1 | Confirmed (task 4: direct mode drives the car) | Immersive Driving | `input_hook.rs` writes |
| `+0x268` | f32 | Decelerate input, 0..1 | Confirmed (task 4) | Immersive Driving | `input_hook.rs` writes |
| `+0x270` | f32 | Forward axis (accelerate − decelerate, plus what the game mixes in), −1..1 | Confirmed (task 4) | Immersive Driving | `input_hook.rs` writes |
| `+0x278` | f32 | Steering input TurnX, −1..1, right positive | Confirmed (task 4) | Immersive Driving | `input_hook.rs` writes |
| `+0x2D0` | ptr | `vehicle::WheeledPhysics` (cars): drive model and wheels, [below](#wheeled-physics) | Confirmed 2026-11-26 (`maxWheelTurnDeg` found in it) | Fork | `wheel_phys.rs` |
| `+0x2D8` | ptr | `vehicle::PhysicsData`, the rigid body, [below](#rigid-body) | Confirmed 2026-11-26 (back-pointer, mass) | Fork, Kineticle | `wheel_phys.rs` |

**Located at runtime (since 2026-12-01).** `wheel_phys::locate` checks once per vehicle that the rigid body at `+0x2D8` points back at the vehicle (its `+0x180`). If not, it searches `+0x200`..`+0x400` for a pointer whose target does, takes the wheeled physics from the 8 bytes before it, and logs the offsets it found. The pair was `+0x2C8`/`+0x2D0` on 2.31 ([Direct Wheel](../references/direct-wheel-comparison.md)'s fallbacks), so a patch that moves them by a few fields keeps working. The fields inside the two objects, the inputs above and the transmission pointer are still fixed offsets. None of them can be read from the game's RTTI: `vehicle::BaseObject`'s RTTI properties end at `+0x1B5` (plus `archetype` `+0x3B0` and `isVehicleOnStateLocked` `+0x6F2`), and `vehicle::PhysicsData` and `vehicle::WheeledPhysics` aren't RTTI classes on 2.50 ([NativeDB](../references/game-api/nativedb.md) dump, checked 2026-12-01).

| `+0xBC8` | ptr | Transmission state, [below](#transmission) | Confirmed 2026-11-26 (car, motorcycle 2026-12-16) | Our scan | `transmission.rs`, `player_vehicle.rs` |
| `+0xBD0` | ptr | Engine state, [below](#engine) | Confirmed 2026-12-16 (car, motorcycle, engine-off), Ghidra 2.50 & 2.51 | #69, Ghidra | `engine.rs` |
| `+0x5F0` | ptr | Vehicle kinematic state (`VehicleState`), [below](#vehicle-state) | Confirmed (`+0xCC` used by `steer_taper.rs`), Ghidra 2.50 | Ghidra | `steer_taper.rs` |
| `+0x6C5` | u8 | `isPlayerVehicle` (checked by `VehicleBaseObject_IsPlayerControlledOrOwned` `0x1401bc74c`; blocks self-inflicted tire punctures in `VehicleDestruction_OnHit`) | Ghidra 2.50 | Ghidra | — |
| `+0xBE0`, `+0xBE4` | u8 | `canFlattenTires`, `ignoreFlatTires` (`VehicleWheeledObject_CanFlattenTires` `0x140a1b038`) | Ghidra 2.50 | Ghidra | — |
| `+0x5F8` | ptr | An object holding the transmission state at its `+0x1E0` (`+0x3A4` = the target gear), on some loads only: after a reload in the same session it pointed at unrelated static data (`memscan-1795743211`), so the gearbox wrote nothing. **Don't use** for that; it was the gearbox's path until 2026-11-26. It is what the game starts effects through ([Gear-change sound](#gear-change-sound)) | Seen | Our scan | — |
| `+0x8`, `+0xD20` | ptr | Objects holding another copy of the wheeled physics (at `+0x1980` and `+0x1990`) | Seen 2026-11-26 (find) | Our scan | — |

Hook: `vehicle::BaseObject::UpdateVehicleCameraInput`, address hash `501486464`, `void (vehicle::BaseObject*)`. Fills the input fields above each tick; direct mode writes them after it (`input_hook.rs`). Source: Immersive Driving.

# Transmission

At `[vehicle+0xBC8]`. Offsets below are from there; they were found through `[vehicle+0x5F8]`, `0x1E0` higher (`+0x3A4` there is `+0x1C4` here). `transmission.rs` snapshots `+0x00`..`+0x1D0` each tick (`read_state`) after checking `[trans+0x00] == vehicle`, `gears[0].isReverse == 1`, gear count `2..=8`, and plausible speed/RPM/torque ranges (confirmed on cars and a motorcycle 2026-12-16).

| Offset | Type | Meaning | Status | Source |
| --- | --- | --- | --- | --- |
| `+0x00` | ptr | Back-pointer to `vehicle::BaseObject` | Confirmed 2026-12-16 (cars, motorcycle); Ghidra 2.50 & 2.51 | Ghidra |
| `+0x18` | `GearData[8]` | Inline gear table (`0x30` bytes each, index `0` = R, `1..gearCount-1` forward: `+0x00` `minSpeed`, `+0x04` `maxSpeed`, `+0x08` `minEngineRPM`, `+0x0C` `maxEngineRPM`, `+0x10` `torqueMultiplier`, derived wheel RPM / slope / intercept, `+0x2C` `isReverse`) | Confirmed 2026-12-16 (cars, 7-speed, motorcycle) | Ghidra |
| `+0x198` | i32 | Gear count (including reverse at index `0`) | Confirmed 2026-12-16 (cars, 7-speed, motorcycle) | Ghidra |
| `+0x1A0` | f32 | Driven tire radius (m), cached from the first driven wheel setup | Ghidra 2.50 | Ghidra |
| `+0x1AC` | f32 | Shift timer: −FLT_MAX idle, counts down from `gearChangeTime` during a shift | Confirmed (scan, Ghidra 2.50) | Our scan, Ghidra |
| `+0x1B0` | f32 | `gearChangeTime` (TweakDB) | Confirmed (Ghidra 2.50) | Ghidra |
| `+0x1B4` | f32 | Gear-change cooldown timer (checked `< 0` in `ChangeGear`, reloaded from `+0x1B8`) | Confirmed (Ghidra 2.50) | Ghidra |
| `+0x1BC` | f32 | Reverse-direction delay timer (reloaded from `+0x1C0`) | Confirmed (Ghidra 2.50) | Ghidra |
| `+0x1C4` | i32 | Target gear: −1 N, 0 R, 1..`gearCount-1` | Confirmed (write tests 1–4; 2.51 verified in exe) | Our scan |
| `+0x1C8` | i32 | Engaged gear, the one that drives; −1 during a shift or in neutral | Confirmed (write tests 2–4; 2.51 verified in exe) | Our scan |
| `+0x1CC` | i32 | Previous gear | Confirmed (scan; 2.51 verified in exe) | Our scan |
| `+0x1D0` | f32 | RPM after a shift; read only while clutch is open during a shift (`Engine::LerpPostShiftRpm`) | Confirmed (test 3, Ghidra 2.50) | Our scan, Ghidra |
| `+0x34 + g × 0x30`, `+0x38 + g × 0x30` | f32 | Gear `g`'s straight line (0 R, 1…): engine RPM at a wheel speed of 0, and engine RPM per RPM of the driven wheels (`GearData` `+0x1C` and `+0x20`, the intercept and slope) | Used by the slipping clutch, driven on 2.50 (2026-12-17); seen in the 2.51 code | Our disassembly |
| `+0x2C + g × 0x30`, `+0x30 + g × 0x30` | f32 | Gear `g`'s driven wheel RPM at its `minSpeed` and `maxSpeed` (`GearData` `+0x14` and `+0x18`) | Seen in the 2.51 code; `+0x18` used by `gear_ratios.rs`, driven 2026-12-29 | Our decompile |

**Engine speed and road speed** (2.51, 2026-12-29): `Engine_Update` sets the driven wheels to (engine RPM − intercept) / slope of the engaged gear each step, `Transmission_EvalTorqueCurve` looks the torque up on the same line, and `Transmission_ChangeGear` takes the RPM after a shift from it. All three read the car's own table live. The line goes through (`minSpeed`, `minEngineRPM`) and (`maxSpeed`, `maxEngineRPM`), so it mostly isn't 0 RPM at a standstill, as a real gear's is: one car's 2nd is at 2,037. With the manual gearbox on, the plugin (`crates/plugin/src/game/gear_ratios.rs`) makes the intercept 0 and the slope `maxEngineRPM` over the wheel RPM at `maxSpeed`, in the player's car only (the top gear takes the `maxEngineRPM` of the gear before if its own is higher, or on some cars it would be the shorter gear), and puts the game's line back. What else reads the line isn't known.

**Past a gear's top speed** (2.51, recorded 2026-12-29 on three cars, the lines ours, and read in the code): nothing holds the car at `maxSpeed` or `maxEngineRPM`. The engine keeps its full torque up to its own `maxRPM`; over it the game cuts the torque for 0.05 s at a time, which leaves only the engine's `resistanceTorque` (−50 Nm on the MaiMai P126). Only in the top gear, and on two of the three cars, the torque falls in a straight line from the middle of the gear's speed range (`minSpeed` to `maxSpeed`, by the driven wheels' speed) to a share of itself at `maxSpeed`, and stays there: 0.93 on the Turbo-R V-Tech, about 0.83 on the MaiMai. The Tanishi T400 kept all of it up to 31 m/s, past the middle of its 28 to 32. The MaiMai's starts to fall at the same place with the game's lines. The share is the car's TweakDB `finalGearTorqueDecimationScalor` (transmission `+0x1A8`); at 0.99 or more there is no fade. `Transmission_EvalTorqueCurve` does this. The game didn't change the table while driving, and reverse's line is 0 RPM at a standstill in all three.

**Speeds are true ones, the dash's aren't:** a game unit is about a meter (distance driven matches the recorded speed within 0.1%, and the wheelbases are life-size), but the game's HUD multiplies the speed by its curve `vehicle_ui`/`speed_to_multiplier` (`car_hud.swift`). Read from the game (2.51, 2026-12-29), the dash shows this many times the true speed: 1.06 near a standstill, 1.14 at 17 mph true, 1.22 at 34, 1.31 at 50, 1.43 at 67, 1.57 at 78, 1.78 at 90, 1.92 at 95, and 2.06 from about 100 on. So 45 mph true shows as 57, 67 as 96 and 101 as 207. The plugin logs the curve once per game start (`dash speed, true mph -> shown mph`), and recordings have the shown speed (`dash_speed`).

**Power at the road** (2.51, flat runs of the same three cars, 2026-12-29: `telemetry-1798578777`, `-1798578907`, `-1798579087`, `-1798579455`, `-1798579229`; `scripts/dyno.py`): what the cars gained in speed and height plus the air drag, against engine torque × RPM at full throttle, by gear: 56 to 60% on the Turbo-R V-Tech (3rd to 7th), 55 to 65% on the Tanishi (3rd to 6th), 72 to 96% on the MaiMai (3rd to 6th), less in 1st and 2nd (20 to 70%). Why it isn't all of it isn't known. Coasting out of gear, the air took 1.16 × factor × v² N from the V-Tech and 1.15 from the Tanishi and the MaiMai (the Avenger's 1.05, and the code's 1.2). Uphill, the MaiMai and the Tanishi lose only about half of what the climb should cost: the cars' `UphillDriveHelper` has `slopeCompensationFactor` 0.5 (up to 45° on the MaiMai, 20° in the standard one). The horsepower the scanner shows is typed into the car's `VehicleUIData` record and isn't worked out from the engine: 740, 126 and 230 hp, where the engines make 490, 108 and 143. Their peak torque is 95% of TweakDB `engineMaxTorque` on all three.

Hook: `Transmission::ChangeGear`, address hash `2988707990` (2.50 RVA `0x81DB9C`, 2.51 RVA `0x26B8970`), `bool (Transmission*, int requestedGear, bool instant, bool force)`. Sole reader of the global `Vehicle/BlockChangeGear` option (`0x143917138` on 2.50). `gear_hook.rs` detours it and returns `false` only when `trans` matches the player's driven vehicle's `[vehicle+0xBC8]` while the manual gearbox is on (also on ticks it writes no gear: unfocused, no wheel), leaving NPC vehicles and passenger scenes untouched.

**Don't write:** setting target gear `+0x1C4` = −1 while `engagedGear != -1` or `shiftTimer > 0` **crashes the game** (`Engine_Update` `0x1406e01e8` indexes `gears[targetGear]` whenever `Transmission_IsNeutralIdle` (`engagedGear == -1 && shiftTimer <= 0`) is false). When `engagedGear == -1` and `shiftTimer <= 0`, `targetGear = -1` is vanilla's idle-neutral state and is safe: both the standstill hold and manual-gearbox deactivation from Neutral use it (leaving `targetGear == 1, engagedGear == -1` when manual turns off locks out `Transmission::ChangeGear(1)`, which requires `requestedGear != targetGear`). Details in [Memory scan](memory-scan.md#transmission-state-2026-11-25) and [task 9](../tasks/09-manual-gearbox.md).

# Engine

At `[vehicle+0xBD0]`. Found via static analysis in Ghidra on 2.50 (see [#78](https://github.com/adam-huganir/dryverpunk/issues/78) and [#82](https://github.com/adam-huganir/dryverpunk/issues/82)) and verified present on 2.51; confirmed in game 2026-12-16 on cars (`telemetry-1797455106.drvp`, `telemetry-1797472654.drvp`) and a motorcycle (`telemetry-1797472351.drvp`). `engine.rs` checks `[engine+0x00] == vehicle` and value ranges before trusting any read.

| Offset | Type | Meaning | Status | Source |
| --- | --- | --- | --- | --- |
| `+0x00` | ptr | Back-pointer to `vehicle::BaseObject` | Confirmed 2026-12-16 (cars, motorcycle); Ghidra 2.50 & 2.51 | Ghidra |
| `+0x14` | f32 | Live simulated engine RPM (unsmoothed physics tick) | Confirmed 2026-12-16 (0.0 RPM median steady-state diff vs `bb RPMValue`, no lag; cars and motorcycle) | Ghidra |
| `+0x18` | f32 | Display RPM (`SmoothDamp`'d, with redline jitter and `forceReverseRPMToMin`) | Ghidra 2.50 | Ghidra |
| `+0x34` | f32 | Clutch share, 0 open to 1 closed (`Engine::UpdateClutchAndTorque`, [#78](https://github.com/adam-huganir/dryverpunk/issues/78)) | Ghidra 2.50 & 2.51 | #69, Ghidra |
| `+0x38` | u8 | Clutch state: 0 engaged, 1 disengaging, 2 open, 3 engaging | Ghidra 2.50 | Ghidra |
| `+0x60` | u8 | Engine running flag (`0` off, `1` on) | Confirmed 2026-12-16 (cars, motorcycle, engine-off) | Ghidra |
| `+0x68` | f32 | `minRPM` (idle, from TweakDB `vehEngineData`) | Confirmed 2026-12-16 (800 car, 900 bike) | Ghidra |
| `+0x6C` | f32 | `maxRPM` (redline, from TweakDB `vehEngineData`) | Confirmed 2026-12-16 (7100 car, 6450 bike) | Ghidra |

# Wheeled physics

`vehicle::WheeledPhysics` at `[vehicle+0x2D0]`.

| Offset | Type | Meaning | Status | Source |
| --- | --- | --- | --- | --- |
| `+0xC50` | f32 | `maxWheelTurnDeg`, equals the TweakDB value; `wheel_phys::max_wheel_turn` reads the car's own lock (before `steer_taper` compensation) and validates against the rigid-body back-pointer and `5..=120°` | Confirmed 2026-11-26 (find: 45, then the two turn rates) | Fork (`+0xC10` there) |
| `+0xC54`, `+0xC58` | f32 | `wheelTurnMaxAddPerSecond`, `wheelTurnMaxSubPerSecond` | Confirmed 2026-11-26 (2000 each, our override) | Fork, +0x40 |
| `+0xC68` | f32 | Likely `turnUpdateMaxSpeedThreshold`, then the mid-speed turn change and turn multipliers (`+0xC6C`, `+0xC70`) | Fits (45, 1.58, 1 with our override) | Fork, +0x40 |
| `+0xC10` | — | `maxWheelTurnDeg` in the fork | **Wrong on 2.50** (reads 0.03) | Fork |
| Others from `+0xC10` | f32 | The fork's drive model parameters (turn update, braking friction, weight transfer, slip curve scales) | Fork; probably +0x40 like the ones above | Fork |
| `+0xE4`, `+0xE8` | f32 | Wheelbase and track width (m), used by `WheeledPhysics_GetWheelVerticalLoad` (`0x14061cb4c`) | Ghidra 2.50 | Ghidra |
| `+0xEC` | f32 | Static front weight share (0..1; rear is `1 - share`) | Ghidra 2.50 | Ghidra |
| `+0xF4` | f32 | Commanded steering angle (deg), ±`maxWheelTurnDeg` | Confirmed 2026-11-26 (scan: corr 0.98 with the wheel) | Our scan |
| `+0xF8` | f32 | Steering input, −1..1 | Confirmed 2026-11-26 (scan) | Our scan |
| `+0xC90` | f32 | Air resistance factor, TweakDB `airResistanceFactor` (Avenger and Caliburn 2.4, Mackinaw 2.7, trucks 5.5, a motorcycle 0.8, with General Vehicle Fixes installed). `0x1406e5670` adds factor × v² × a constant × its third argument to the rigid body's force each step, against the velocity; measured 1.15 to 1.16 N per unit on three cars (MaiMai P126, Turbo-R V-Tech, Tanishi T400; 2.51, 2026-12-29), about 1.05 on the Avenger before (2.52 v² N, 2026-12-18) | Confirmed 2026-12-18 (read in game on eight vehicles; coast-down) | Ghidra |
| `+0xC98` | f32 | Neutral brake (m/s²), TweakDB `lowVelStoppingDeceleration`. `0x1406e5558` takes it off the car's velocity each step while engaged gear is −1 with no gear change running, at 0.1 to 100 m/s, if the game option `Vehicle/EnableLowVelStoppingResistance` is on (it is by default). Holds a car on a slope at 0.1 m/s. The gearbox sets it to 0 while no gear is in (`gearbox.free_roll`) and puts it back | Driven on 2.50 (2026-12-17, free rolling); the same use, `mulss` by `+0xC98` after the `PhysicsData` `+0x1BC` load, read from the 2.51 exe (2026-12-17) | Ghidra |
| `+0xCA0`, `+0xCA4` | f32 | Longitudinal and lateral weight-transfer factors (`WheeledPhysics_GetWheelVerticalLoad`) | Ghidra 2.50 | Ghidra |
| `+0xCB0` | u64 | `VehicleWheelsFrictionMap` TweakDB record ID (`WheeledPhysics_GetWheelFrictionPreset` `0x1406e3e2c`) | Ghidra 2.50 | Ghidra |
| `+0xCC8`…`+0xCD0` | f32 | Slope traction reduction parameters (`WheeledPhysics_GetSlopeTractionFactor` `0x14061c90c`) | Ghidra 2.50 | Ghidra |
| `+0xCD4` | f32 | `brakingEstimationMagicFactor` (TweakDB `VehicleDriveModelData`; `WheeledPhysics_EstimateBrakingDistance` `0x1406e86cc`) | Ghidra 2.50 | Ghidra |
| `+0xE30` | f32 | `differentialOvershootFactor` (TweakDB `VehicleDriveModelData`; `WheeledPhysics_GetWheelTurnSpeedRatio` `0x1406e43ec`) | Ghidra 2.50 | Ghidra |
| `+0xE38`, `+0xE3C` | f32 | Inner and outer front wheel angle (deg; ±54.4 and ±37.9 on the user's car at 45° lock) | Confirmed 2026-11-26 (scan) | Our scan |
| `+0xE40`, `+0xE44` | f32 | Commanded angle and input again | Confirmed 2026-11-26 (scan) | Our scan |
| `+0x5D0` | u32 | Active wheel setup count (`StaticArray<WheelSetup, 4>` at `+0x110`: `4` on `CarPhysics`, `2` on `BikePhysics`; `wheel_phys.rs` uses this to match class instead of rear contact positions) | Confirmed 2026-12-16 (cars including 6-wheel Alvarado = `4`, motorcycle = `2`) | Ghidra |
| `+0x5E0 + i·0x190` | struct | Wheel `i` runtime data (`StaticArray<WheelRuntime, 4>`), [below](#wheel-runtime-data). The fork has `0x188` per wheel | Confirmed 2026-11-26: each block's rigid body pointer found at `0x620`, `0x7B0`, `0x940`, `0xAD0` | Fork, our scan |
| `+0xC20` | u32 | Active wheel runtime count (`StaticArray<WheelRuntime, 4>`: `4` cars, `2` bikes; scanned by `VehicleWheeledObject_GetFlatTireIndex`) | Ghidra 2.50 | Ghidra |
| `+0xDD0` | ptr | `wheelAuxArray` (`StaticArray<0xD00, 4>`, heap `0x3410` bytes, count at `+0x3400`) | Ghidra 2.50 | Ghidra |
| `+0xDE0` | ptr | Typed owner pointer (`vehicle::BaseObject*`) | Ghidra 2.50 | Ghidra |

**Physics hierarchy and 6-wheel vehicles (Ghidra 2.50 + Alvarado V4FH 570 Herman test, 2026-12-16):** `VehiclePhysics_Ctor` (`0x1405cee98`) has only two subclasses: `WheeledPhysics_Ctor` (`0x1405ce890`) and `TankPhysics_Ctor` (`0x1414bce24`, Basilisk). `WheeledPhysics_Ctor` has only `CarPhysics_Ctor` (`0x1405ce71c`, always `wheelCount = 4`, inline capacity 4) and `BikePhysics_Ctor` (`0x14133e3e8`, always `wheelCount = 2`). Visual 6-wheel cars (e.g. Alvarado V4FH 570 Herman, verified across `telemetry-1797471719/1804/1919.drvp`, 6,410 frames) run standard 4-wheel `CarPhysics` (`wheelCount = 4`, `sum(w0..w3 load) = m·g` exact); extra visual wheels live only in `VehicleDestruction` (`StaticArray<DestructibleWheel, 8>` at `+0x2C0`, stride `0x60`, count at `+0x5C0`) and remap punctures onto physics wheels `0..3` via `DestructibleWheel +0x18` (`i16 linkedTire`) in `VehicleDestruction_FlattenWheel` (`0x142bb24c0`).

# Wheel runtime data

`physicsVehiclePhysicsInsert2` in the fork. On 2.50 each block is `0x190` bytes (fork `0x188`), starting at `[vehicle+0x2D0]+0x5E0`. Up to the surface (`+0xA0`) the fork's offsets hold; from somewhere between `+0xA8` and `+0xE8` on, fields sit **8 bytes later** than the fork's. Offsets below are inside the block, on 2.50. Wheels: **w0 front left, w1 front right, w2 rear right, w3 rear left** (fronts from the steering angles; rears from the wheel positions: w0 to w3 is the wheelbase, w0 to w2 the diagonal).

Checked against four recordings (2026-11-26) and three cars: `memscan-1795714431` (steering lock to lock, slow driving), `telemetry-20261126-124021.csv` (car 1, 1,750 kg, 47 s: up to 40 m/s, reverse, a jump, wheelspin, full braking) and `telemetry-20261126-124722.csv` (car 2, 960 kg, 102 s: full lock, full braking, wheelspin, two jumps) and `telemetry-20261126-130038.csv` (car 3, the Delamain, 1,930 kg, 46 s on a fresh character: braking and rough surfaces). CSV column names in brackets.

| Offset (2.50) | Fork | Type | Meaning | Status |
| --- | --- | --- | --- | --- |
| `+0x00` | `+0x00` | Vector3 | Wheel world position; goes to infinity while the wheel is in the air | **Confirmed** (memory scans, two cars: wheelbase 3.20 m on car 1 and 3.37 m on car 3, track 1.80–1.84 m, steady; the heading they give matches the body's yaw rate) |
| `+0x14` | | f32 | Ground contact normal Z (`WheeledPhysics_GetSlopeTractionFactor` `0x14061c90c`) | Ghidra 2.50 |
| `+0x40` | `+0x40` | ptr | The rigid body (`[vehicle+0x2D8]`) | **Confirmed** |
| `+0x50`…`+0x58` | | Vector3 | Unit longitudinal tire force direction (world space; `WheeledPhysics_ApplyTireForces` `0x1406e14e8`) | Ghidra 2.50 |
| `+0x5C`…`+0x64` | | Vector3 | Unit lateral tire force direction (world space; `WheeledPhysics_ApplyTireForces` `0x1406e14e8`) | Ghidra 2.50 |
| `+0x70` | | f32 | Raw suspension normal force (used by `WheeledPhysics_GetWheelVerticalLoad` when mode `0`) | Ghidra 2.50 |
| `+0xA0` | `+0xA0` | CName | **Surface** (`physMaterial`; CSV `surface`, as text). Data-driven `CName`s from `base\physics\physicsmaterials.physmatlib` (84 materials total: `default_material.physmat` plus 83 named materials, all listed in `crates/core/src/ffb/surfaces.rs`; only `sand`, `mud` and `dirt` carry `vehicleTraction = Gravel`). `default_material.physmat` appears for a third to a half of a drive, including roads driven at 27 m/s | **Confirmed** 2026-11-26 (names resolve through the engine's name pool); full library dumped via WolvenKit 2026-12-16 |
| `+0xBC` | `+0xB4` | f32 | Fork: related to in air (`uBC`) | **Always 0**, including in the air |
| `+0xE4` | | f32 | **Wheel angular velocity** (rad/s; `angularVel`), positive forward / negative reverse, averaged across driven wheels in `WheeledPhysics::GetDrivenWheelRpm` ([#82](https://github.com/adam-huganir/dryverpunk/issues/82)) | **Confirmed** 2026-12-16 (car `0.425 m`, 6-wheel Alvarado `0.400 m`, motorcycle `0.290 m` front / `0.320 m` rear) |
| `+0xE8` | | f32 | **Applied longitudinal tire force (N)** (`WheeledPhysics_UpdateTires` `0x14061ce1c` → `WheeledPhysics_ApplyTireForces` `0x1406e14e8`; earlier recordings guessed `brakeTorque?`) | Ghidra 2.50 |
| `+0xEC` | | f32 | **Raw/unclamped lateral tire force (N)** (`WheeledPhysics_UpdateTires`; earlier recordings guessed `driveTorque?`) | Ghidra 2.50 |
| `+0xF0` | | f32 | **Applied lateral tire force (N)** (after 1-tick zero-crossing clamp × handbrake multiplier `+0x150`; applied along `+0x5C` in `WheeledPhysics_ApplyTireForces`) | Ghidra 2.50 |
| `+0xF4` | | f32 | Ground speed at the contact patch **along the wheel** (`groundSpeed?`): within 0.04 m/s of the car's `v_x`, corr 0.93–0.98; it doesn't rise in wheelspin, so it isn't the wheel's spin. Occasional spikes over 100. Used for the front tire slip angle ([08.1](../tasks/08-ffb/08.1-aligning-torque.md#version-4-grip-from-the-tires)) | Fits; used |
| `+0xF8` | | f32 | Ground speed at the contact patch **across the wheel** (`groundSpeedAcross?`): the tire's slip angle is atan(across / along). Read this way in Hardwired ([Credits](../references/credits.md)), where it drives the steering's lightness at the limit. Its sign convention isn't established, so only the size is used. A wheel off the ground holds stale values | Fits (Hardwired); used |
| `+0xFC` | | f32 | **Vertical load (N)** (`load`): stopped, the four sum to m·g (car 2: 9,418 N exactly at 960 kg); 0 in the air; shifts forward under braking (car 1 front +25%, rear −4%). Each wheel reads its share of the static weight while its contact is 1, so the sum doesn't rise on landings, even at 45 m/s; the impact shows in the damper force instead. Downforce raises the sum at speed, to 1.40 m·g at most seen, and one wheel to 0.395 m·g ([wheel load range](../tasks/10-wheel-physics.md#wheel-load-range)) | **Confirmed**, three cars |
| `+0x100` | `+0xF8` (`turnAngle`) | f32 | **Ground contact**, a fraction 0..1 (`contact`): 1 or 0 on smooth ground, but 0.7–0.99 on rough dirt and stone, even parked (`telemetry-20261126-201924.csv`; the plugin counts above 0 as on the ground, and until 2026-11-26 dropped the whole chassis read when it wasn't exactly 0 or 1; the layout check is now on the wheel loads, which sum past m·g only from downforce: 1.40 m·g at most on a car, 1.04 m·g on the Arch motorcycle); `+0x168` and `+0x16C` are copies. Per wheel: on rough ground single wheels lift for 0.1–0.4 s while the car's `IsInAir` stays false (car 3: 21 such lifts, and two diagonal wheels off for 1.6 s while crossed up on an obstacle) | **Confirmed**, three cars |
| `+0x104` | `+0xFC` | f32 | **Steering angle** (deg, left positive; inner wheel turns more: 54.4/37.9 on car 1, 62.4/34.1 on car 2, both at 45° lock) | **Confirmed**, two cars, same wheel order |
| `+0x108` | `+0x100` | f32 | Wheel rotation angle (0–360°); by differencing gives a tire radius of 0.36–0.38 m on car 1 and 0.21–0.25 m on car 2 | Fits; too coarse for wheel speed at the CSV rate |
| `+0x114` | | f32 | **Longitudinal slip** (scaled by `slipRatioCurveScale`; positive = wheelspin, negative = brake slip; `WheeledPhysics_UpdateTires`) | Ghidra 2.50 |
| `+0x118` | | f32 | **Lateral slip** (scaled by `slipAngleCurveScale`; `WheeledPhysics_UpdateTires`; earlier recordings logged this as `slip?`) | Ghidra 2.50 |
| `+0x11C` | `+0x114` | f32 | Visual displacement (0.36–0.57) | Fits |
| `+0x120` | `+0x118` | f32 | Logical spring compression (0–0.62); fronts compress under braking | Fits |
| `+0x124` | `+0x11C` | f32 | Swaybar displacement (mirrored between left and right) | Fits well |
| `+0x128` | `+0x120` | f32 | Damped spring force (−13,000 to 40,000; −44,000 to 52,000 across four drives). Not load (correlation 0.2–0.4 with `+0xFC`) but spring compression (0.7–0.85); its fast part is about 2.5 times larger on concrete and dirt than on asphalt. Drives the road texture ([08.5](../tasks/08-ffb/08.5-road-suspension.md)) | Fits; used |
| `+0x134` | `+0x12C` | f32 | **Time in the air** (s; `airTime`), per wheel: 0 on the ground, counts up off it; car 2's jumps of 0.70 and 0.48 s read 0.75 and 0.52 | **Confirmed**, three cars |
| `+0x144` | | f32 | Post-handbrake inverse-boost factor (`HandbrakeFrictionModifier_Update` `0x1406e28c0`) | Ghidra 2.50 |
| `+0x148`, `+0x14C` | | f32 | DriveHelper longitudinal and lateral friction multipliers (`WheeledPhysics_EvalLongTraction` / `EvalLatTraction`) | Ghidra 2.50 |
| `+0x150`, `+0x154` | | f32 | Handbrake lateral and longitudinal friction multipliers (`HandbrakeFrictionModifier_Update`) | Ghidra 2.50 |
| `+0x158` | | u8 | **`isFlat`** (`0` intact, `1` flat; written by `VehicleDestruction_SetWheelState` `0x142bb2ed0`, scanned by `VehicleWheeledObject_GetFlatTireIndex` `0x1406ea840`; read natively for all 4 wheels by `wheel_phys::flat_tires`) | **Confirmed** 2026-12-16 (`telemetry-1797475867.drvp`: `ToggleBrokenTire(0, true)` + `(2, true)` → `flat_tires = 5`) |
| `+0x170`, `+0x180` | | f32 | 0.1 and 0.025 on both cars | Constant |
| `+0x18C` | | f32 | Recorded in the CSV as `u18C`; not yet looked at | Unknown |
| `+0x178`, `+0x17C` | | f32 | Equal pair, scales with the tire (0.37–0.45 on car 1, about 0.27 on car 2); slightly larger than the radius from rotation | Tire size related |
| `+0x164` | | f32 | 56–65 grounded (39–73 on the Caliburn in Dogtown, `telemetry-20261129-205829.csv`), inf in the air | Unknown |

**Tire solver and soft ABS (`WheeledPhysics_UpdateTires`, `0x14061ce1c`):** longitudinal and lateral traction come from per-surface `VehicleWheelsFrictionPreset` curves (`long_speed_diff_to_traction`, `lat_speed_diff_to_traction`, `long_to_lat_speed_coeff`, `lat_to_long_speed_coeff`, plus `_rear` variants, in `FrictionPreset_GetCurveName` `0x14061fd4c`), scaled by vertical load (`+0xFC`), slope reduction (`WheeledPhysics_GetSlopeTractionFactor` `0x14061c90c`), DriveHelper multipliers (`+0x148`/`+0x14C`), handbrake multipliers (`+0x150`/`+0x154`), and burnout overrides (`BurnoutController_ApplyLongFrictionScale` `0x142bb18d4` and `BurnoutController_ApplyYawAssistForce` `0x142bb1748`). Above `8.0 m/s`, off handbrake and outside burnout, the solver caps braking torque at `0.8×` the single-tick stop torque — a built-in soft ABS that explains why no car fully locks a wheel under straight braking in recordings. Under `8.0 m/s`, on handbrake, or on cars with higher brake slip, longitudinal slip (`+0x114`) goes negative and can drive lock-up effects ([08.7](../tasks/08-ffb/08.7-slip-effects.md)).

# Wheel setup

`vehicle::Wheel` in the fork (`physicsVehiclePhysicsInsert1`, `0x130` bytes), the engine's copy of the car's TweakDB wheel presets: four structs inside the wheeled physics, at `[vehicle+0x2D0]+0x110 + i·0x130` (`0x110`, `0x240`, `0x370`, `0x4A0`). Structs 0 and 1 hold the front preset and 2 and 3 the back preset (left and right within each pair not yet known). Found 2026-11-26 with poke set 5 (`findset` of the Delamain's TweakDB values): every value of both driving presets matched in its struct.

`crates/plugin/src/game/spec.rs` reads the confirmed fields once per car into the car's `Spec` (`crates/logic/src/car/spec.rs`): the dimensions, total travel, rolling resistance, the two friction multipliers, mass, braking torque, spring and swaybar stiffness, damping, and the drive and handbrake flags. It also takes the engine's greatest torque (`+0x64`) and flywheel (`+0x78`), the transmission's gear table and shift time, and the body's masses.

| Offset | Field | Delamain front / back | Status |
| --- | --- | --- | --- |
| `+0x60`, `+0x64`, `+0x68` | Fork: boneDistance, actualTotalVerticalDistance, actualVisualSuspensionDroop | 0.45, 0.6, 0.15 | Fork names; not TweakDB values |
| `+0x6C`…`+0x78` | tireRadius, rimRadius, tireWidth, wheelOffset | 0.38, 0.32, 0.33, 0.05 | **Confirmed** (dimensions preset) |
| `+0x7C` | Fork: tireLateralSlipEffectMul | 1 | Fork name |
| `+0x80` | tireRollingResistanceCoef | 0.002 | **Confirmed** |
| `+0x84`, `+0x88` | frictionMulLongitudinal and frictionMulLateral (order open: equal on the Delamain; the Archer's 0.88/0.89 will tell) | 0.87 / 0.86 | **Confirmed** by value; the fork calls them damping rates |
| `+0x8C`, `+0x90` | Unknown, differ front to rear (fork: tireLongitudinalSlipEffectMul, tireFrictionCoef) | 0.68, 1.0 / 0.91, 1.2 | Not plain TweakDB values (TweakDB `tireFrictionCoef` is 1): derived grip or slip factors, the likeliest input for a grip limit |
| `+0x94` | mass | 25 | **Confirmed** by value; the fork calls it frictionMulLongitudinal |
| `+0x98`, `+0x9C` | tireGrip, invTireGrip | 1.805, 0.554 (= 1/1.805) | Fork names, consistent; tireGrip isn't a TweakDB flat of the preset |
| `+0xA0` | maxBrakingTorque | 580 / 380 | **Confirmed** |
| `+0xA4` | springStiffness × 1,635 | 32,700 / 29,430 (20 / 18) | **Confirmed** by ratio; changes slightly while driving |
| `+0xA8` | swaybarStiffness × 1,635 | 27,795 / 24,525 (17 / 15) | **Confirmed** by ratio |
| `+0xAC`, `+0xB0` | swaybarDisplacementLimit, swaybarLengthScalar | 0.14, 1.6 / 1.3 | **Confirmed** |
| `+0xB4`, `+0xB8` | springDamping, springReboundDamping | 3,300, 2,800 / 3,200, 2,600 | **Confirmed** |
| `+0xBC`, `+0xC0` | springBoundDampingLowRate, springReboundDampingLowRate | 1,900, 1,800 / 1,800, 1,700 | **Confirmed** |
| `+0xC4`, `+0xC8` | springDampingLowRateCompression, springDampingHighRateCompression | 0.26, 0.4 | **Confirmed** |
| `+0xCC` | extremeCompressionEventScalor | 0.7 | **Confirmed** |
| `+0xD0` | visualSuspensionDroop | 0.15 | **Confirmed** |
| `+0xD4` | Fork: logicalSuspensionCompressionLength | 0.45 | Not the TweakDB value (converted?) |
| `+0xD8` | visualSuspensionCompressionLength | 0.11 / 0.15 | **Confirmed** |
| `+0xDC` | wheelsVerticalOffset | 0 | Fits |
| `+0xE0` | `isDrive` (u8, `1` driven / `0` non-driven; `WheeledPhysics::GetDrivenWheelRpm`) | — | Ghidra 2.50 |
| `+0xE2` | `isHandbrake` (u8, `1` handbrake-affected wheel / `0` not; `HandbrakeFrictionModifier_Update`) | — | Ghidra 2.50 |
| `+0xE8` | `owner` (`WheeledPhysics*`) | — | Ghidra 2.50 |
| `+0x120`, `+0x128` | `suspensionBoneName`, `wheelBoneName` (`CName`; bound by `CarPhysics_GetWheelBoneName` / `BikePhysics_GetWheelBoneName`) | — | Ghidra 2.50 |
| `+0xF0`… | Changing values, not floats in range | | Not part of the preset |

Named from the Delamain's search values (which come in TweakDB flat order) against the Archer Hella's resolved flat names, then a dump of the Delamain's four structs from memory scan `memscan-1795718077`. The CET mod writes each car's presets to `wheel-presets-<record>.txt`.

# Rigid body

`vehicle::PhysicsData` at `[vehicle+0x2D8]`.

| Offset | Type | Meaning | Status | Source |
| --- | --- | --- | --- | --- |
| `+0x00` | Vector3 | Force accumulator | Fork | Fork |
| `+0x0C` | Vector3 | Torque accumulator | Fork | Fork |
| `+0x18` | Vector3 | Velocity (world, m/s) | **Confirmed** 2026-11-26 (its length matches the car's speed, corr 1.000, two scans) | Fork |
| `+0x24` | Vector3 | Angular velocity (rad/s); **z at `+0x2C` is the yaw rate**, counter-clockwise from above | z **confirmed** 2026-11-26: against the heading from the wheel positions (corr 0.97 and 0.99, ratio 1.0, two cars), and in game against CET's heading-derived yaw rate (corr 0.991, ratio 1.004); x and y not checked | Fork |
| `+0x30` | Quaternion | Orientation in the fork | **Wrong on 2.50** (not a unit quaternion: norm 0.0001–0.1) | Fork |
| `+0x40` | f32 | Inverse mass | Fork | Fork |
| `+0x170` | Vector3 | World position of the body, on the car's center line; used as the center of mass | Fits: 0.461 of the wheelbase from the rear axle on car 1, its front load share (0.459). The Delamain reads 0.57 against a load share of 0.51 (open; it may have stood on a slope). Updated at a different moment than the wheel positions, so moving the two disagree by up to about 0.2 m along the car | Fork |
| `+0x180` | ptr | Back-pointer to the vehicle | Confirmed 2026-11-26 (equals `vehicle`) | Fork, Kineticle |
| `+0x1B4` | f32 | Alternative chassis mass; flag `+0x1B8` (u8) selects it | Confirmed by Kineticle | Fork, Kineticle |
| `+0x1BC` | f32 | Total mass | Confirmed 2026-11-26 (1,750 kg) | Fork, Kineticle |
| `+0x1C0` | f32 | Chassis mass | Confirmed by Kineticle | Fork, Kineticle |
| `+0x1C8` | Vector3 | Moment of inertia scale | Fits (1, 1, 1 on two cars) | Fork |
| `+0x1D4` | Vector3 | Center of mass offset, car frame (x right, y forward, z up?) | Fits: (0, −0.13, 0.08) on car 1, (0, 0.06, 0.22) on the Delamain; not used | Fork |

Hook seen in Kineticle: the physics step, address hash `547299556`, `void (void*, void* chassis, PhysicsData*, float, float dt)`. Not used.

# Vehicle state

`VehicleState` at `[vehicle+0x5F0]`, holding the vehicle's live kinematic state read by steering speed taper, vertical-load weight transfer and DriveHelpers (Ghidra 2.50).

| Offset | Type | Meaning | Status | Source |
| --- | --- | --- | --- | --- |
| `+0x20` | Quaternion | World-space orientation `(x, y, z, w)` (`VehicleState_GetPlanarSpeed` `0x1406e45f0`) | Ghidra 2.50 | Ghidra |
| `+0x30` | Vector4 | World-space linear velocity `(vx, vy, vz, w)` | Ghidra 2.50 | Ghidra |
| `+0x80` | Vector4 | World-space linear acceleration (used for lateral weight transfer in `WheeledPhysics_GetWheelVerticalLoad`) | Ghidra 2.50 | Ghidra |
| `+0xB0` | Vector4 | World-space angular velocity `(wx, wy, wz, 0)` (`VehicleState_GetYawRate` `0x140619628`) | Ghidra 2.50 | Ghidra |
| `+0xC8` | f32 | Signed planar speed (`VehicleState_GetSignedPlanarSpeed` `0x1406e45b4`) | Ghidra 2.50 | Ghidra |
| `+0xCC` | f32 | Speed scalar read by steering speed taper (`steer_taper.rs`) | Confirmed | Ghidra |
| `+0xDC` | f32 | Signed longitudinal acceleration (m/s²) | Ghidra 2.50 | Ghidra |
| `+0xF8` | f32 | Aerodynamic downforce (N), split evenly across `wheelCount` in `WheeledPhysics_GetWheelVerticalLoad` | Ghidra 2.50 | Ghidra |
| `+0xFC` | f32 | `gravityMultiplier` (`1.0` grounded, `>1.0` airborne; written by `InAirGravityModifier_Update` `0x1406e2c08`) | Ghidra 2.50 | Ghidra |

# Steering speed taper (code)

Linear steering (`crates/plugin/src/game/steer_taper.rs`, setting `steer.linear_lock`) calls the game's curve value function and reads the curve key table, so it needs code addresses (RVAs), not only data offsets. They are kept per game build in `crates/plugin/src/game/build.rs`, which holds everything that differs between builds and picks the running one by the exe's numeric file version. Steering checks that build's instruction bytes at each address first and does nothing if they don't match, or if the exe is no known build.

| | 2.50 (exe 3.0.88.46235) | 2.51 (exe 3.0.88.65183) |
| --- | --- | --- |
| Turn update (start, from the exe's function table) | `0x61F538` | `0x26C6405` |
| Curve value function, `(entry, x: f32) -> f32` | `0x62008C` | `0xE17710` |
| Curve key table (the speed curve `c0` first) | `0x3D0FDD0`, addressed by the wrapper at `0x61FB14` | `0x4D70C48`, addressed in the turn update at `0x26C6534` (the wrapper is inlined) |
| Curves getter (`[vehicle+0x2E0]`) | `0x6E3954` | `0x2623040` |

- **Data offsets are the same on both:** vehicle `+0x2E0` and `+0x5F0`, state `+0xCC`, wheeled physics `+0x60`, `+0x108`, `+0xC5C` and `+0xC50`, curve set entries `+0x40`, count `+0x4C`, `0x40` bytes each.
- **Status:** 2.50 confirmed in game. 2.51 read from the exe (2026-12-14) and **not run in game yet**.

# The engine tick

Each physics step one function moves the engine's speed on and sets the speed the driven wheels turn at. `crates/plugin/src/game/clutch_hook.rs` (setting `gearbox.clutch_slip`) hooks it: `0x6E01E8` on 2.50, `0x26B9CB0` on 2.51, `void (engine, dt: f32)`, its first bytes checked before. The engine is `[vehicle+0xBD0]`:

| Offset | Type | Meaning |
| --- | --- | --- |
| `+0x14` | f32 | Engine speed (RPM) |
| `+0x1C` | f32 | The speed the driven wheels are set to (wheel RPM) |
| `+0x20`, `+0x28`, `+0x2C` | f32 | Of the driven wheels, added up by the wheel tick: moment of inertia, ground reaction torque, brake torque |
| `+0x24` | f32 | Engine torque times the gear's ratio |
| `+0x34` | f32 | Clutch, 0 open to 1 closed |
| `+0x68`, `+0x6C` | f32 | Least and greatest RPM |
| `+0x74`, `+0x78` | f32 | Ratio that divides `+0x20` and `+0x28`; flywheel moment of inertia |

With the clutch closed: net = `+0x24` + `+0x28` / `+0x74` + `+0x2C`; the engine gains net × dt / (`+0x78` + `+0x20` / `+0x74`), in rad/s, held between idle and the maximum; and the wheels are set to the gear's line at that speed, (RPM − transmission `+0x34 + g × 0x30`) / `+0x38 + g × 0x30` (`GearData` `+0x1C` and `+0x20`). The wheel tick (`0x61CE1C` on 2.50) then gives each driven wheel that speed at once, whatever torque it takes, and applies the brakes after. With the clutch part closed the wheels go that share of the way each step, so a half-closed clutch locks within a few steps too: the share isn't a torque limit. From the same base, `+0x28 + g × 0x30` is the torque ratio (`GearData` `+0x10`) and `+0x44 + g × 0x30` (u8, `GearData` `+0x2C`) marks a line that runs backward (reverse). The engine's greatest torque is engine `+0x64` (the game divides it by the car's mass at `0x6EE408` on 2.50), times three factors: engine `+0x54` and `+0x08`, and `[vehicle+0xA48]`, which starts at 1. What moves the factors isn't known.

Just before it, the torque tick (`0x6E35A8` on 2.50, `0x26B95D0` on 2.51, same signature) fills `+0x24`: the gear's ratio × the greatest torque (above) × the torque curve (0 to 1; `0x6E3AAC` on 2.50, `0x26B8D90` on 2.51) × throttle, less the engine's own drag. It looks the curve up at the engine speed `+0x1C` stands for on the gear's line, not at `+0x14`; that is its only use of `+0x1C`. The two are the same in the stock game with the clutch closed. While ours slips, a second hook puts the wheel speed that stands for the engine's own speed there for the length of the call. The throttle is `[vehicle+0x2B4]` (0 to 1, the same on both). `+0x60` (u8) is 0 with the engine off, and then the engine tick is skipped.

Read from both exes (2026-12-17). Driven on 2.50 the same day (Avenger and Emperor, G29); not run on 2.51.

# Gear-change sound

The game plays a car's gear-change sound from its own gear change request, which the manual gearbox doesn't go through. `crates/plugin/src/game/shift_sound.rs` (setting `gearbox.shift_sound`) does that part itself. The code addresses are kept per game build in `offsets/build.rs` and their bytes checked first, as for the steering taper.

Between two gears (not from neutral) the request also starts the exhaust's effect, `veh_on_gear_change` on `exhaust_gear`: `0x12E5D78` on 2.50, `0x26F5FB0` on 2.51, with `[vehicle+0x5F8]`, an object that begins with a pointer to the car. It queues an event on the car's entity under the entity's own lock.

`[vehicle+0x608]` is the car's audio object:

| Offset | Type | Meaning |
| --- | --- | --- |
| `+0x138` | ptr | Its `+0x48` (u64) is the id of the sound object the sound parameters go to: a key the game looks up (0: none), not a pointer |
| `+0x198` | | The sound emitter the car's events are posted on |
| `+0x1B8`, `+0x1B0` | ptr | Two sound sets; `+0x41A` (u8) picks the second when not 0 |
| set `+0x238`, `+0x240`, `+0x248`, `+0x250` | CName | Change up beginning and ending, change down beginning and ending (`audioVehicleMechanicalData`, by order) |
| `+0x4A4` | i32 | The gear as the sounds know it: −1 reverse, 0 neutral, 1… |

| | 2.50 | 2.51 |
| --- | --- | --- |
| Send a sound parameter, `(audio, 0x23 = gear, value: f32, 0)` | `0x622228` | `0x264C010` |
| Post an event, `(audio + 0x198, name, event, name)`; it queues under the game's own lock | `0x9E8CA0` | `0xA028D0` |
| Emitter name (CName) | `0x3BF74C0` | `0x500C008` |

Read from both exes (2026-12-16). Heard in game on 2.50 with the exhaust's effect (2026-12-17, Avenger and Emperor); not run on 2.51.

# Motorcycles

Checked 2026-11-27 on the Arch (`Vehicle.cs_savable_arch`, 380 kg), direct mode, gearbox off: `telemetry-20261127-164155.csv` (79 s, up to 34 m/s, gears 1–6, jumps, collisions) and memory scan `memscan-1795815758` (35 s, 1st to 6th and a stop). Most of the car layout holds:

| Path | On a bike | Status |
| --- | --- | --- |
| `+0x264`…`+0x278` | Same driving inputs (accelerate 0..1, decelerate 0..0.43, TurnX −0.78..0.49) | **Confirmed** (scan) |
| `[+0xBC8]+0x1C4`, `+0x1C8`, `+0x1CC` | Same transmission: target, engaged and previous gear follow the blackboard gear (−1, 1–6); target and engaged −1 at a standstill, as on a car | **Confirmed** (scan) |
| `[+0x2D0]+0xC50` | `maxWheelTurnDeg` reads 64 | Fits |
| `[+0x2D0]+0xF4` | Commanded steering angle (equals w0's) | **Confirmed** (CSV) |
| `[+0x2D0]+0xF8`, `+0xE38`…`+0xE44` | Not the car's fields: 0, constant 0.08, ±12, 0, 0 | Car only |
| Wheel blocks | **w0 front** (steers, ±37°, corr −0.96 with the wheel), **w1 rear** (steer 0); `WheeledPhysics +0x5D0` (`wheelCount`) reads `2` on bikes and `4` on cars, which `wheel_phys.rs` checks against the `vehicleBikeBaseObject` class check (replacing the earlier zero rear-positions check that dropped `Chassis` when a car's rear wheels went airborne). Contact up to 1.5 is accepted on two wheels only (cars 0..1). Wheelbase from the positions 1.70 m (`wheel_phys.rs` accepts 1.0–6.0 m on two wheels, 1.5–6.0 m on four). Load sums to at most 1.04 m·g | **Confirmed** (CSV, scan, 2026-12-16) |
| Wheel `+0x100` contact | Up to **1.13** on a bike (cars never passed 1), on 7% of ticks; the chassis check (`plausible`) allows up to 1.5 since 2026-11-27 (it dropped those ticks at 0..1) | **Confirmed** (CSV) |
| `[+0x2D8]` rigid body | Back-pointer, mass (380), velocity and yaw rate as on a car | **Confirmed** (CSV) |

The blackboard has `BikeTilt` (degrees, −72 to 87 in this ride). No crash in this ride; the one bike crash (2026-11-27 16:35) was an access violation in the game's render code with no Dryverpunk code on the stack, gearbox off.

# Sources

- **Our scan:** [Memory scan](memory-scan.md) recordings and pokes.
- **Fork:** jackhumbert's [RED4ext SDK fork](https://github.com/jackhumbert/RED4ext.SDK) (Let There Be Flight, MIT), commit `21efd42`: `vehicleBaseObject.hpp`, `vehiclePhysics.hpp`, `vehiclePhysicsData.hpp`, `vehiclePhysicsInsert1/2.hpp`.
- **Kineticle:** [m1nsook/CP2077 Kineticle](https://github.com/m1nsook/CP2077/tree/main/Kineticle) (MIT), which uses the fork on 2.50.
- **Immersive Driving:** ArthurHub (GPL-3.0; facts only, no code), the input hook and fields ([task 4](../tasks/04-xinput-steering-linearity.md)).

All are credited in [credits](../references/credits.md).
