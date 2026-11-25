---
type: Task
title: "Task 3: Device and FFB in game"
description: Can the plugin open the G923 and play FFB from inside the game?
tags: [task, g923, ffb, directinput, sdl3]
status: draft
task_result: partial
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Question

Can the plugin open the [G923](../hardware/g923.md) and play force feedback from inside the game process?

# Pass

SDL3 or DirectInput8 plays a constant force on a key press while the game has focus.

# If it fails

Try exclusive vs non-exclusive cooperative level, and the game's window handle.

# Approach

Raw DirectInput8 through the `windows` crate, not SDL3. It's pure Rust with no extra DLL inside the game process, and it's the same API the plugin will call. The device layer is `src/wheel.rs`:

- Finds the first Logitech (VID `046D`) force-feedback game controller.
- Defines its own data format (6 axes, 2 sliders, 4 POVs, 128 buttons), because the `windows` crate doesn't expose `c_dfDIJoystick2`.
- Sets every axis range to -32768..32767 and turns off the device's built-in autocenter spring.
- Opens with `DISCL_EXCLUSIVE | DISCL_BACKGROUND`, which force feedback requires.
- Runs one infinite constant-force effect on the X axis and updates its magnitude.
- Stops and unloads every effect on drop.

Two steps:

1. **Outside the game:** `task probe` (`cargo run --example ffb_probe`) opens the wheel with a hidden window, prints live axes and buttons, and pushes the wheel while Left/Right is held. Up/Down changes the level, capped at 50%. Esc quits.
2. **Inside the game:** the same `Wheel` opened from the RED4ext plugin with the game's window handle. That needs the plugin shell from [task 2](02-plugin-language.md).

# Result

Partial.

- **Outside the game: pass.** The user reports that everything registers correctly in `task probe`: steering, pedals, shifter and the arrow-key force (2026-11-24).
- **Inside the game:** ready to test. The plugin (`plugin/src/lib.rs`) finds the game's main window (the first visible, unowned top-level window of the process) and opens the wheel with it. It logs axes and buttons once a second and pushes the wheel 25% left or right while **F9** or **F10** is held with the game focused. Force is zero otherwise, and every effect is released when the `Running` state exits or the plugin unloads.

# Findings

- `046D:C26E` "G923 Racing Wheel for Xbox One and PC", force feedback reported (`ffb_probe --list`, 2026-11-24). Also attached: a Keychron Link receiver (`3434:D030`, no force feedback), which the VID match skips.
- Axis indices and shifter button indices (copy into [G923](../hardware/g923.md#device-map-to-measure)):
- Does the force push in the expected direction (positive = right)?
- Cooperative level that works in the game:
