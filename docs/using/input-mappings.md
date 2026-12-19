---
type: Architecture
title: Input mappings
description: How the wheel's buttons reach the game (as Xbox pad buttons), what each G923 button does, the game's pad bindings, and what's still unmapped.
tags: [input, buttons, xinput, g923, handbrake, paddles]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-30
---

# Path: virtual pad buttons

Decided 2026-11-30. A wheel button can reach the game in three ways:

| Path | Good | Bad |
| --- | --- | --- |
| **A. Keystrokes** (`SendInput`; the first handbrake, removed) | Simple; the player's key bindings | Keyboard input next to the XInput pad: the game switches its prompts between keyboard and pad by the last device used. Needs focus, a key held for at least a tick (2026-11-25), and the player's key bindings |
| **B. Buttons on the virtual pad** (the `XInputGetState` hook, `plugin/src/input/xinput.rs`) | One virtual pad (it carried the steering too in the XInput mode, removed 2026-12-03). The game's pad bindings already cover nearly every action and switch by context themselves (dialogue, menus, radio, combat). Hold and tap work as the game expects | 14 pad buttons, and the game's pad layout decides what each means. Keyboard-only actions (quick save) have no pad button |
| **C. Engine calls or memory writes** (like `game/transmission.rs`) | Exact; can do what no binding can | A separate reverse-engineering job per action; can skip the game's own checks |

**B is the main path**, in every input mode (the buttons are separate from the injected axes). **C** only where B can't: the gears (the H-shifter and the paddles, [task 9](../tasks/09-manual-gearbox.md)), and later the mod's own controls. **A** only as a fallback for keyboard-only actions, if any are added.

How it works (`plugin/src/input/pad_buttons.rs`): each pad button is a bind row in the **Game actions** group (`pad.*`, [Settings](settings.md); since 2026-12-11, before that a fixed list in each wheel profile), labelled with its button and what it does. Its default, Profile, is the wheel's own button for it (`WheelProfile::pad_buttons`, and the wheel's D-pad), so the table below holds unless rebound; a row can also take a button on another device or a key, or be unset. Each tick, while the game is focused and no bind's row listens, the held rows become pad bits, ORed onto controller 0's buttons in the hook. With no real pad, controller 0 then reports as connected for as long as the wheel is readable; the bits are 0 when unfocused instead of the pad disconnecting. Turning `input.pad_buttons` off (it's on by default) turns the pass-through off; the handbrake still goes through then.

# Vehicle binds

The **Vehicle** rows (`vehicle.*`, [Settings](settings.md); 2026-12-11) are path **C** for the car's own controls: each calls the game's vehicle functions from redscript (`redscript/dryverpunk/vehicle_actions.reds`, `DryverpunkVehicle_Act`, called by the plugin on each press and release), so they don't depend on the pad layout or its context and can do what no pad button does:

| Row | Game call |
| --- | --- |
| Engine on/off | `VehicleObject.TurnEngineOn(!IsEngineTurnedOn())` |
| Horn (held) | `VehicleObject.ToggleHorn(down)` |
| Headlights | `vehicleControllerPS.CycleHeadLightMode(true)`: off, on, high beams |
| High beams on/off | the same cycle until `GetHeadLightMode()` is `HighBeams`, or back to `On` |
| Left / right blinker, hazards | `vehicleController.ToggleLights(on, LeftBlinker / RightBlinker)`, flashed by a timer (`DelaySystem.DelayCallback`, 0.35 s each way, about 1.4 flashes a second) while the player drives that car; one set at a time |
| Interior light, utility light | `vehicleController.ToggleLights(on, Interior / Utility)` |
| Radio on/off, next station | `VehicleObject.ToggleRadioReceiver(!IsRadioReceiverActive())`, `NextRadioReceiverStation()` |
| Radio volume up / down | The user setting `/audio/volume` `CarRadioVolume` (`ConfigVarInt`) a step up or down, within its range, as the game's radio menu does (`RadioVolumeSettingsController.ChangeValue`); the game only binds its own volume keys inside that menu |
| Headlight flash (held) | `vehicleControllerPS.SetHeadLightMode(HighBeams)` on press, back to the mode before on release |
| Driver's door, all doors | `VehicleComponent.OpenDoor` / `CloseDoor(vehicle, slot)` for the driver's seat, or all four seat slots (a two-door car ignores the back ones; the car's own seat list reads its record, which crashed the game from the script); all close if one is open. State from `GetPS().GetDoorState`. Not on bikes. The game closes open doors itself above the car's `SpeedToClose` |
| Driver's window, all windows | `VehicleComponent.ToggleVehicleWindow(game, vehicle, slot, open)`, state from `GetPS().GetWindowState`; all go up if one is down. No check that the car's windows move: reading its data package from the script crashed the game ([task 14](../tasks/14-car-controls.md#result)) |
| Hood, trunk | `OpenDoor` / `CloseDoor` with the `hood` or `trunk` slot; nothing if it's come off |
| Spoiler | `AnimFeature_PartData` (state 1 deploy, 3 retract, 0.75 s) through `AnimationControllerComponent.ApplyFeatureToReplicate(vehicle, n"spoiler", ...)`, as the game does at speed, on cars with `m_hasSpoiler`. Once moved by the bind, the car's speed no longer moves it (`OnVehicleSpeedChange` skips the spoiler for that car) until the player leaves the car |
| Crystal dome | `VehicleComponent.ToggleCrystalDome(on)` (private, through an `@addMethod`), on armored cars (`Vehicle_Record.IsArmoredVehicle()`, as [EVS](../references/credits.md) tells them apart) |
| Crystal Coat picker, Crystal Coat on/off | The picker opens as the game's D-pad left hold opens it: `QuickSlotButtonHoldStartEvent { dPadItemDirection = VehicleVisualCustomization }` queued on the player, after the game's checks (enabled on this car, not damaged, up to date, not in combat); otherwise the game's own notice shows. On/off queues `SwitchVehicleVisualCustomizationStateEvent` on the car, or opens the picker when no paint is chosen yet |
| Police lights, siren | `VehicleComponent.ToggleLightsAndSirens(lights, sound)` on cars with `m_useAuxiliary`; the siren turns the lights on, the lights off take the siren with them |

A left or right blinker turned on by its bind cancels itself, as a real car's does, once the wheel has turned its way past `vehicle.blinker_cancel_deg` (90° at the rim) and come back within `vehicle.blinker_center_deg` (20°) of center (`plugin/src/tick/blinker.rs`, then the script's `blinker_cancel`); the hazards never do, and `vehicle.blinker_cancel` turns it off.

They act only while driving the car, out of menus. The plugin log has a line for each press with what the script did, such as `vehicle action: high_beams: headlights high beams`. The light toggles' state is kept per car by the script (`DryverpunkVehicleLights`); the game keeps none for them. They start unset, since the wheel's buttons are Game actions by default; a Vehicle bind on a button the pad also passes acts twice (the horn) or cycles twice (the lights) until that Game actions row is unset. None of them is tried in game yet; the calls come from [NativeDB](../references/game-api/nativedb.md#vehicle-lights) and the [decompiled game scripts](../references/credits.md), and the later ones from reading [Enhanced Vehicle System](https://github.com/hgyi56/enhanced-vehicle-system) ([task 14](../tasks/14-car-controls.md)).

**With Enhanced Vehicle System (EVS) installed.** EVS replaces many of the same controls with its own state: its engine and power state, its doors, and a `<hold action="CycleLights" timeout="5.0">` that cancels the game's hold for high beams, so the **D-pad left** Game actions row behaves differently. Leave **Engine on/off** and the door rows unset with EVS, or use EVS's own controls for them. The plugin log says so on the first Vehicle bind used when EVS is loaded (`DryverpunkVehicle_EvsLoaded`).

# Tap, hold, double tap and the modifier

Wheels have few buttons, so one input can do several actions ([task 15](../tasks/15-bind-gestures.md), `binds/src/gesture.rs`). Every action row (Controls, Vehicle, Game actions, Record, Mark) takes a kind with its bind, set by how the input is pressed while the row listens:

| Bind | Set by | Acts |
| --- | --- | --- |
| `D-input: ... button 10` | A short press | While held, at once, if the input has no hold or double-tap action. Otherwise a tap: a 100 ms pulse on release, if the press was shorter than the hold time, or, if the input has a double tap, as a [tap dance](#tap-dance) |
| `Hold: ...` | Holding past `controls.hold_ms` (400 ms) | From the hold time until release; that press does no tap |
| `Double: ...` | A second press within `controls.double_tap_ms` (250 ms) of the first | A pulse on the second press; neither press is a tap |
| `Mod + ...` | Holding the modifier (`controls.modifier`), then the input | As above, but only for presses that start while the modifier is held |

- **The layer is decided as the input goes down.** It's the modifier's only if the modifier is held then and some `Mod +` bind uses the input; otherwise the plain binds act, so the pedals, the handbrake and every input with no `Mod +` bind work as usual while the modifier is held. Letting go of the modifier during the press doesn't change it.
- **The modifier taps too.** A plain bind on the modifier's own input acts on release, as a tap, unless an input was pressed in its layer meanwhile.
- **Holds the game knows keep working.** A plain bind on an input with no hold or double tap acts exactly as before, so B held to exit the car (the game's own hold on a Game actions row) still works. Give that input a `Hold:` or `Double:` bind and its Game actions row becomes a 100 ms tap, and the game's hold on it stops working.
- <a id="tap-dance"></a>**A double tap works like a keyboard's tap dance** (QMK, ZMK). The single tap on that input waits until `controls.double_tap_ms` has passed since the press, then pulses. It acts at once if another input is pressed first, as long as an action is bound to that input (or it's the modifier). Pedals, the steering, the H-shifter gates and buttons that were already held never cut the wait short. If the input is still down when the wait ends and has no `Hold:` bind, its single action stays on until release instead of pulsing. With a `Hold:` bind, the hold time decides. Inputs without a double tap aren't delayed.

# G923 buttons

Wheel button numbers are 0-based, as the plugin log prints them, all measured with `task probe` (2026-11-25 and 2026-11-30; [G923](hardware/g923.md#device-map-to-measure)). Other wheels pass the buttons in the same places to the same pad buttons (on a G29 or G923 PlayStation, Cross is A, Circle B, Square X, Triangle Y, Options Menu, Share View and PS RB); each profile's list is on [Wheels](hardware/wheels.md#profiles).

| Wheel button | Pad | In the car (game 2.50 pad bindings) | Elsewhere |
| --- | --- | --- | --- |
| 0 A | A | Handbrake | Dialogue choice 3, confirm, map: track waypoint |
| 1 B | B | Exit vehicle (hold) | Back / cancel, dialogue choice 4 |
| 2 X | X | Horn | Reload, dialogue choice 1, dialogue confirm |
| 3 Y | Y | Draw a weapon (driver combat); switch mounted weapon | Weapon wheel, dialogue choice 2, quick save in the pause menu |
| 6 Menu | Start | — | Hub menu / map |
| 7 View | Back | — | Pause menu |
| 8 RSB | RS | Reverse camera | Map: zoom to pin |
| 9 LSB | LS | Autodrive; camera reset | Map: jump to player |
| 10 Xbox | RB | Radio (`VehicleInsideWheel_Button`), and driver-combat shoot | Pocket radio is D-pad left on foot; RB elsewhere is next tab |
| 18 + | — | Toggles force feedback (the plugin's [kill switch](../design/ffb/safety.md), like Pause; `controls.ffb_toggle`) | same |
| 19 − | — | Toggles the manual gearbox (`gearbox.manual`; `controls.gearbox_toggle`). The [Mod Settings page](settings.md) doesn't follow it: the next change on the page sends the page's value again | same |
| 20 dial clockwise | — | The ignition (`controls.engine_start`, [task 9](../tasks/09-manual-gearbox.md#real-stall)): starts the engine after a manual-gearbox stall or a switch-off, with the clutch in or in neutral; held for 0.7 s with the engine running, switches it off (a click of the dial is too brief for that; a button bound to it can). The game's Engine on/off bind does both too. On the G29 it is the dial press, which is then not A (the handbrake) while driving with the manual gearbox; Cross is | same |
| 21 dial counter-clockwise | — | Unassigned | |
| 22 accept (dial press) | A | Handbrake (`controls.handbrake`) | as A |
| D-pad | D-pad | Left: lights / siren (in VR with CyberpunkVR Port, remapped to Radio `RB` by the VR mod's XInput merge; see [VR compatibility](vr-compatibility.md)). Right: camera. Up: healing item. Down: phone (answer / reject) | Up/down: dialogue choices, menus |
| 4 / 5 paddles | RB / LB, or gears | Gears with the manual gearbox, P/R/N/D with the [PRND automatic](../tasks/09-manual-gearbox.md#prnd-automatic) ([task 9](../tasks/09-manual-gearbox.md)); otherwise RB = radio and driver-combat shoot, LB = aim | Menu tabs |
| External lever | A | Handbrake ([External handbrake](hardware/handbrake.md)) | |
| H-shifter handbrake gate | A | Handbrake, while the H-shifter is in the gate set in `handbrake.gate` ([Settings](settings.md); `input/bind.rs`); the H-shifter then chooses no gears | — (only while driving, out of menus) |

The game's pad bindings come from `r6/config/inputUserMappings.xml` and `inputContexts.xml` (game 2.50; the installed file's pad entries match the unmodded backup).

# Not mapped yet

- **Radio:** the in-car radio is RB, which the paddles take over with the manual gearbox, so the Xbox button is RB too (2026-11-30). Windows Game Bar may also open on the Xbox button; turn its controller shortcut off if it does.
- **Other mod controls** (FFB strength, recenter): only the dial's counter-clockwise turn is left free, but [the modifier, holds and double taps](#tap-hold-double-tap-and-the-modifier) give any button more actions.
- **The dial turns (20 clockwise, 21 counter-clockwise)** are one brief pulse per click. The device thread latches every button read down until the game tick takes it (2026-12-11, `plugin/src/input/latch.rs`), so a click bound to anything counts once, such as the engine start on the clockwise turn; untried in game.
- **Keyboard-only actions:** quick save (F5) has no pad binding outside the pause menu.
- **Bike lean** is on the left stick's Y axis, which the wheel doesn't drive.
- **Aiming and the map cursor** need a stick or the mouse.

# To check in game

- Every pad button above does its game action, and the pad buttons show in the CET window's status line (`pad ...`).
- The prompts stay on the gamepad layout, or at least don't flicker, in direct input mode with the mouse in use.
- Alt-tab with a button held: nothing stays held. Unplugging the wheel: controller 0 goes back to the real pad or none.
- A real Xbox pad still works alongside.
