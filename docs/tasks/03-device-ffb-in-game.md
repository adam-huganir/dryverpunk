---
type: Task
title: "Task 3: Device and FFB in game"
description: Can the plugin open the G923 and play FFB from inside the game?
tags: [task, g923, ffb, directinput, sdl3]
status: stable
task_result: pass
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Question

Can the plugin open the [G923](../using/hardware/g923.md) and play force feedback from inside the game process?

# Pass

SDL3 or DirectInput8 plays a constant force on a key press while the game has focus.

# If it fails

Try exclusive vs non-exclusive cooperative level, and the game's window handle.

# Approach

Raw DirectInput8 through the `windows` crate, not SDL3. It's pure Rust with no extra DLL inside the game process, and it's the same API the plugin will call. The device layer is `crates/core/src/directinput/`:

- Finds the first Logitech (VID `046D`) force-feedback game controller. (Since 2026-11-27: a force-feedback controller with a known [wheel profile](../using/hardware/wheels.md), else one DirectInput calls a wheel.)
- Defines its own data format (6 axes, 2 sliders, 4 POVs, 128 buttons), because the `windows` crate doesn't expose `c_dfDIJoystick2`.
- Sets every axis range to -32768..32767 and turns off the device's built-in autocenter spring.
- Opens with `DISCL_EXCLUSIVE | DISCL_BACKGROUND`, which force feedback requires.
- Runs one infinite constant-force effect on the X axis and updates its magnitude.
- Stops and unloads every effect on drop.

Two steps:

1. **Outside the game:** `task probe` (`cargo run --example ffb_probe`) opens the wheel with a hidden window, prints live axes and buttons, and pushes the wheel while Left/Right is held. Up/Down changes the level, capped at 50%. Esc quits.
2. **Inside the game:** the same `Wheel` opened from the RED4ext plugin with the game's window handle. That needs the plugin shell from [task 2](02-plugin-language.md).

# Result

**Pass.**

- **Outside the game: pass.** The user reports that everything registers correctly in `task probe`: steering, pedals, shifter and the arrow-key force (2026-11-24).
- **Inside the game: pass** (2026-11-24, game 2.50, wheel and shifter connected, pedals not). The plugin (`crates/plugin/src/tick/`) found the game window and opened the wheel with it about 30 s after load. Steering and buttons came through, and the test key pushed the wheel; the user confirmed it by feel. Force was released when the game exited.
- **Test keys:** **F10** pushes left and **F11** pushes right, at 25%. They were F9/F10 in the first session, but F9 is quick load in the game. Force is zero unless a key is held with the game focused.

# Findings

- **Known issue** (code review, 2026-11-24): if the wheel is unplugged mid-session, `poll` fails every tick but `Wheel` stays open. The plugin logs an error every frame and never reopens the device. Plugging it back in needs a game restart. Fix later: drop the wheel on a poll error so the 5 s reopen path runs, and log only on state changes.
- `046D:C26E` "G923 Racing Wheel for Xbox One and PC", force feedback reported (`ffb_probe --list`, 2026-11-24). Also attached: a Keychron Link receiver (`3434:D030`, no force feedback), which the VID match skips.
- Force direction (2026-11-30: the effect's direction was 0, which DirectInput leaves undefined on one axis; it's now magnitude ≥ 0 plus direction ±1, with the same result. The drift first blamed on the sign was the rev lights, see [08.2](08-ffb/08.2-centering.md#high-speed-centering)): on the G923, a negative DirectInput constant-force magnitude on X turns the wheel right (F10 sent -0.25 and turned it right, 2026-11-24). `Wheel::set_force` flips the sign (`FORCE_SIGN`, since 2026-11-26 the G923 profile's force sign, [Wheels](../using/hardware/wheels.md)) so positive means push right. The steering axis reads positive when the wheel is turned right: confirmed by driving in task 4, where the wheel value is passed on as TurnX (right positive).
- Game window: class `W2ViewportClass`, the first visible, unowned top-level window of the process.
- Cooperative level that works in the game: `DISCL_EXCLUSIVE | DISCL_BACKGROUND` with that window. Background mode keeps the device acquired when the game loses focus, so the plugin must zero force itself when unfocused. It already does this for the test keys; [Safety rules](../design/ffb/safety.md) require it in general.
- Disconnected pedals: once the device reports, the Y, Rz and slider 0 axes sit at +1.00. With the pedals connected they are throttle (Y) and brake (Rz), at +1.00 when released (confirmed in [task 4](04-xinput-steering-linearity.md)); the clutch on slider 0 is still assumed.
- Shifter: R = button 11, gears 1–6 = buttons 12–17 (mapped by the user, 2026-11-24). The other buttons seen (7, 8, 19, 22) are on the wheel.
- Before the first input event, every axis reads 0.
