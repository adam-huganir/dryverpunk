---
type: Reference
title: NativeDB vehicle findings
description: Vehicle types in the game's RTTI (NativeDB, game 2.50) that matter for steering, telemetry and FFB, with what each could be used for.
resource: https://nativedb.red4ext.com/
tags: [references, rtti, telemetry, steering, tweakdb]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
sources:
  - id: ndb
    resource: https://nativedb.red4ext.com/assets/reddump/classes.json
    title: NativeDB classes dump (v2.5)
---

# How this was searched

[NativeDB](https://nativedb.red4ext.com/) is a browsable dump of the game's RTTI. Its raw data is public: `assets/reddump/classes.json` lists 16,141 classes. In each entry `b` is the class name and `a` the parent; `e` holds the properties (`a` type, `b` name, `d` offset) and `f` the functions. It was searched on 2026-11-24 for wheel, steering, slip, suspension, physics and input names on vehicle classes.[^ndb] Most "wheel" hits are UI radial menus (`RadialWheelController`, `VehicleInsideWheelEvents`, the quick wheel and so on) and don't matter here.

# Vehicle blackboard (`VehicleDef`)

Read with `vehicle:GetBlackboard()` and `GetAllBlackboardDefs().Vehicle`, as in [task 5](../../tasks/05-vehicle-telemetry.md). Entries beyond the speed, RPM and gear values already in use:

| Entry | Type | Why it matters |
| --- | --- | --- |
| `SuspensionTransversalForce` | Float | Lateral suspension/tire force. Reads 0 on cars (measured), so it can't be used for [aligning torque](../../tasks/08-ffb/08.1-aligning-torque.md). |
| `SuspensionLongitudinalForce` | Float | Longitudinal force: braking and traction load |
| `MeanSlipRatio` | Float | The game's own wheel slip ratio, for traction loss and the texture layer |
| `IsHandbraking` | Int32 | Handbrake state |
| `Collision` | Bool | Collision flag |
| `DeclutchTimer` | Float | Gearbox declutch timing, relevant to the H-shifter phase |
| `HandlingPenalty` | Float | Handling penalty (damage or effects) |
| `IsInWater`, `DamageState`, `BikeTilt` | Bool, Int32, Float | Context |

Measured on a car in game 2.50 ([task 5](../../tasks/05-vehicle-telemetry.md), 2026-11-24): `SuspensionTransversalForce`, `SuspensionLongitudinalForce`, `MeanSlipRatio`, `IsHandbraking`, `DamageState` and `IsInWater` stayed at 0. `Collision` stayed true. Only `DeclutchTimer`, `HandlingPenalty` and `BikeTilt` changed. These entries exist, but the game doesn't keep them updated for cars; they may serve bikes, other vehicle types or UI.

# Vehicle damage

Searched 2026-11-30 for health, damage, destruction and tire names on vehicle classes, for [task 08.11](../../tasks/08-ffb/08.11-damage.md). None of these has been read in game yet.

| Source | What it holds | Notes |
| --- | --- | --- |
| Health stat pool: `GameInstance.GetStatPoolsSystem():GetStatPoolValue(vehicle:GetEntityID(), gamedataStatPoolType.Health, true)` | Vehicle health; with `perc` true, likely 0–100 | Most likely source of an overall damage level. Vehicles have a Health pool: `VehicleComponent` holds a `healthStatPoolListener` (`VehicleHealthStatPoolListener.OnStatPoolValueChanged(oldValue, newValue, percToPoints)`) and `ReactToHPChange(destruction)`. `gameStatPoolsSystem.GetStatPoolMaxPointValue` gives the max. |
| `VehicleComponent.damageLevel` (Int32, +0x30), `healthDecayThreshold` (Float, +0x44) | Damage stage, set by `EvaluateDamageLevel(destruction)` | Probably the stage behind the smoke and fire effects (`UpdateDamageEngineEffects`). Reach it with `vehicle:GetVehicleComponent()`. Coarse steps rather than a smooth value. |
| `vehiclePersistentDataPS.destruction` (`vehicleDestructionPSData`, +0x100) | `gridValues: [Float; 30]` (two layers of 15 cells: the deformation grid), `brokenGlass`, `brokenLights` (bitmasks), `flatTire` (Uint8), `windshieldShattered`, `detachedParts` | Per-area body damage. The grid has a side: the audio side (`audioVehicleDestructionGridLayer`) names cells `frontLeft`, `frontRight`, `centerForwardLeft`… `backRight`, so a pull to the damaged side could come from here. No script getter for the component found; the plugin could read it from memory. |
| `vehicleWheeledBaseObject.GetFlatTireIndex()` (Int32), `VehicleComponent.HasFlatTire(gi, vehicleID)` (static, Bool; checked against the scripts 2026-12-01: it is on `VehicleComponent`, and `WheeledObject`, the script name of `vehicleWheeledBaseObject`, has no such method) | Which tire is flat | A flat tire also changes handling: TweakDB `vehicleFlatTireSimParams` has `LateralFrictionDecimation`, `LongitudinalFrictionDecimation`, `RotationResistanceTorque` and `BlowOutImpulse`. |
| `vehicleBaseObject.IsDestroyed()`, `VehicleComponentPS.GetIsDestroyed()` | Wrecked (Bool) | End state only. |
| Events: `vehicleGridDestructionEvent` (`state`, `rawChange`, `desiredChange` as `[Float; 16]`, `damageMultiplier`, `impactPoint`), `gameeventsVehicleDestructionEvent` (`hitPosition`, `hitDirection`), `vehicleVehicleTirePuncturedEvent` | Per-hit changes | Need a script hook to catch; the polled values above are simpler. |
| `vehicleUnlockedVehicle.health` (Float, +0x10, persistent) | Stored health of an owned car | Garage data; may only update on save or despawn. |
| TweakDB `vehicleDestruction` (`DamageThreshold`, `DamageExponent`, `VelocityValueMinDamage`, `VelocityValueMaxDamage`) | How collisions turn into damage | Context only. |

# Steering pipeline (TweakDB `vehicleDriveModelData`)

Each vehicle record's `.vehDriveModelData` points to a drive model whose flats describe how the game turns steering input into a road-wheel angle. This is the smoothing and speed-dependent limit that [task 4](../../tasks/04-xinput-steering-linearity.md) tests for:

| Flat(s) | Likely role |
| --- | --- |
| `maxWheelTurnDeg` | Road-wheel steering lock. It sets `steer_ratio` in the [FFB model](../../design/ffb/model.md) and the angle match for [task 7](../../tasks/07-ingame-wheel-lock-to-lock.md). |
| `turnUpdateInputFastChangeSpeed`, `turnUpdateInputSlowChangeSpeed`, `turnUpdateInputDiffForFastChange`, `turnUpdateInputDiffForSlowChange`, `turnUpdateInputDiffProgressionPow` | Rate-limits steering input: fast vs slow change depending on how far the input moved |
| `turnUpdateBaseSpeedThreshold`, `turnUpdateMidSpeedThreshold`, `turnUpdateMaxSpeedThreshold`, `turnUpdateMid/MaxSpeedTurnMul`, `turnUpdateMid/MaxSpeedTurnChangeMul` | Speed-dependent steering lock and rate |
| `wheelTurnMaxAddPerSecond`, `wheelTurnMaxSubPerSecond` | Road-wheel slew rate |
| `useAlternativeTurnUpdate`, `perfectSteeringFactor` | Alternative steering update, steering assist |
| `slipAngleCurveScale`, `slipRatioCurveScale`, `slipAngleMinSpeedThreshold`, `slipRatioMinSpeedThreshold` | Tire curves |
| `total_mass`, `chassis_mass`, `center_of_mass_offset`, `momentOfInertia`, `side/forwardWeightTransferFactor` | Body parameters for the FFB model |

Because these are TweakDB values, they can be changed per car: TweakXL `.yaml` tweaks, or CET `TweakDB:SetFlat`. [Task 4](../../tasks/04-xinput-steering-linearity.md) confirmed the input rates, slew and speed multipliers smooth and limit steering, and sets pass-through values for every car from CET `onInit` (`startup_tweaks.lua`), together with Option B. The game reads these flats when a car spawns, so a write while playing only affects cars spawned later. Don't call `TweakDB:SetFlat` inside `pcall`; it fails there. The explorer shows the current values under **Drive model steering (TweakDB)** and adds them to the method dump.

Related records: `vehicleWheelDimensionsPreset` (`rimRadius`, `tireRadius`, `tireWidth`, `wheelOffset`) and `vehicleWheelDrivingPreset` (spring and damper rates, `tireFrictionCoef`, `frictionMulLateral`/`Longitudinal`, `maxBrakingTorque`, swaybar).

# Per-wheel state

- `vehiclePersistentDataPS.wheelRuntimeData: array<vehicleWheelRuntimePSData>`. Each entry has `previousDampedSpringForce`, `previousLogicalSpringCompression`, `previousSwaybarDisplacement`, `previousTouchedMaterial` (CName) and `previousVisualDisplacement`. Per-wheel spring force would be tire load, and the touched material is the road surface. But this is persistent (save/restore) state, and the "previous" names suggest it isn't updated every tick. Untested.
- `VehicleWheelPressureEvent { contactPoint: Vector3, impulse: Vector3 }`: an event carrying a wheel's contact impulse.
- `animAnimFeature_VehiclePassenger { longitudinalForce, transversalForce }`: the forces the game sends to passenger animation.

# Vehicle lights

Found 2026-11-30 in NativeDB (`classes.json`, `enums.json`), the CET vehicle method dump (`vehicle-methods.txt`, Dump vehicle methods in the Dryverpunk debug window) and the game's input files. Nothing here is tested in game yet.

- **Player control today:** the input action `CycleLights` (mapping `Vehicle_CycleLights`: keyboard V, pad D-pad left) in the vehicle contexts of `r6/config/inputContexts.xml`, with a 0.25 s hold rule. D-pad left is also `Vehicle_Siren`. The wheel's D-pad reaches it through the pad pass-through ([Input mappings](../../using/input-mappings.md)).
- **Head light mode:** enum `vehicleELightMode` (Off 0, On 1, HighBeams 2). `vehicleControllerPS` holds it (`lightMode`, offset 504) with `GetHeadLightMode()`, `SetHeadLightMode(lightMode)` and `CycleHeadLightMode(opt isPlayer)`, likely what the button ends in. The `VehicleDef` blackboard also has `HeadLightMode` (Int32). Scripts reach it with `VehicleComponent.GetVehicleControllerPS()`; the component is on the vehicle.
- **Events:** `VehicleComponent.OnVehicleCycleHeadLightsEvent(VehicleCycleLightsEvent)` handles the cycle; `vehicleChangeHeadLightModeEvent` also exists (no fields). Queuing a `VehicleCycleLightsEvent` on the vehicle should do what the button does. Whether setting the mode on the PS alone changes the lights isn't known.
- **Lights by type:** `vehicleController` (`VehicleComponent.GetVehicleController()`) has `ToggleLights(on, lightType, inTime, lerpCurve, loop)`, `AreDefaultLightsToggled()`, and `Set`/`Reset` `LightColor`, `LightStrength` and `LightParameters`. In the RTTI dump `vehicleELightType` is a bit set (Head 1, Brake 2, LeftBlinker 4, RightBlinker 8, Reverse 16, Interior 32, Utility 64, Blinkers 12, Default 47), but scripts see a plain list (Head 0, Brake 1, LeftBlinker 2, RightBlinker 3, Reverse 4, Interior 5, Utility 6, Default 7, Blinkers 8; the [decompiled scripts](https://codeberg.org/adamsmasher/cyberpunk), 2026-12-11): name the light in a script, never build it from a number.
- **Blinkers** have a light type but no player input action. `ToggleLights(true, LeftBlinker, …, loop = true)` doesn't blink them: tried 2026-12-11 (with the wrong number for the light, see above), and no game script passes `loop`. The Vehicle binds flash them with a timer instead. `vehicleLightComponent` has the high-beam pitch, radius and cone multipliers.
- **Sirens:** `VehicleComponent.ToggleLightsAndSirens(lights, sirens)` and `ToggleSiren(lights, sounds)`.
- **Used by the Vehicle binds** (2026-12-11, `redscript/dryverpunk/vehicle_actions.reds`, [Input mappings](../../using/input-mappings.md#vehicle-binds)): `CycleHeadLightMode`, `GetHeadLightMode` and `ToggleLights` (blinkers, hazards, interior, utility), reached through `@addMethod` wrappers on `VehicleComponent`, whose `GetVehicleController` and `GetVehicleControllerPS` are private. The game's own cycle handler (`OnVehicleCycleHeadLightsEvent`) is only `GetVehicleControllerPS().CycleHeadLightMode()`; the dashboard shows the mode as the light icon's brightness (off hidden, on half, high beams full).

# Feature ideas

From reading [Vehicle API](vehicle-api.md) and [Vehicle TweakDB records](vehicle-tweakdb.md) (2026-11-30). Nothing here is tested; each is a candidate, with the engine hooks that would carry it.

| Idea | Engine hooks | Notes |
| --- | --- | --- |
| **Bike lean from the wheel** | `vehicleBikeBaseObject.EnableTiltControl(enable)`, `SetCustomTargetTilt(targetTilt)`, `GetCustomTargetTilt()`; blackboard `VehicleDef.BikeTilt` | Lean is on the left stick's Y today, which the wheel doesn't drive ([Input mappings](../../using/input-mappings.md#not-mapped-yet)). Could map lean to a pedal or the steering at speed |
| **Real stall and engine start** | `vehicleBaseObject.TurnEngineOn(on)`, `IsEngineTurnedOn()`; events `gameEngineTurnedOnEvent`, `gameEngineTurnedOffEvent` | Used since 2026-12-11: the engine goes off with a stall and on again when it's started ([task 9](../../tasks/09-manual-gearbox.md#real-stall)); the CET mod did it until 2026-12-17, now the plugin through `vehicle_actions.reds`. Passed in game through CET |
| **Impact direction and size from the game** | `vehicleBaseObject.GetCollisionForce()`; events `vehicleVehicleBumpEvent` (`impactVelocityChange`, `hitNormal`, `hitVehicle`), `vehicleNotifyPassengersOfCollision` (`hitDirection`), `gameeventsVehicleHitEvent` | Could replace or check the velocity-change estimate in [08.6](../../tasks/08-ffb/08.6-impacts.md) |
| **Flat tire pull** | `VehicleComponent.HasFlatTire()`, `vehicleWheeledBaseObject.GetFlatTireIndex()`, `ToggleBrokenTire(tireID, toggle)`; event `vehicleVehicleTirePuncturedEvent`; record `VehicleFlatTireSimParams` (friction decimation, rotation resistance) | A steady pull toward the flat front wheel, a rumble for a flat rear |
| **Wheelie, endo, two wheels** | `vehicleBikeBaseObject.IsPerformingAWheelieOrEndo(minCOMOffset, minPitchAngle)`, `vehicleBaseObject.IsLeaningOnOneWheel()` | Light steering on a wheelie; a cue when a car tips onto two wheels |
| **Flipped over** | `IsFlippedOver()`, `IsVehicleUpsideDown()`, event `vehicleFlippedOverEvent` | Close the FFB gate ([Safety rules](../../design/ffb/safety.md)) |
| **Pavement vs road** | `vehicleBaseObject.IsOnPavement()`; records `VehicleSurfaceType`, `VehicleSurfaceBinding` | A second surface signal next to the wheel materials ([08.5](../../tasks/08-ffb/08.5-road-suspension.md)) |
| **Per-car FFB scale** | `GetTotalMass()`; record `VehicleEngineData` (`EngineMaxTorque`, `MaxRPM`, `MinRPM`, `FlyWheelMomentOfInertia`, `ResistanceTorque`, `GearChangeTime`); `VehicleGear.maxEngineRPM` | **Built 2026-11-30:** steering weight by mass (from memory; [task 8](../../tasks/08-ffb.md#per-car-steering-weight)) and the rev lights' per-gear shift point ([G923](../../using/hardware/g923.md#per-car-and-per-gear-shift-point)). Open: shift kick length from `GearChangeTime` |
| **Lights and blinkers** | [Vehicle lights](#vehicle-lights) | Direct high-beam flash; blinkers on the dial |
| **Radio on the dial** | `vehicleBaseObject.SetRadioReceiverStation(stationIndex)`, `ToggleRadioReceiver(toggle)`, `GetCurrentRadioIndex()`; event `VehicleRadioEvent` | The dial turns are the only free buttons; station up and down fits them |
| **Horn, windows, hood, doors** | `ToggleHorn(toggle)`, `VehicleComponent.PlayHonkForDuration`, `ToggleVehicleWindow`; events `VehicleWindowOpen`, `VehicleOpenHood`, `VehicleDoorOpen` | Fun buttons; the horn already works through X |
| **Air control off** | `vehicleBaseObject.EnableAirControl(toggle)`, `IsAirControlEnabled()`; record `VehicleAirControl` | A sim option: no steering the car in mid-air |
| **Damage feel** | `vehicleGridDestructionEvent` (`state`, `rawChange` per grid cell), `vehiclePersistentDataPS.destruction`; blackboard `VehicleDef.HandlingPenalty` | A steering pull or shake after a hard front-corner hit |

# Not found

There's no script-visible steering angle, angular velocity or live per-wheel slip, load or angle. Steering appears only as `AnimFeature_VehicleSteeringLimit` and `VehicleComponent.SetSteeringLimitAnimFeature(limit: Int32)`, which drive animation.

[^ndb]: NativeDB `classes.json`, read in the browser on 2026-11-24.
