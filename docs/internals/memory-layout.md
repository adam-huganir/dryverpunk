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

This page is the source of truth for game memory offsets. The code's copy is one module, `plugin/src/game/offsets/`: every offset and the hook's address hash in `mod.rs`, and in `build.rs` each known game build with its exe version and what differs on it. The code and the task pages point here; test narratives stay in their task pages and in [Memory scan](memory-scan.md).

- **Game:** the tables were found on Cyberpunk 2077 **2.50**, exe 3.0.88.46235. Offsets can change between patches; [Game builds](#game-builds) says what holds on each build.
- **Paths** are written the way the poke box takes them: `[vehicle+0x2D0]+0xC50` is `0x2d0 0xc50` (each offset but the last read as a pointer). `vehicle` is the player car's `vehicle::BaseObject` (`player_vehicle::player_vehicle_ptr`).
- **Status:**
  - **Confirmed**: checked in game on 2.50, with the date and how.
  - **Fork**: from the [SDK fork](#sources), not yet checked on 2.50.
  - **Wrong on 2.50**: the fork's offset doesn't hold.
- **When adding:** put the offset in the right table with its status and source and the constant in `plugin/src/game/offsets/`, log it in [the log](../log.md), and credit an outside source in [credits](../references/credits.md).

# Game builds

The plugin knows each game build by its exe's numeric file version and picks the running one at load (`plugin/src/game/offsets/build.rs`). The game's string FileVersion is something else (`3.0.5832351` on 2.51), so it isn't used. The offsets on this page hold on every known build; what differs between builds, so far the [steering taper](#steering-speed-taper-code)'s code addresses, is per build in `build.rs`.

On an exe that matches no known build the plugin logs an error and shows it in the status box, doesn't install the input hook (RED4ext ends the game when an address hash is missing from its library) and tracks no vehicle, so nothing reads or writes the car's memory. Settings, devices and the HUD still load.

| Build | Exe | Status |
| --- | --- | --- |
| 2.50 | 3.0.88.46235 | Every row's status below is for 2.50 |
| 2.51 | 3.0.88.65183 (Steam build 27201887) | Since 2026-12-14; **no field offset checked in game on 2.51 yet**. Read from the exe: the input hook's hash `501486464` and `Transmission::ChangeGear`'s hash `2988707990` (RVA `0x26B8970`, same `+0x1C8` engaged-gear check) are in 2.51's address library, and the hooked input function uses the same vehicle fields as on 2.50 (`+0x284`…`+0x2A9`, `+0x558`…`+0x5D8`, `+0x6C5`); the steering taper's code was found again ([#76](https://github.com/adam-huganir/dryverpunk/pull/76)), its data offsets unchanged. The decompiled scripts (flibdev's fork of the script dump, commit `ffb0f959`) change no vehicle or driving script from 2.50: the patch touches menus, HDR, weapons and equipment, and the only enum change is a new `gamedataStatType` entry, which Dryverpunk doesn't use |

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

| `+0xBC8` | ptr | Transmission state, [below](#transmission) | Confirmed 2026-11-26: tracks the gear in every memory scan with gear changes (2026-11-25 and 26) | Our scan | `transmission.rs`, `player_vehicle.rs` |
| `+0xBD0` | ptr | Engine state, [below](#engine) | Ghidra 2.50 & 2.51 (back-pointer validated at runtime, pending in-game check) | #69, Ghidra | `engine.rs` |
| `+0x5F8` | ptr | An object holding the transmission state at its `+0x1E0` (`+0x3A4` = the target gear), on some loads only: after a reload in the same session it pointed at unrelated static data (`memscan-1795743211`), so the gearbox wrote nothing. **Don't use**; it was the gearbox's path until 2026-11-26 | Seen | Our scan | — |
| `+0x8`, `+0xD20` | ptr | Objects holding another copy of the wheeled physics (at `+0x1980` and `+0x1990`) | Seen 2026-11-26 (find) | Our scan | — |

Hook: `vehicle::BaseObject::UpdateVehicleCameraInput`, address hash `501486464`, `void (vehicle::BaseObject*)`. Fills the input fields above each tick; direct mode writes them after it (`input_hook.rs`). Source: Immersive Driving.

# Transmission

At `[vehicle+0xBC8]`. Offsets below are from there; they were found through `[vehicle+0x5F8]`, `0x1E0` higher (`+0x3A4` there is `+0x1C4` here). `transmission.rs` snapshots `+0x00`..`+0x1D0` each tick (`read_state`) after checking `[trans+0x00] == vehicle`, `gears[0].isReverse == 1`, gear count `2..=8`, and plausible speed/RPM/torque ranges (Ghidra 2.50 & 2.51, pending in-game confirmation).

| Offset | Type | Meaning | Status | Source |
| --- | --- | --- | --- | --- |
| `+0x00` | ptr | Back-pointer to `vehicle::BaseObject` | Ghidra 2.50 & 2.51 (checked at runtime) | Ghidra |
| `+0x18` | `GearData[8]` | Inline gear table (`0x30` bytes each, index `0` = R, `1..gearCount-1` forward: `+0x00` `minSpeed`, `+0x04` `maxSpeed`, `+0x08` `minEngineRPM`, `+0x0C` `maxEngineRPM`, `+0x10` `torqueMultiplier`, derived wheel RPM / slope / intercept, `+0x2C` `isReverse`) | Ghidra 2.50 & 2.51 (`read_state`, pending in-game check) | Ghidra |
| `+0x198` | i32 | Gear count (including reverse at index `0`) | Ghidra 2.50 & 2.51 (`read_state`, pending in-game check) | Ghidra |
| `+0x1A0` | f32 | Driven tire radius (m), cached from the first driven wheel setup | Ghidra 2.50 | Ghidra |
| `+0x1AC` | f32 | Shift timer: −FLT_MAX idle, counts down from `gearChangeTime` during a shift | Confirmed (scan, Ghidra 2.50) | Our scan, Ghidra |
| `+0x1B0` | f32 | `gearChangeTime` (TweakDB) | Confirmed (Ghidra 2.50) | Ghidra |
| `+0x1B4` | f32 | Gear-change cooldown timer (checked `< 0` in `ChangeGear`, reloaded from `+0x1B8`) | Confirmed (Ghidra 2.50) | Ghidra |
| `+0x1BC` | f32 | Reverse-direction delay timer (reloaded from `+0x1C0`) | Confirmed (Ghidra 2.50) | Ghidra |
| `+0x1C4` | i32 | Target gear: −1 N, 0 R, 1..`gearCount-1` | Confirmed (write tests 1–4; 2.51 verified in exe) | Our scan |
| `+0x1C8` | i32 | Engaged gear, the one that drives; −1 during a shift or in neutral | Confirmed (write tests 2–4; 2.51 verified in exe) | Our scan |
| `+0x1CC` | i32 | Previous gear | Confirmed (scan; 2.51 verified in exe) | Our scan |
| `+0x1D0` | f32 | RPM after a shift; read only while clutch is open during a shift (`Engine::LerpPostShiftRpm`) | Confirmed (test 3, Ghidra 2.50) | Our scan, Ghidra |

Hook: `Transmission::ChangeGear`, address hash `2988707990` (2.50 RVA `0x81DB9C`, 2.51 RVA `0x26B8970`), `bool (Transmission*, int requestedGear, bool instant, bool force)`. Sole reader of the global `Vehicle/BlockChangeGear` option (`0x143917138` on 2.50). `gear_hook.rs` detours it and returns `false` only when `trans` matches the player's driven vehicle's `[vehicle+0xBC8]` while the manual gearbox is actively writing gears, leaving NPC vehicles and passenger scenes untouched.

**Don't write:** the target gear `+0x1C4` = −1 while moving **crashes the game** (it indexes the gear table). Exception: the gearbox's standstill hold writes −1 near a stop (started under 0.3 m/s with the gear out and the brake or handbrake on, ended by 1 m/s, the engaged gear set to −1 first), which is the state the game itself leaves a stopped car in; no crash so far. Neutral is engaged `+0x1C8` = −1 with a real target gear. Details in [Memory scan](memory-scan.md#transmission-state-2026-11-25) and [task 9](../tasks/09-manual-gearbox.md).

# Engine

At `[vehicle+0xBD0]`. Found via static analysis in Ghidra on 2.50 (see [#78](https://github.com/adam-huganir/dryverpunk/issues/78) and [#82](https://github.com/adam-huganir/dryverpunk/issues/82)) and verified present on 2.51; pending in-game confirmation. `engine.rs` checks `[engine+0x00] == vehicle` and value ranges before trusting any read.

| Offset | Type | Meaning | Status | Source |
| --- | --- | --- | --- | --- |
| `+0x00` | ptr | Back-pointer to `vehicle::BaseObject` | Ghidra 2.50 & 2.51 | Ghidra |
| `+0x14` | f32 | Live simulated engine RPM (unsmoothed physics tick) | Ghidra 2.50 & 2.51 | Ghidra |
| `+0x18` | f32 | Display RPM (`SmoothDamp`'d, with redline jitter and `forceReverseRPMToMin`) | Ghidra 2.50 | Ghidra |
| `+0x34` | f32 | Clutch share, 0 open to 1 closed (`Engine::UpdateClutchAndTorque`, [#78](https://github.com/adam-huganir/dryverpunk/issues/78)) | Ghidra 2.50 & 2.51 | #69, Ghidra |
| `+0x38` | u8 | Clutch state: 0 engaged, 1 disengaging, 2 open, 3 engaging | Ghidra 2.50 | Ghidra |
| `+0x60` | u8 | Engine running flag (`0` off, `1` on) | Ghidra 2.50 & 2.51 | Ghidra |
| `+0x68` | f32 | `minRPM` (idle, from TweakDB `vehEngineData`) | Ghidra 2.50 & 2.51 | Ghidra |
| `+0x6C` | f32 | `maxRPM` (redline, from TweakDB `vehEngineData`) | Ghidra 2.50 & 2.51 | Ghidra |

# Wheeled physics

`vehicle::WheeledPhysics` at `[vehicle+0x2D0]`.

| Offset | Type | Meaning | Status | Source |
| --- | --- | --- | --- | --- |
| `+0xC50` | f32 | `maxWheelTurnDeg`, equals the TweakDB value; `wheel_phys::max_wheel_turn` reads the car's own lock (before `steer_taper` compensation) and validates against the rigid-body back-pointer and `5..=120°` | Confirmed 2026-11-26 (find: 45, then the two turn rates) | Fork (`+0xC10` there) |
| `+0xC54`, `+0xC58` | f32 | `wheelTurnMaxAddPerSecond`, `wheelTurnMaxSubPerSecond` | Confirmed 2026-11-26 (2000 each, our override) | Fork, +0x40 |
| `+0xC68` | f32 | Likely `turnUpdateMaxSpeedThreshold`, then the mid-speed turn change and turn multipliers (`+0xC6C`, `+0xC70`) | Fits (45, 1.58, 1 with our override) | Fork, +0x40 |
| `+0xC10` | — | `maxWheelTurnDeg` in the fork | **Wrong on 2.50** (reads 0.03) | Fork |
| Others from `+0xC10` | f32 | The fork's drive model parameters (turn update, braking friction, weight transfer, slip curve scales) | Fork; probably +0x40 like the ones above | Fork |
| `+0xF4` | f32 | Commanded steering angle (deg), ±`maxWheelTurnDeg` | Confirmed 2026-11-26 (scan: corr 0.98 with the wheel) | Our scan |
| `+0xF8` | f32 | Steering input, −1..1 | Confirmed 2026-11-26 (scan) | Our scan |
| `+0xE38`, `+0xE3C` | f32 | Inner and outer front wheel angle (deg; ±54.4 and ±37.9 on the user's car at 45° lock) | Confirmed 2026-11-26 (scan) | Our scan |
| `+0xE40`, `+0xE44` | f32 | Commanded angle and input again | Confirmed 2026-11-26 (scan) | Our scan |
| `+0x5D0` | u32 | Active wheel count (`4` cars, `2` motorcycles; `WheeledPhysics::GetDrivenWheelRpm`) | Ghidra 2.50 (pending in-game check) | Ghidra |
| `+0x5E0 + i·0x190` | struct | Wheel `i` runtime data, [below](#wheel-runtime-data). The fork has `0x188` per wheel | Confirmed 2026-11-26: each block's rigid body pointer found at `0x620`, `0x7B0`, `0x940`, `0xAD0` | Fork, our scan |

# Wheel runtime data

`physicsVehiclePhysicsInsert2` in the fork. On 2.50 each block is `0x190` bytes (fork `0x188`), starting at `[vehicle+0x2D0]+0x5E0`. Up to the surface (`+0xA0`) the fork's offsets hold; from somewhere between `+0xA8` and `+0xE8` on, fields sit **8 bytes later** than the fork's. Offsets below are inside the block, on 2.50. Wheels: **w0 front left, w1 front right, w2 rear right, w3 rear left** (fronts from the steering angles; rears from the wheel positions: w0 to w3 is the wheelbase, w0 to w2 the diagonal).

Checked against four recordings (2026-11-26) and three cars: `memscan-1795714431` (steering lock to lock, slow driving), `telemetry-20261126-124021.csv` (car 1, 1,750 kg, 47 s: up to 40 m/s, reverse, a jump, wheelspin, full braking) and `telemetry-20261126-124722.csv` (car 2, 960 kg, 102 s: full lock, full braking, wheelspin, two jumps) and `telemetry-20261126-130038.csv` (car 3, the Delamain, 1,930 kg, 46 s on a fresh character: braking and rough surfaces). CSV column names in brackets.

| Offset (2.50) | Fork | Type | Meaning | Status |
| --- | --- | --- | --- | --- |
| `+0x00` | `+0x00` | Vector3 | Wheel world position; goes to infinity while the wheel is in the air | **Confirmed** (memory scans, two cars: wheelbase 3.20 m on car 1 and 3.37 m on car 3, track 1.80–1.84 m, steady; the heading they give matches the body's yaw rate) |
| `+0x40` | `+0x40` | ptr | The rigid body (`[vehicle+0x2D8]`) | **Confirmed** |
| `+0xA0` | `+0xA0` | CName | **Surface** (`physMaterial`; CSV `surface`, as text). Names seen: `asphalt.physmat`, `concrete.physmat`, `dirt.physmat`, `grass.physmat`, `metal.physmat`, `metal_catwalk.physmat`, `metal_painted.physmat`, `metal_techpiercable.physmat`, `sand.physmat`, `cardboard.physmat`, `fabrics.physmat`, `plastic.physmat`, `stone.physmat`, `metal_car.physmat`, `vehicle_chassis.physmat`, `character_flesh.physmat`, `mud.physmat`, `tiles.physmat`, `trash.physmat`, `trash_bag.physmat`, `paper.physmat`, `plaster.physmat`, `plastic_electronics.physmat`, `metal_hollow.physmat`, `metal_heavypiercable.physmat`, `metal_transparent.physmat`, and `default_material.physmat` (a third to a half of a drive, including roads driven at 27 m/s) | **Confirmed** 2026-11-26 (names resolve through the engine's name pool) |
| `+0xBC` | `+0xB4` | f32 | Fork: related to in air (`uBC`) | **Always 0**, including in the air |
| `+0xE4` | | f32 | **Wheel angular velocity** (rad/s; `angularVel`), averaged across driven wheels in `WheeledPhysics::GetDrivenWheelRpm` ([#82](https://github.com/adam-huganir/dryverpunk/issues/82)) | Ghidra 2.50 (recorded in `phys` stream, pending in-game check) |
| `+0xE8` | | f32 | Brake torque? (`brakeTorque?`): proportional to the brake pedal, per car and axle (car 1 about 7,000 × pedal on all four; car 2 about 2,000 front, 2,300 rear). Off the brake it holds a smaller value on some wheels (car 1 about 1,500 on all four; car 2 1,370 rear, 40 front), likely engine braking on driven wheels | Fits, two cars |
| `+0xEC`, `+0xF0` | | f32 | Drive torque? (`driveTorque?`; the two are equal): rises with throttle, up to 7,800 at full throttle | Fits |
| `+0xF4` | | f32 | Ground speed at the contact patch **along the wheel** (`groundSpeed?`): within 0.04 m/s of the car's `v_x`, corr 0.93–0.98; it doesn't rise in wheelspin, so it isn't the wheel's spin. Occasional spikes over 100. Used for the front tire slip angle ([08.1](../tasks/08-ffb/08.1-aligning-torque.md#version-4-grip-from-the-tires)) | Fits; used |
| `+0xF8` | | f32 | Ground speed at the contact patch **across the wheel** (`groundSpeedAcross?`): the tire's slip angle is atan(across / along). Read this way in Hardwired ([Credits](../references/credits.md)), where it drives the steering's lightness at the limit. Its sign convention isn't established, so only the size is used. A wheel off the ground holds stale values | Fits (Hardwired); used |
| `+0xFC` | | f32 | **Vertical load (N)** (`load`): stopped, the four sum to m·g (car 2: 9,418 N exactly at 960 kg); 0 in the air; shifts forward under braking (car 1 front +25%, rear −4%). Each wheel reads its share of the static weight while its contact is 1, so the sum doesn't rise on landings, even at 45 m/s; the impact shows in the damper force instead. Downforce raises the sum at speed, to 1.40 m·g at most seen, and one wheel to 0.395 m·g ([wheel load range](../tasks/10-wheel-physics.md#wheel-load-range)) | **Confirmed**, three cars |
| `+0x100` | `+0xF8` (`turnAngle`) | f32 | **Ground contact**, a fraction 0..1 (`contact`): 1 or 0 on smooth ground, but 0.7–0.99 on rough dirt and stone, even parked (`telemetry-20261126-201924.csv`; the plugin counts above 0 as on the ground, and until 2026-11-26 dropped the whole chassis read when it wasn't exactly 0 or 1; the layout check is now on the wheel loads, which sum past m·g only from downforce: 1.40 m·g at most on a car, 1.04 m·g on the Arch motorcycle); `+0x168` and `+0x16C` are copies. Per wheel: on rough ground single wheels lift for 0.1–0.4 s while the car's `IsInAir` stays false (car 3: 21 such lifts, and two diagonal wheels off for 1.6 s while crossed up on an obstacle) | **Confirmed**, three cars |
| `+0x104` | `+0xFC` | f32 | **Steering angle** (deg, left positive; inner wheel turns more: 54.4/37.9 on car 1, 62.4/34.1 on car 2, both at 45° lock) | **Confirmed**, two cars, same wheel order |
| `+0x108` | `+0x100` | f32 | Wheel rotation angle (0–360°); by differencing gives a tire radius of 0.36–0.38 m on car 1 and 0.21–0.25 m on car 2 | Fits; too coarse for wheel speed at the CSV rate |
| `+0x118` | | f32 | Slip? (`slip?`): 0 when rolling, up to 9 in wheelspin. Under full braking it stays within ±0.1 on cars 1 and 2, but car 3's fronts reach 0.3–0.94 (rears 0.05–0.13) while `IsSkidding` reads 0.2–0.5. Negative (−1.1 to −1.8, all four) in one bumpy stretch of medium braking with a downshift. The unit and the sign aren't understood: at 0.89 the front wheels still turned at about 87% of road speed | Fits, scale and sign open |
| `+0x11C` | `+0x114` | f32 | Visual displacement (0.36–0.57) | Fits |
| `+0x120` | `+0x118` | f32 | Logical spring compression (0–0.62); fronts compress under braking | Fits |
| `+0x124` | `+0x11C` | f32 | Swaybar displacement (mirrored between left and right) | Fits well |
| `+0x128` | `+0x120` | f32 | Damped spring force (−13,000 to 40,000; −44,000 to 52,000 across four drives). Not load (correlation 0.2–0.4 with `+0xFC`) but spring compression (0.7–0.85); its fast part is about 2.5 times larger on concrete and dirt than on asphalt. Drives the road texture ([08.5](../tasks/08-ffb/08.5-road-suspension.md)) | Fits; used |
| `+0x134` | `+0x12C` | f32 | **Time in the air** (s; `airTime`), per wheel: 0 on the ground, counts up off it; car 2's jumps of 0.70 and 0.48 s read 0.75 and 0.52 | **Confirmed**, three cars |
| `+0x170`, `+0x180` | | f32 | 0.1 and 0.025 on both cars | Constant |
| `+0x18C` | | f32 | Recorded in the CSV as `u18C`; not yet looked at | Unknown |
| `+0x178`, `+0x17C` | | f32 | Equal pair, scales with the tire (0.37–0.45 on car 1, about 0.27 on car 2); slightly larger than the radius from rotation | Tire size related |
| `+0x164` | | f32 | 56–65 grounded (39–73 on the Caliburn in Dogtown, `telemetry-20261129-205829.csv`), inf in the air | Unknown |

**Braking slip depends on the car** (and maybe the surface, which isn't read yet): cars 1 and 2 keep slip within ±0.1 under full braking, but the Delamain's front wheels slip (0.3–0.94) on a straight full stop from 18 m/s, and `IsSkidding` registers it. No car showed a wheel fully stopped. So braking slip is readable per wheel on cars that have it, and a lock-up cue (task [08.7](../tasks/08-ffb/08.7-slip-effects.md)) can use `slip?` there; on cars that don't slip, it would have to be synthesized.

# Wheel setup

`vehicle::Wheel` in the fork (`physicsVehiclePhysicsInsert1`, `0x130` bytes), the engine's copy of the car's TweakDB wheel presets: four structs inside the wheeled physics, at `[vehicle+0x2D0]+0x110 + i·0x130` (`0x110`, `0x240`, `0x370`, `0x4A0`). Structs 0 and 1 hold the front preset and 2 and 3 the back preset (left and right within each pair not yet known). Found 2026-11-26 with poke set 5 (`findset` of the Delamain's TweakDB values): every value of both driving presets matched in its struct.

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
| `+0xE0` | `isDrive` (u8, `1` driven / `0` non-driven; `WheeledPhysics::GetDrivenWheelRpm`) | — | Ghidra 2.50 (pending in-game check) |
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

# Steering speed taper (code)

Linear steering (`plugin/src/game/steer_taper.rs`, setting `steer.linear_lock`) calls the game's curve value function and reads the curve key table, so it needs code addresses (RVAs), not only data offsets. They are kept per game build in `plugin/src/game/build.rs`, which holds everything that differs between builds and picks the running one by the exe's numeric file version. Steering checks that build's instruction bytes at each address first and does nothing if they don't match, or if the exe is no known build.

| | 2.50 (exe 3.0.88.46235) | 2.51 (exe 3.0.88.65183) |
| --- | --- | --- |
| Turn update (start, from the exe's function table) | `0x61F538` | `0x26C6405` |
| Curve value function, `(entry, x: f32) -> f32` | `0x62008C` | `0xE17710` |
| Curve key table (the speed curve `c0` first) | `0x3D0FDD0`, addressed by the wrapper at `0x61FB14` | `0x4D70C48`, addressed in the turn update at `0x26C6534` (the wrapper is inlined) |
| Curves getter (`[vehicle+0x2E0]`) | `0x6E3954` | `0x2623040` |

- **Data offsets are the same on both:** vehicle `+0x2E0` and `+0x5F0`, state `+0xCC`, wheeled physics `+0x60`, `+0x108`, `+0xC5C` and `+0xC50`, curve set entries `+0x40`, count `+0x4C`, `0x40` bytes each.
- **Status:** 2.50 confirmed in game. 2.51 read from the exe (2026-12-14) and **not run in game yet**.

# Motorcycles

Checked 2026-11-27 on the Arch (`Vehicle.cs_savable_arch`, 380 kg), direct mode, gearbox off: `telemetry-20261127-164155.csv` (79 s, up to 34 m/s, gears 1–6, jumps, collisions) and memory scan `memscan-1795815758` (35 s, 1st to 6th and a stop). Most of the car layout holds:

| Path | On a bike | Status |
| --- | --- | --- |
| `+0x264`…`+0x278` | Same driving inputs (accelerate 0..1, decelerate 0..0.43, TurnX −0.78..0.49) | **Confirmed** (scan) |
| `[+0xBC8]+0x1C4`, `+0x1C8`, `+0x1CC` | Same transmission: target, engaged and previous gear follow the blackboard gear (−1, 1–6); target and engaged −1 at a standstill, as on a car | **Confirmed** (scan) |
| `[+0x2D0]+0xC50` | `maxWheelTurnDeg` reads 64 | Fits |
| `[+0x2D0]+0xF4` | Commanded steering angle (equals w0's) | **Confirmed** (CSV) |
| `[+0x2D0]+0xF8`, `+0xE38`…`+0xE44` | Not the car's fields: 0, constant 0.08, ±12, 0, 0 | Car only |
| Wheel blocks | **w0 front** (steers, ±37°, corr −0.96 with the wheel), **w1 rear** (steer 0); w2 and w3 read all zeros, positions included, which is how `wheel_phys.rs` tells a bike (`Chassis::two_wheels`); it must agree with the `vehicleBikeBaseObject` class check, or the chassis read is skipped that tick. Contact up to 1.5 is accepted on two wheels only (cars 0..1). Wheelbase from the positions 1.70 m (`wheel_phys.rs` accepts 1.0–6.0 m on two wheels, 1.5–6.0 m on four). Load sums to at most 1.04 m·g | **Confirmed** (CSV, scan) |
| Wheel `+0x100` contact | Up to **1.13** on a bike (cars never passed 1), on 7% of ticks; the chassis check (`plausible`) allows up to 1.5 since 2026-11-27 (it dropped those ticks at 0..1) | **Confirmed** (CSV) |
| `[+0x2D8]` rigid body | Back-pointer, mass (380), velocity and yaw rate as on a car | **Confirmed** (CSV) |

The blackboard has `BikeTilt` (degrees, −72 to 87 in this ride). No crash in this ride; the one bike crash (2026-11-27 16:35) was an access violation in the game's render code with no Dryverpunk code on the stack, gearbox off.

# Sources

- **Our scan:** [Memory scan](memory-scan.md) recordings and pokes.
- **Fork:** jackhumbert's [RED4ext SDK fork](https://github.com/jackhumbert/RED4ext.SDK) (Let There Be Flight, MIT), commit `21efd42`: `vehicleBaseObject.hpp`, `vehiclePhysics.hpp`, `vehiclePhysicsData.hpp`, `vehiclePhysicsInsert1/2.hpp`.
- **Kineticle:** [m1nsook/CP2077 Kineticle](https://github.com/m1nsook/CP2077/tree/main/Kineticle) (MIT), which uses the fork on 2.50.
- **Immersive Driving:** ArthurHub (GPL-3.0; facts only, no code), the input hook and fields ([task 4](../tasks/04-xinput-steering-linearity.md)).

All are credited in [credits](../references/credits.md).
