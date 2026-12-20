---
type: Task
title: "Task 14: Car controls"
description: "Which of Enhanced Vehicle System's car controls (headlight flash, doors, windows, hood and trunk, spoiler, crystal dome, police lights, power apart from the engine) can be Vehicle binds, and can the blinkers cancel themselves from the wheel angle?"
tags: [task, input, binds, vehicle, lights, redscript]
status: draft
task_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-12
---

# Question

Which of the car controls in [Enhanced Vehicle System](https://github.com/hgyi56/enhanced-vehicle-system) (EVS; hgyi56, MIT) can be added as Vehicle binds, along with a blinker that cancels itself when the wheel comes back to center? The controls are a headlight flash, doors, windows, hood and trunk, spoiler, crystal dome, police lights and siren, and power apart from the engine.

# Background

[Task 13](13-bindable-actions.md) added the Vehicle binds (`vehicle.*`). Each calls the game's vehicle functions from `redscript/dryverpunk/vehicle_actions.reds` (`DryverpunkVehicle_Act`). There are binds for the engine, horn, headlights, high beams, blinkers, hazards, interior and utility light, and radio. The owner asked (2026-12-12) what other controls could be added and pointed to EVS. EVS is a redscript, CET and input-XML mod that puts many car controls on a few keys, using multi-tap and hold. It was read on 2026-12-12 (`r6/scripts/Enhanced Vehicle System/Enhanced Vehicle System.reds`, `r6/input/Enhanced Vehicle System.xml`), and the owner then asked for this task.

Dryverpunk doesn't need EVS's multi-tap and hold scheme: every action can have its own bind, on a wheel button, a button box or a key.

# Findings

## What EVS does, and the game calls it uses

Read from EVS's source. None of these calls has been tried from Dryverpunk yet.

| Control | How EVS does it | Dryverpunk now |
| --- | --- | --- |
| Engine | `vehicle.TurnEngineOn(on)` | `vehicle.engine` |
| Power apart from the engine (dashboard and lights on, engine off; a longer hold starts the engine) | Its own power state: dashboard through `vehicle.SetInteriorUIEnabled(true)`, off through the `Vehicle.IsUIActive` blackboard entry (`hgyi56_EVS_ToggleDashboard`); it replaces `vehicleUIGameController.CheckIfVehicleShouldTurnOn`, `TurnOn` and `TurnOff` | None |
| What getting in and out does (keep the state, power on or start the engine on entry; stop the engine or power off on exit) | Settings `power_state.enterBehavior` and `exitBehavior`, applied in the mount and unmount events | None: the game's default |
| Headlight flash: high beams while held | On press it sets each headlight component's `turnOnTime` and `turnOffTime` to 0 and the curves to `None`, then calls `SetHeadLightMode(vehicleELightMode.HighBeams)` on the controller PS. On release it goes back to the mode it had | `vehicle.high_beams` toggles, with the game's fade |
| Doors | `VehicleComponent.OpenDoor(vehicle, slotId)` and `CloseDoor(vehicle, slotId)`, state from `GetPS().GetDoorState(EVehicleDoor.seat_front_left …)`. One tap is the driver's door and more taps are the other doors; a hold toggles all of them. It handles cars with one front door, sliding doors whose window can't open with the door, passenger seats (your own door only) and driver combat | None |
| Windows | `VehicleComponent.ToggleVehicleWindow(gi, vehicle, slotId, open)`, state from `GetPS().GetWindowState(EVehicleDoor.*)`, with the same seat handling | None |
| Hood, trunk | `OpenDoor` and `CloseDoor` with the hood and trunk slot IDs (`hgyi56_EVS_GetHoodSlotID`, `GetTrunkSlotID`) | None |
| Spoiler | `AnimFeature_PartData` with `state` 1 (deploy) or 3 (retract) and `duration` 0.75, applied with `AnimationControllerComponent.ApplyFeatureToReplicate(vehicle, n"spoiler", …)`, if `VehicleComponent.m_hasSpoiler`. It can also deploy and retract at set speeds (`spoiler.spoilerDeploySpeed`, `spoilerRetractSpeed`) | None |
| Crystal dome | `VehicleComponent.ToggleCrystalDome(on)`, state from `GetPS().GetCrystalDomeState()` | None |
| Roof light | Its own toggle, apart from the interior ambient lights, with timed and fixed modes | Interior and utility light only |
| Police lights and siren | `VehicleComponent.ToggleSiren(lights, siren)`, three states (off, lights, lights and siren) | None |
| Doors close as you drive off | Speed check (`doors.doorsDriveClosing`) | None |
| Reverse lights | Recolored when the car moves backward (speed below −0.1); the color effects are EVS's own | The game's own |
| Light colors and effects, crystal coat, NPC headlight brightness, headlights by time of day | Settings and timers | Out of scope: looks, not controls |

## Self-cancelling blinkers

A real car turns its blinker off once the wheel has turned in the blinker's direction and come back toward center. Dryverpunk reads the real wheel angle, so it can do the same, and EVS can't. One way to do it: while a blinker is on, keep the furthest angle reached in its direction. When the wheel has passed a threshold that way (about 90° at the wheel) and then come back within a smaller angle of center, turn the blinker off. Hazards never cancel. The angle check belongs in the plugin, which sends an off to the script's blink chain (`FlipBlinker`). The angles should be settings, with a switch to turn cancelling off.

## Running with EVS installed

EVS replaces many vanilla methods, including `VehicleComponent.OnAction`, `CheckIfVehicleShouldTurnOn`, the dashboard `TurnOn` and `TurnOff`, `CloseSelectedDoors` and `SwitchSeatsDecisions`. Two of its changes reach Dryverpunk:

- Its input XML has `<hold action="CycleLights" timeout="5.0" />`, which cancels the game's hold-for-high-beams. With EVS installed, the D-pad lights row on the Game actions page (`pad.*`) behaves differently.
- `vehicle.engine` calls `TurnEngineOn`, which bypasses EVS's own power and engine state, so the two can disagree.

Before power or door binds go in, check whether EVS is loaded (the module is `Hgyi56.Enhanced_Vehicle_System`). Then decide whether to leave those controls to it, or to note in [Input mappings](../using/input-mappings.md) which binds to leave unset.

## For issue #73

[Issue #73](https://github.com/adam-huganir/dryverpunk/issues/73) (radio volume, Crystal Coat, tap and hold binds, [task 15](15-bind-gestures.md)) adds `vehicle.*` actions to the same script, so this page's binds went in with it (owner, 2026-12-12). EVS also answered two of #73's questions:

**Crystal Coat.** EVS's handler (`hgyi56_EVS_OnMultiTapCrystalCoatEvent`) answers #73's research question. EVS reads the game's `VehicleVisualCustomization` input action, which it skips on police cars (its own `m_hgyi56_EVS_isPoliceVehicle`). Then:

1. **Refusals**, each with the game's own notice (`VehicleComponent.VisualCustomizationBlockedNotification`):
   - `GetIsVehicleVisualCustomizationEnabled()` is true but `GetPS().GetIsVehicleVisualCustomizationBlockedByDamage()` is also true: `LocKey#96051`, `SimpleMessageType.Negative` (the car is too damaged).
   - `GetIsVehicleVisualCustomizationEnabled()` is false: `LocKey#96137` (the car has no Crystal Coat).
   - `GetVisualCustomizationUpToDate()` is false: `LocKey#97102`, `SimpleMessageType.TwintoneNegative`.
2. **On or off:** while active (`GetPS().GetIsVehicleVisualCustomizationActive()` and not blocked by damage), it queues a `SwitchVehicleVisualCustomizationStateEvent` with `on = false` on the vehicle. Otherwise, if the saved template (`GetPS().GetVehicleVisualCustomizationTemplate()`) is valid (`VehicleVisualCustomizationTemplate.IsValid`), it queues one with `on = true`.
3. **The color picker:** with no valid template, or on a third tap, it queues a `QuickSlotButtonHoldStartEvent` with `dPadItemDirection = EDPadSlot.VehicleVisualCustomization` on the player. This is the event the game's own D-pad hold sends.

These calls, checked against the [decompiled scripts](https://codeberg.org/adamsmasher/cyberpunk) (`quickSlotsTransitions.swift`, `popupManager.swift`), became `vehicle.crystal_coat_toggle` (on or off, opening the picker when nothing is saved) and `vehicle.crystal_coat` (the picker); one button can take both as a tap and a hold. EVS replaces `OnExecuteVehicleVisualCustomizationEvent`, so try the binds with EVS uninstalled.

**Tap and hold in EVS**, for #73's questions:

- A multi-tap counts presses, restarting the count once the last press is older than one global window (`other.multiTapTimeWindow`). Each press starts a delayed event (`DelaySystem.DelayEvent`) after that window, and only the event whose count still matches acts. So a tap always waits the window out.
- Holds are set in its input XML (`<hold action="…" timeout="0.25" />`), one time per action: 0.25 s for most and 1.0 s for its second engine stage. One more hold time is a setting (`other.cycleUtilityLightsHoldTime`).
- A hold that completes sets a flag (`m_hgyi56_EVS_cycle*LongInputTriggered`), so the release after it doesn't count as a tap.

Dryverpunk took the same shape: one global hold time and one double-tap window ([task 15](15-bind-gestures.md)).

**Conflicts:** [#66](https://github.com/adam-huganir/dryverpunk/pull/66) also changes the engine bind (`vehicle.engine` and `controls.engine_start`, [task 13](13-bindable-actions.md#findings)). Whichever of #66 and #73 lands second fixes `vehicle_actions.reds`.

## What was built

Built on 2026-12-12 with [task 15](15-bind-gestures.md) (one change, the owner's choice), each as a Vehicle bind (`vehicle.*`, unset by default, in `VEHICLE_ACTIONS` with a case in `DryverpunkVehicle_Act`; [Input mappings](../using/input-mappings.md#vehicle-binds)). Every call was checked against the decompiled 2.50 scripts. EVS was read for how it uses them, and no code was copied ([Credits](../references/credits.md)).

1. **Self-cancelling blinkers** (`crates/plugin/src/tick/blinker.rs`): while a left or right blinker from its bind is on, the plugin keeps the furthest angle the wheel reached that way. Once that is past `vehicle.blinker_cancel_deg` (90° at the rim) and the wheel is back within `vehicle.blinker_center_deg` (20°), it sends `blinker_cancel` to the script, which stops that blinker only (`DryverpunkVehicleLights.CancelBlinker`). The plugin learns the blinker from each action's report (`blinker N`). The hazards never cancel, and `vehicle.blinker_cancel` turns cancelling off.
2. **`vehicle.flash`**: `SetHeadLightMode(HighBeams)` on press, and the mode before on release. EVS also zeroes each headlight's `turnOnTime` and `turnOffTime` so the flash snaps; that needs the headlight light components, which EVS collects itself, so it isn't done here: the flash fades in and out as the game's lights do.
3. **Doors and windows**: `vehicle.door` and `vehicle.window` (the driver's), `vehicle.doors` and `vehicle.windows` (the four seat slots, all closing if one is open), `vehicle.hood` and `vehicle.trunk`. The doors don't act on bikes. The windows have no check that the car's windows move (see Result). The game already closes doors above the car's `SpeedToClose` (`VehicleComponent.OnVehicleSpeedChange`), so no setting was added for that. EVS's handling of cars with one front door and sliding doors relies on per-model tables it keeps by hand; none of that is copied, so those cars may act oddly.
4. **`vehicle.spoiler`** (cars with `m_hasSpoiler`; once moved by the bind, the speed rule leaves it there until the player leaves the car, through a `@wrapMethod` on `OnVehicleSpeedChange`) and **`vehicle.crystal_dome`** (`ToggleCrystalDome`, private, through an `@addMethod`; on cars whose record `IsArmoredVehicle()`, EVS's test).
5. **`vehicle.police_lights`** and **`vehicle.siren`**: `VehicleComponent.ToggleLightsAndSirens(lights, sound)` on cars with `m_useAuxiliary`.
6. **Ignition stages**: not built. They wait for the real stall ([#66](https://github.com/adam-huganir/dryverpunk/pull/66)).
7. **Reverse lights**: no game script lights them (scripts only set their color, `vehicleComponent.swift:2316`), so the engine drives them. Whether the manual gearbox's R lights them is an [in-game check](../contributing/in-game-checks.md#car-controls); no code yet.

With EVS loaded (`@if(ModuleExists("Hgyi56.Enhanced_Vehicle_System"))`), the plugin log says so on the first Vehicle bind used, and Input mappings says which binds to leave unset. Nothing else changes when EVS is detected.

# Result

**Window crash (2026-12-12, in game).** The first version of the window binds checked `VehicleDataPackage.WindowsRollDown()` through `VehicleComponent.GetVehicleDataPackage`, as the game's `VehicleHasWindowsRollDown` does. On the Archer Hella, Num 1 (driver's window) and Num 2 (all windows) each crashed the game: a null read in native code, four script calls below `DryverpunkVehicle_Act` (REDGraph's crash log). The hood bind, which reads door state through the same controller, worked. That points at the data package lookup, so it was removed; EVS's window code makes no such check either. After that, Num 1 worked and Num 2 still crashed at the same address: "all windows" took its seats from `VehicleComponent.GetSeats`, which reads the car's record through the same `VehicleComponent.GetVehicleRecord` (`TweakDBInterface.GetVehicleRecord`) as the data package lookup. Why that crashes when reached from our script, when the game calls it all the time, isn't known. The doors and windows now take the four seat slots, with no record lookup, and a two-door car ignores the back ones. With that change both work.

**In game (owner, 2026-12-12).** The blinker cancel, flash, doors, windows, hood, trunk and spoiler work. Still to try: the crystal dome and the police lights and siren, the reverse lights in R, and running with EVS installed ([In-game checks](../contributing/in-game-checks.md#car-controls)). Item 6 (ignition stages) is open.
