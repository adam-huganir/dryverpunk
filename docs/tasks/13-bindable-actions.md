---
type: Task
title: "Task 13: Bindable actions"
description: "Can every game action a wheel button gives (horn, lights, exit, camera, radio, ...) be a bind, along with Dryverpunk's own toggles, and can a brief dial click always count?"
tags: [task, input, binds, buttons, xinput, settings]
status: draft
task_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-11
---

# Question

Can every game action a wheel button gives (horn, lights, exit, camera, radio, ...) be bound like the [device binds](12-device-binds.md), on any button or key, along with Dryverpunk's own toggles, and can a brief button pulse such as the G923's dial click always count?

# Background

After [task 12](12-device-binds.md) every Dryverpunk input was a bind, but the wheel buttons the game itself uses reached it through a fixed list in each wheel profile (`WheelProfile::pad_buttons`): wheel X as the pad's X (the horn in the car), the D-pad as the pad's D-pad (lights), B as B (exit, held). They couldn't be moved or unset; `input.pad_buttons` only turned all of them off. The owner asked (2026-12-11) for every wheel button to be customizable: the game's actions as named binds, and Dryverpunk-only actions (engine start, HUD on/off, strict clutch on/off). Decided with the owner: rows named by the in-car action that press the game's pad button for it (so the game's context mapping and hold/tap stay), defaulting to the wheel's own buttons; and a latch for the dial's brief pulses.

# Findings

- **Game actions** (`pad.*`, Main page): one bind row per pad button, labelled with its button and what it does (first named by the in-car action; renamed once the Vehicle binds took the car's own controls) ([Input mappings](../using/input-mappings.md), [Settings](../using/settings.md)). Profile is the first wheel button the profile's `pad_buttons` table passes to that pad button, and the wheel's D-pad for the D-pad rows (`tick::mapping::profile_pad`), so a wheel with a profile behaves as before. A row takes any button, POV direction or key, or can be unset; the held rows become pad bits in `Probe::pad_buttons` (`crates/plugin/src/input/pad_buttons.rs`). Since `Tick::held` reads nothing while a row listens, pressing B to bind it no longer goes back a screen.
- **Toggles:** `controls.hud_toggle` flips `hud.wheel`; `controls.strict_clutch_toggle` flips `gearbox.strict_clutch` while the manual gearbox is on. Both are in `Probe::actions` with recording markers (`hud_key`, `strict_clutch_key`).
- **Vehicle binds** (owner, 2026-12-11: the vehicle-specific actions as direct binds; unset by default, decided with the owner, so the pad rows keep the wheel's buttons): `vehicle.*` rows call the game's vehicle functions from redscript (`redscript/dryverpunk/vehicle_actions.reds`) on each press and release, while driving and out of menus: engine on/off, horn, headlights, high beams, left and right blinker, hazards, interior and utility light, radio on/off and next station ([Input mappings](../using/input-mappings.md#vehicle-binds)). The blinkers, hazards, interior and utility light have no player control in the game. A test checks that the script handles every action name (`VEHICLE_ACTIONS`). First drive (owner, 2026-12-11): the blinkers and hazards only went on and off, without flashing, and high beams looked the same as the headlights in one car. In scripts `vehicleELightType` counts 0 to 8, not the RTTI dump's bits, so the blinker built from a number was the wrong light, and no game script passes `ToggleLights`' `loop`; the blinkers now flash on a timer, lights are always named, and the script reports what it did (the headlight mode reached) for the plugin log.
- **Review fixes** (2026-12-11, before any drive of them):
  - The input pressed to bind a row stays quiet until it's let go (`Probe::just_bound`): the row stops listening as the press is caught, so B pressed to bind a row went to the game a tick later and could close the page before Apply.
  - A Game actions row at Profile also takes the profile table's other buttons for its pad button (`Mapping::pad_inputs`), so the G923's accept button is A again even with the Handbrake row moved.
  - Pad binds on keys or other devices reach the game with no wheel read (`Mapping::pad_off_wheel`).
  - In the script: one blink chain at a time (a counter retires the old one, which switching blinkers within a flash left running); the horn stops on the car it started on, also once the player has left it; moving to another car turns the interior and utility lights toggled on the old one off.
- **Engine start** belongs to the real stall ([#66](https://github.com/adam-huganir/dryverpunk/pull/66), `wheel.engine_start_button` and `keys.engine_start`): #66, landing second, turned those two into one `controls.engine_start` bind (2026-12-17), defaulting to the profile's start button (the G923's dial clockwise), read on a press like the other actions ([task 9](09-manual-gearbox.md#real-stall)).
- **Latch** (`crates/plugin/src/input/latch.rs`): the wheel thread (500/s) and the devices' thread keep every button read down until the game tick takes the state, so a pulse between two ticks is held for one tick and acts once.

# Result

Pending: unit tests (the rows' profile values, any input on a row, the latch) and a redscript compile pass; nothing tried in game yet ([In-game checks](../contributing/in-game-checks.md#bindable-actions)).
