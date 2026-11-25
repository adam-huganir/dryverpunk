---
type: Reference
title: NativeDB vehicle findings
description: Vehicle types in the game's RTTI (NativeDB, game 2.5) that matter for steering, telemetry and FFB, with what each could be used for.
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

Read with `vehicle:GetBlackboard()` and `GetAllBlackboardDefs().Vehicle`, as in [task 5](../tasks/05-vehicle-telemetry.md). Entries beyond the speed, RPM and gear values already in use:

| Entry | Type | Why it matters |
| --- | --- | --- |
| `SuspensionTransversalForce` | Float | Lateral suspension/tire force. Reads 0 on cars (measured), so it can't be used for aligning torque. |
| `SuspensionLongitudinalForce` | Float | Longitudinal force: braking and traction load |
| `MeanSlipRatio` | Float | The game's own wheel slip ratio, for traction loss and the texture layer |
| `IsHandbraking` | Int32 | Handbrake state |
| `Collision` | Bool | Collision flag |
| `DeclutchTimer` | Float | Gearbox declutch timing, relevant to the H-shifter phase |
| `HandlingPenalty` | Float | Handling penalty (damage or effects) |
| `IsInWater`, `DamageState`, `BikeTilt` | Bool, Int32, Float | Context |

Measured on a car in game 2.5 ([task 5](../tasks/05-vehicle-telemetry.md), 2026-11-24): `SuspensionTransversalForce`, `SuspensionLongitudinalForce`, `MeanSlipRatio`, `IsHandbraking`, `DamageState` and `IsInWater` stayed at 0. `Collision` stayed true. Only `DeclutchTimer`, `HandlingPenalty` and `BikeTilt` changed. These entries exist, but the game doesn't keep them updated for cars; they may serve bikes, other vehicle types or UI.

# Steering pipeline (TweakDB `vehicleDriveModelData`)

Each vehicle record's `.vehDriveModelData` points to a drive model whose flats describe how the game turns steering input into a road-wheel angle. This is the smoothing and speed-dependent limit that [task 4](../tasks/04-xinput-steering-linearity.md) tests for:

| Flat(s) | Likely role |
| --- | --- |
| `maxWheelTurnDeg` | Road-wheel steering lock. It sets `steer_ratio` in the [FFB model](../ffb/model-v1.md) and the angle match for [task 7](../tasks/07-ingame-wheel-lock-to-lock.md). |
| `turnUpdateInputFastChangeSpeed`, `turnUpdateInputSlowChangeSpeed`, `turnUpdateInputDiffForFastChange`, `turnUpdateInputDiffForSlowChange`, `turnUpdateInputDiffProgressionPow` | Rate-limits steering input: fast vs slow change depending on how far the input moved |
| `turnUpdateBaseSpeedThreshold`, `turnUpdateMidSpeedThreshold`, `turnUpdateMaxSpeedThreshold`, `turnUpdateMid/MaxSpeedTurnMul`, `turnUpdateMid/MaxSpeedTurnChangeMul` | Speed-dependent steering lock and rate |
| `wheelTurnMaxAddPerSecond`, `wheelTurnMaxSubPerSecond` | Road-wheel slew rate |
| `useAlternativeTurnUpdate`, `perfectSteeringFactor` | Alternative steering update, steering assist |
| `slipAngleCurveScale`, `slipRatioCurveScale`, `slipAngleMinSpeedThreshold`, `slipRatioMinSpeedThreshold` | Tire curves |
| `total_mass`, `chassis_mass`, `center_of_mass_offset`, `momentOfInertia`, `side/forwardWeightTransferFactor` | Body parameters for the FFB model |

Because these are TweakDB values, they can be changed per car: TweakXL `.yaml` tweaks, or CET `TweakDB:SetFlat`. [Task 4](../tasks/04-xinput-steering-linearity.md) confirmed the input rates, slew and speed multipliers smooth and limit steering, and sets pass-through values for every car from CET `onInit` (`startup_tweaks.lua`), together with Option B. The game reads these flats when a car spawns, so a write while playing only affects cars spawned later. Don't call `TweakDB:SetFlat` inside `pcall`; it fails there. The explorer shows the current values under **Drive model steering (TweakDB)** and adds them to the method dump.

Related records: `vehicleWheelDimensionsPreset` (`rimRadius`, `tireRadius`, `tireWidth`, `wheelOffset`) and `vehicleWheelDrivingPreset` (spring and damper rates, `tireFrictionCoef`, `frictionMulLateral`/`Longitudinal`, `maxBrakingTorque`, swaybar).

# Per-wheel state

- `vehiclePersistentDataPS.wheelRuntimeData: array<vehicleWheelRuntimePSData>`. Each entry has `previousDampedSpringForce`, `previousLogicalSpringCompression`, `previousSwaybarDisplacement`, `previousTouchedMaterial` (CName) and `previousVisualDisplacement`. Per-wheel spring force would be tire load, and the touched material is the road surface. But this is persistent (save/restore) state, and the "previous" names suggest it isn't updated every tick. Untested.
- `VehicleWheelPressureEvent { contactPoint: Vector3, impulse: Vector3 }`: an event carrying a wheel's contact impulse.
- `animAnimFeature_VehiclePassenger { longitudinalForce, transversalForce }`: the forces the game sends to passenger animation.

# Not found

There's no script-visible steering angle, angular velocity or live per-wheel slip, load or angle. Steering appears only as `AnimFeature_VehicleSteeringLimit` and `VehicleComponent.SetSteeringLimitAnimFeature(limit: Int32)`, which drive animation.

[^ndb]: NativeDB `classes.json`, read in the browser on 2026-11-24.
