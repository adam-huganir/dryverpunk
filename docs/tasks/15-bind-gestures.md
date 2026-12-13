---
type: Task
title: "Task 15: Tap, hold, double tap and the modifier"
description: "Can one wheel button do several actions (tap, hold, double tap, and a modifier's second layer) without breaking the game's own holds, and can the car radio's volume and Crystal Coat be binds?"
tags: [task, input, binds, gestures, vehicle, redscript]
status: draft
task_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-12
---

# Question

[Issue #73](https://github.com/adam-huganir/dryverpunk/issues/73): wheels have few buttons, so can one input do one action on a short press, another when held and another when tapped twice? Can a modifier button give the others a second layer? And can these still keep the game's own pad holds (B held to exit) working? The issue also asks for two more Vehicle binds: the car radio's volume and Crystal Coat.

# Background

Since [task 13](13-bindable-actions.md) every action is a bind row holding one input, acting while it's held. The owner decided (2026-12-12):

- One hold time for every bind (`controls.hold_ms`). The owner added the double tap, which got its own window (`controls.double_tap_ms`, 250 ms, the same as EVS's `multiTapTimeWindow`).
- The gesture made while a row listens sets the kind, so no extra rows are needed.
- One change with the car controls of [task 14](14-car-controls.md).

# Findings

## Bind kinds

- **`Trigger`** (`plugin/src/input/bind.rs`): an action's bind is its input, a `Kind` (`Press`, `Hold`, `Double`) and whether it's in the modifier's layer. It's kept as text with prefixes: `Mod + Double: D-input: G923 (046D:C26E) button 15`. Text with no prefix reads as before, so saved settings carry over. `MAX_TEXT` went from 64 to 80 to fit both prefixes. Only rows that take `Accepts::GESTURE` (every action row) accept a kind. The modifier row (`Accepts::MODIFIER`) takes a plain input.
- **`Gestures`** (`plugin/src/input/gesture.rs`) turns each input's presses into what each trigger reads as held this tick. `Probe::actions`, `vehicle_actions` and `pad_buttons` read it instead of the raw input, so their edge detection is unchanged.
  - **Layer:** decided when the input goes down. A press is in the modifier's layer only if the modifier is held then and some `Mod +` trigger uses that input; otherwise it's plain.
  - **Hold:** held from the hold time until the input is released.
  - **Double:** pulses on a second press within the double-tap window, and that press is used up.
  - **Plain:** held as before, unless the input has a hold or double tap in its layer, or is the modifier itself. In those cases it becomes a tap: a pulse on release, only if the press was shorter than the hold time, after the window if there's a double tap, and for the modifier only if no press in its layer happened meanwhile.
  - **Pulse:** `TAP_PULSE`, 100 ms, so the game's XInput poll sees a pad button.
- **Binding** (`gesture::Capture`, used in `Probe::listen`): an action row no longer takes the input the moment it goes down.
  - It takes `Hold:` once the hold time is reached.
  - It takes `Double:` on a second press within the window.
  - It takes a plain bind once the window has passed after one tap.
  - An input pressed while the modifier is held goes in the modifier's layer.
  - The modifier pressed and released alone binds the modifier's own input.
- **The game's holds:** a plain bind on an input with no hold or double tap acts exactly as before, so B held to exit still works. Give that input a `Hold:` or `Double:` bind and its Game actions row becomes a tap, and the game's hold on it stops working ([Input mappings](../using/input-mappings.md#tap-hold-double-tap-and-the-modifier)).

## Radio volume

The game has no volume call on the vehicle. Its radio popup steps the user setting `/audio/volume` `CarRadioVolume`, a `ConfigVarInt`. It uses `RadioportVolume` for the pocket radio. The step is `GetStepValue()` up or down, clamped to `GetMinValue()..GetMaxValue()`, then `SetValue` (`cyberpunk/UI/hud/vehicle/vehicleRadioPopup.swift`, `RadioVolumeSettingsController.ChangeValue`). The game's `radio_volume_up` and `radio_volume_down` (D-pad right and left) are bound only inside that popup (`inputContexts.xml`). `vehicle.radio_volume_up` and `vehicle.radio_volume_down` make the same change through `GameInstance.GetSettingsSystem(game).GetVar(n"/audio/volume", n"CarRadioVolume")`.

## Crystal Coat

The game opens the picker on a 1.0 s hold of `VehicleVisualCustomization` (D-pad left on the pad, `Y` on the keyboard; `inputUserMappings.xml`, `inputContexts.xml` `<hold timeout="1.0">`). `VehicleVisualCustomizationDecisions.EnterCondition` (`cyberpunk/player/psm/quickSlotsTransitions.swift`) checks its conditions, then queues `QuickSlotButtonHoldStartEvent { dPadItemDirection = EDPadSlot.VehicleVisualCustomization }` on the player. `PopupsManager` spawns the picker in response (`popupManager.swift`).

`vehicle.crystal_coat` does the same. Where the game would refuse, it shows the game's own notice (`VisualCustomizationBlockedNotification`):
- not enabled on this car: `LocKey#96137`;
- damaged: `LocKey#96051`;
- not updated: `LocKey#97102`;
- in combat or driver combat.

`vehicle.crystal_coat_toggle` turns the paint on or off with `SwitchVehicleVisualCustomizationStateEvent`, or opens the picker when no paint is saved yet. That's how EVS does it ([task 14](14-car-controls.md#for-issue-73)).

# Result

Pending: unit tests (the gestures, the capture, the `Trigger` text, the mapping) and a redscript compile pass; nothing tried in game yet ([In-game checks](../contributing/in-game-checks.md#bind-gestures)).
