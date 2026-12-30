---
type: Reference
title: NativeDB vehicle findings
description: Key game RTTI vehicle types, blackboards, and TweakDB records (game 2.50).
resource: https://nativedb.red4ext.com/
tags: [references, rtti, telemetry, tweakdb]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

Summary of useful RTTI types from [NativeDB](https://nativedb.red4ext.com/) (game 2.50). Run `task nativedb` (`scripts/nativedb_ref.py`) to regenerate full vehicle API / TweakDB dumps locally if needed.

# Vehicle blackboard (`VehicleDef`)

Read via `vehicle:GetBlackboard()` + `GetAllBlackboardDefs().Vehicle`:
- **Live on cars:** `SpeedValue`, `RPMValue`, `GearValue`, `DeclutchTimer`, `HandlingPenalty`, `BikeTilt`, `HeadLightMode`.
- **Unused / static on cars (measured 0 or stuck):** `SuspensionTransversalForce`, `SuspensionLongitudinalForce`, `MeanSlipRatio`, `IsHandbraking`, `Collision`, `DamageState`, `IsInWater`.

# Steering & drive model (TweakDB `vehicleDriveModelData`)

Set to pass-through at CET startup (`cet/dryverpunk/startup_tweaks.lua`) before cars spawn (never wrap `TweakDB:SetFlat` in `pcall`):
- `maxWheelTurnDeg`: road-wheel lock angle.
- `turnUpdateInputFast/SlowChangeSpeed`, `turnUpdateInputDiff*`, `wheelTurnMaxAdd/SubPerSecond`: steering smoothing and slew limits.
- `turnUpdateBase/Mid/MaxSpeedThreshold`, `turnUpdateMid/MaxSpeedTurn*Mul`: speed-sensitive lock and rate limits.
- `useAlternativeTurnUpdate`, `perfectSteeringFactor`: nonlinear steering curve & assist.
- `total_mass`, `chassis_mass`, `center_of_mass_offset`, `momentOfInertia`, `slipAngle*`, `slipRatio*`.

Related records: `vehicleWheelDimensionsPreset`, `vehicleWheelDrivingPreset`, `VehicleEngineData`, `VehicleGear`.

# Lights, controls, and damage

- **Lights:** `vehicleControllerPS.CycleHeadLightMode()` / `GetHeadLightMode()` (`vehicleELightMode`: Off 0, On 1, HighBeams 2). `vehicleController.ToggleLights(on, lightType, ...)` (script `vehicleELightType` is a plain enum, not bitmask — always name the enum in redscript; blinkers need a script timer via `DelaySystem`).
- **Engine / vehicle controls:** `vehicleBaseObject.TurnEngineOn(on)` / `IsEngineTurnedOn()`, `ToggleHorn`, `ToggleLightsAndSirens`, `OpenDoor`/`CloseDoor`, `ToggleVehicleWindow`, `ToggleCrystalDome`, `SetRadioReceiverStation`, `EnableAirControl`.
- **Damage (untested for FFB):** Health stat pool (`StatPoolsSystem`), `VehicleComponent.damageLevel` / `HasFlatTire`, `vehiclePersistentDataPS.destruction` (`gridValues`, `flatTire`), `vehicleVehicleBumpEvent` / `vehicleGridDestructionEvent`.
- **Not exposed in script RTTI:** live road-wheel angle, angular velocity, per-wheel slip, load, or damper force — read from native memory instead ([Memory layout](../internals/memory-layout.md)).
