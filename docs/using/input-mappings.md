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

They act only while driving the car, out of menus. The plugin log has a line for each press with what the script did, such as `vehicle action: high_beams: headlights high beams`. The light toggles' state is kept per car by the script (`DryverpunkVehicleLights`); the game keeps none for them. They start unset, since the wheel's buttons are Game actions by default; a Vehicle bind on a button the pad also passes acts twice (the horn) or cycles twice (the lights) until that Game actions row is unset. None of them is tried in game yet; the calls come from [NativeDB](../references/game-api/nativedb.md#vehicle-lights).

# G923 buttons

Wheel button numbers are 0-based, as the plugin log prints them, all measured with `task probe` (2026-11-25 and 2026-11-30; [G923](hardware/g923.md#device-map-to-measure)). Other wheels pass the buttons in the same places to the same pad buttons (on a G29 or G923 PlayStation, Cross is A, Circle B, Square X, Triangle Y, Options Menu, Share View and PS RB); each profile's list is on [Wheels](hardware/wheels.md#profiles).

| Wheel button | Pad | In the car (game 2.5 pad bindings) | Elsewhere |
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
| 20 / 21 dial turns | — | Unassigned | |
| 22 accept (dial press) | A | Handbrake (`controls.handbrake`) | as A |
| D-pad | D-pad | Left: lights / siren (in VR with CyberpunkVR Port, remapped to Radio `RB` by the VR mod's XInput merge; see [VR compatibility](vr-compatibility.md)). Right: camera. Up: healing item. Down: phone (answer / reject) | Up/down: dialogue choices, menus |
| 4 / 5 paddles | RB / LB, or gears | Gears with the manual gearbox ([task 9](../tasks/09-manual-gearbox.md)); otherwise RB = radio and driver-combat shoot, LB = aim | Menu tabs |
| External lever | A | Handbrake ([External handbrake](hardware/handbrake.md)) | |
| H-shifter handbrake gate | A | Handbrake, while the H-shifter is in the gate set in `handbrake.gate` ([Settings](settings.md); `input/bind.rs`); the H-shifter then chooses no gears | — (only while driving, out of menus) |

The game's pad bindings come from `r6/config/inputUserMappings.xml` and `inputContexts.xml` (game 2.5; the installed file's pad entries match the unmodded backup).

# Not mapped yet

- **Radio:** the in-car radio is RB, which the paddles take over with the manual gearbox, so the Xbox button is RB too (2026-11-30). Windows Game Bar may also open on the Xbox button; turn its controller shortcut off if it does.
- **Other mod controls** (FFB strength, recenter): only the dial turns are left free. More would need a shift layer (hold one button to give the others a second action).
- **The dial turns (20 clockwise, 21 counter-clockwise)** are one brief pulse per click. The device thread latches every button read down until the game tick takes it (2026-12-11, `plugin/src/input/latch.rs`), so a click bound to anything counts once; untried in game.
- **Keyboard-only actions:** quick save (F5) has no pad binding outside the pause menu.
- **Bike lean** is on the left stick's Y axis, which the wheel doesn't drive.
- **Aiming and the map cursor** need a stick or the mouse.

# To check in game

- Every pad button above does its game action, and the pad buttons show in the CET window's status line (`pad ...`).
- The prompts stay on the gamepad layout, or at least don't flicker, in direct input mode with the mouse in use.
- Alt-tab with a button held: nothing stays held. Unplugging the wheel: controller 0 goes back to the real pad or none.
- A real Xbox pad still works alongside.
