---
type: Task
title: "Task 5: Vehicle telemetry"
description: What vehicle state can be read every tick?
tags: [task, telemetry, vehicle]
status: stable
task_result: partial
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Question

What vehicle state can be read every tick? This feeds the [FFB model](../design/ffb/model.md#inputs).

# Pass

Speed, RPM, gear, linear velocity and angular velocity are logged every tick.

# If it fails

Note which fields need physics internals (tire load, slip) and park them.

# Approach

Discover what's available in Lua first, then port the fields we need into the Rust plugin for the FFB loop. `cet/dryverpunk/telemetry.lua` drew a **dryverpunk telemetry** CET window. For each field it showed the value, the unit and the **age**, which is the number of ticks since the value last changed. A field that updates every tick stayed at age 0 while driving. Since 2026-11-25 the table is gone: the reads feed the CSV and the export telemetry section of the Dryverpunk window (its plots were removed on 2026-12-01).

- **Direct:** the vehicle blackboard (`GetAllBlackboardDefs().Vehicle`: `SpeedValue`, `RPMValue`, `GearValue`), `GetCurrentSpeed()`, `GetLinearVelocity()`, `GetWorldForward()`, `GetAngularVelocity()` (unconfirmed), and the flags `IsSkidding`, `IsOnPavement`, `IsEngineTurnedOn`, `IsPlayerDriver` and `IsPerformingAWheelieOrEndo`. Installed mods (Authentic Shift GUI, Manual Transmission) already use the confirmed calls.
- **Derived:** forward and lateral velocity (`v_x`, `v_y`, right positive), body slip angle, yaw rate (right turn positive, from the heading change), longitudinal and lateral g (from the velocity change), and the per-tick |Δv| for collision jolts.
- **Wheel:** `Dryverpunk_Steer()` from the plugin, so a recording lines up wheel input with the vehicle's response ([task 4](04-xinput-steering-linearity.md)).
- **Plugin state** (added to the CSV 2026-11-30): the wheel's pedals (`pedal throttle`, `pedal brake`, `pedal clutch`, from `Dryverpunk_Pedal`); from `Dryverpunk_Hud`, the gear the plugin writes or sees (`plugin gear`), `manual gearbox`, `stalled`, `rim deg`, `wheel rotation deg`, `steer range deg`, `plugin road wheel deg`, `plugin full lock deg`, `bike`, `autodrive` (the game's autodrive is on, `Dryverpunk_Hud` 24) and `follow rim deg` (the rim angle the servo turns to during autodrive, 25; empty otherwise), the pad handbrake from the wheel's button or the lever (`handbrake held`), the lever's axis (`handbrake lever`) and the paddles held (`paddle up`, `paddle down`); the vibration cue playing (`ffb cue`, `Dryverpunk_Ffb` 28: 0 none, 1 front buzz, 2 rear rumble, 3 wheelspin, 4 thump, 5 stall, 6 limiter, 7 road, 8 shift, 9 engine). Per-car constants: `rpm max`, `rpm idle` (`vehEngineData`, now read in `vehicle_data.lua`) and `gear count`.
- **Tools:**
  - **All blackboard entries** lists every `VehicleDef` entry, found through Codeware reflection.
  - **Dump vehicle methods** writes the vehicle class hierarchy's functions and properties to `vehicle-methods.txt`.
  - **Record CSV** (or **F6**) writes every numeric field once per tick to `telemetry-<time>.csv`. **F7** ran the dump (moved to the [memory scan](../internals/memory-scan.md) on 2026-11-25; the dump is button-only now). The plugin reads F6/F7 while the game has focus and exports press counters (`Dryverpunk_RecordPresses()`, `Dryverpunk_DumpPresses()`) that the CET mod polls, because CET hotkeys can't ship with default keys. There are deliberately no CET hotkeys for these two actions: binding one to the same key fired twice per press, which turned F6 into hold-to-record. Since 2026-11-29 F7 is gone: F6 records the CSV and the memory scan together (the CET mod toggles the CSV, then sets the scan to match with `Dryverpunk_MemscanSet`). Since 2026-12-10 there is no CSV: F6 records a [`.drvp`](../design/drvp-format.md) in the plugin, and these values go to its `cet` stream; the plugin's own values (pedals, HUD, FFB, physics) are in its `frame` and `phys` streams.

  Files go to `<game>/bin/x64/plugins/cyber_engine_tweaks/mods/dryverpunk/`.

- **Export telemetry** (`export_telemetry.lua`; a window until 2026-11-30, now a section of the Dryverpunk debug window, shown with the debug tools on): the values a dashboard or overlay would use, as channels with stable snake_case ids and units. It's a first draft of the [Phase 6](../design/overview.md) packet and is CET-only for now. The channels are:
  - **Drivetrain:** speed in km/h, mph and m/s forward; RPM, plus max and idle RPM and the fraction of max; gear and gear count; reversing; engine on. Max and idle RPM and the gear count are read from the vehicle record's `vehEngineData` (`maxRPM`, `minRPM`, `gears`); these names are unconfirmed.
  - **Inputs:**
    - the throttle and brake the game applies (`acceleration`, `deceleration`)
    - the handbrake
    - the wheel's own pedals, from the plugin's `Dryverpunk_Pedal(0 throttle, 1 brake, 2 clutch)`
    - the steering wheel angle (`wheel steer` × 450°)
    - the road-wheel estimate and full lock
  - **Motion:** lateral and longitudinal g, yaw rate, body slip and wheel slip.
  - **State:** in the air, and collision (`GetCollisionForce()` nonzero; the blackboard `Collision` flag is stuck true on cars).
  - **Damage** (added 2026-11-30 for [task 08.11](08-ffb/08.11-damage.md)): `health`, the vehicle's Health stat pool in percent (`GetStatPoolsSystem():GetStatPoolValue(vehicle:GetEntityID(), gamedataStatPoolType.Health, true)`), and `damage_level`, `VehicleComponent.damageLevel`. Since 2026-12-01 the CSV also has `flat tire index` (`vehicle:GetFlatTireIndex()`; its numbering and its value for no flat tire are what the first recordings are for) and `flat tire mask` (the plugin's flat tire bits, `Dryverpunk_Hud` 26). A `has flat tire` column from CET (`VehicleComponent.HasFlatTire`) never appeared (the call failed from Lua) and was removed. `telemetry.lua` reads them, so the CSV has them too (`health`, `damage level`). Not yet seen in game.

  `gear` is the raw blackboard value: 0 = reverse, -1 = neutral.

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

Second recording, 2026-11-24: 34 s (1,697 ticks), keyboard driving up to 50 m/s and 5th gear, several collisions, a jump. CET `onUpdate` median 19.6 ms. Fields found by the method dump (Codeware reflection on `vehicleCarBaseObject` → `vehicleWheeledBaseObject` → `vehicleBaseObject`, plus `VehicleComponent`):

| Field | Source | Values | What it tracks |
| --- | --- | --- | --- |
| Throttle input | property `acceleration` | 0/1 with the keyboard | Throttle key. Mean `a_long` is +0.83 g when 1, and -0.06 g when 0. It's analog with the wheel's pedals injected (task 4). |
| Brake input | property `deceleration` | 0/1 with the keyboard | Brake/reverse key. Mean `a_long` is -0.69 g when 1, and it also reads 1 while reversing. |
| Reversing | property `isReversing` | 0/1 | Set in gears 0 and -1, and briefly in 1 |
| Burnout | property `burnout` | 0/1 | A standing launch |
| Airborne | `IsInAir()`, property `isOnGround` | bool | Exact complements of each other. Airborne 7.5% of this drive. Useful to drop [aligning torque](08-ffb/08.1-aligning-torque.md) in the air. |
| Steering active | `AreFrontWheelsCentered()` | bool | False while steering: mean \|yaw rate\| is 60 deg/s off-center and 23 deg/s centered. On/off only, not an angle. |
| Wheel slip | `IsSkidding(wheelSlipThreshold: Float)` | bool | The game computes wheel slip internally. Threshold 0.5 was true 71% of the time, at standstill too, so the scale is unknown. The explorer now sweeps 0.02–5.0 each tick and records the highest threshold exceeded as `wheel slip >=`. |
| Collision | `GetCollisionForce()` | Vector4, world | Nonzero on about 3% of ticks, during impacts. Its size follows the per-tick \|Δv\| (3.2 vs 3.3, 5.7 vs 5.6, 8.9 vs 20.7), and its direction gives the hit side in the vehicle frame. A few \|Δv\| spikes with almost no force (a landing at 47 m/s) are probably ground hits, not collisions. |
| Hit time | property `hitTimestamp` | game seconds | Changes once per hit event, so it can trigger a single jolt |
| Mass | `GetTotalMass()` | 1750 kg | Constant for this car |
| Not useful | `IsFlippedOver()`, `IsLeaningOnOneWheel()`, `bumpedRecently`, `bumpTimestamp` | | Stayed 0 |

`VehicleComponent` → `GetVehicleController()` returns a `vehicleController`, which only controls lights (third dump), so it's a dead end for telemetry. `VehicleComponent` also has `SetSteeringLimitAnimFeature(limit: Int32)` and an input `OnAction` listener, which are leads for task 4.

Third recording, 2026-11-24 (two CSVs, 18 s and 25 s): the car parked, with the wheel and pedals in use. The game didn't receive [G923](../using/hardware/g923.md) input yet at the time; [task 4](04-xinput-steering-linearity.md) added injection later.

- `wheel steer` swept the full -1.00 to +1.00, so the plugin sees full lock both ways.
- `acceleration`, `deceleration` and `AreFrontWheelsCentered` didn't move. They reflect the game's own input, not the device, which makes them a check for task 4 injection.
- `wheel slip >=` read the lowest threshold (0.02) the whole time at rest. The slip scale still needs a moving recording.

NativeDB search, 2026-11-24 ([NativeDB vehicle findings](../references/game-api/nativedb.md)): the vehicle blackboard also has `SuspensionTransversalForce`, `SuspensionLongitudinalForce`, `MeanSlipRatio`, `IsHandbraking`, `Collision`, `DeclutchTimer`, `HandlingPenalty`, `IsInWater`, `DamageState` and `BikeTilt`. The explorer now reads them every tick and plots the two suspension forces and the slip ratio. Fourth recording, 2026-11-24 (43 s, wheel driving, up to 21 m/s, CSV `telemetry-20261124-220948.csv`):

- `SuspensionTransversalForce`, `SuspensionLongitudinalForce`, `MeanSlipRatio`, `IsHandbraking`, `DamageState` and `IsInWater` stayed at exactly 0 the whole drive. The game doesn't fill them for this car, so **there's no ready-made lateral force**. Aligning torque stays on the model's estimated slip angle from v_y and yaw rate.
- `Collision` read true the whole drive, so it's stale.
- `HandlingPenalty` (0.004–0.74) and `BikeTilt` (±13.7 on a car) change every tick, but their correlations with speed, steering, yaw, throttle and slip are all weak (|r| ≤ 0.39). They look like assist or stability internals; not used.
- `DeclutchTimer` runs 0–0.4 s around gear changes.
- **`wheel slip >=` is driven-wheel spin.** It's 0 coasting, 0.4–1.0 at part throttle (median throttle 0.5–0.9), and 3–5 at full throttle. It's a longitudinal (wheelspin) signal, usable for a traction-loss or texture effect, not for lateral grip.

The explorer also shows the car's drive-model steering parameters from TweakDB (`maxWheelTurnDeg` and the `turnUpdate*` smoothing).

Notes:

- `wheel steer` works with the current DLL: it read a steady -0.002 with the wheel connected and untouched (second recording).
- Codeware reflection works from CET: the `VehicleDef` blackboard listing and the class dump both ran.

# Native memory migration (2026-12-15)

Live driving telemetry and TweakDB car constants moved out of CET Lua into direct memory reads in the plugin ([#82](https://github.com/adam-huganir/dryverpunk/issues/82); offsets in [Memory layout](../internals/memory-layout.md)):

- **Engine RPM and limits** (`crates/plugin/src/game/engine.rs`): live simulated RPM (`+0x14`), `engineOn` (`+0x60`), `minRPM` (`+0x68`) and `maxRPM` (`+0x6C`) from `[vehicle+0xBD0]`, removing `Dryverpunk_SetRpmRange`.
- **Gear table and live gear** (`crates/plugin/src/game/transmission.rs`): inline `GearData[8]` (`+0x18`), `gearCount` (`+0x198`), `targetGear` (`+0x1C4`), `engagedGear` (`+0x1C8`) and `prevGear` (`+0x1CC`) from `[vehicle+0xBC8]`, removing `cet/dryverpunk/gearbox.lua` and all five `Dryverpunk_SetGear*` natives.
- **Full steering lock** (`crates/plugin/src/game/wheel_phys.rs`): `maxWheelTurnDeg` from `[vehicle+0x2D0]+0xC50` (preserving the car's own lock via `steer_taper::taper_own_max`), removing `Dryverpunk_SetMaxWheelTurn`.
- **Wheel angular velocity and drive flags** (`crates/plugin/src/game/wheel_phys.rs`, `crates/logic/src/car/`): `wheelCount` (`+0x5D0`), `WheelSetup + 0xE0` (`isDrive`) and `WheelRuntime + 0xE4` (`wheelAngularVel`, rad/s), recorded in the `.drvp` `phys` stream and exposed on `Chassis`.

Verified in game on 2.50 (2026-12-16):
- **Car (`telemetry-1797455106.drvp`, `Vehicle.sq024_claire_truck`, 8,662 frames):** zero fallback warnings for engine or transmission; native `frame.rpm` matches `bb RPMValue` at steady state (0.0 RPM median diff, 32.4 RPM overall) and leads on engine start and shifts without blackboard lag; 6-gear table and `800–7100` RPM range populate cleanly; `maxWheelTurnDeg` stays `45.0°` across all 4,204 frames above 25 m/s while speed-taper compensation runs (switching to `50.0°` only when race-finish AI autopilot takes over); `wheelCount = 4`; `wheelAngularVel` is positive forward and negative in reverse with `groundSpeed / angularVel = 0.425 m` matching `tire_radius_m`, and grounded `angularVel * r - groundSpeed` reaches +24.7 m/s on wheelspin and −20.2 m/s under braking.
- **Motorcycle (`telemetry-1797472351.drvp`, `Vehicle.v_sportbike2_arch_jackie_tuned_player`, 6,017 frames):** zero fallback warnings; 6-gear table (`0..40 m/s`) and `900–6450` RPM range logged; `wheelCount = 2` on all frames (`w2`/`w3` zeroed); `w0` `median(groundSpeed / angularVel) = 0.2900` (front `tire_radius_m = 0.29 m`, p10–p90 all `0.2900`), driven rear `w1` `0.3136` forward / `0.3200` reverse (`tire_radius_m = 0.32 m`); `maxWheelTurnDeg = 64.0°` held across all 1,528 frames above 25 m/s (up to 139 km/h) with `steer.linear_lock` on.
- **7-speed car, automatic mode, engine off and autodrive (`telemetry-1797472654.drvp`, `Vehicle.v_sport1_quadra_turbo_r_player`, 11,302 frames):** zero fallback warnings and zero Dryverpunk Lua errors in CET `scripting.log`; 7-gear table logged and gear 7 engaged; automatic-mode consumers (`gear`, `rpm`, `ffb_shift` kick, `.drvp` metadata) and mid-drive manual ↔ auto gear adoption worked cleanly; engine off dropped `frame.rpm` and `ffb_engine` to `0.0000`; autodrive wheel-rim follow worked cleanly. 2.51 checks remain in [In-game checks](../contributing/in-game-checks.md#game-251).

CET still pushes `UI_System` `IsInMenu` (`Dryverpunk_SetInMenu`), overlay state (`Dryverpunk_SetOverlayOpen`), vehicle display name / record ID (`Dryverpunk_SetVehicleInfo`), and `Dryverpunk_SetRefs` (kept as fallback and memory-scan reference until the native reads pass in-game checks on 2.50 and 2.51).
