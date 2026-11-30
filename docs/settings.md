---
type: Reference
title: Settings
description: The settings in the CET settings window, how they reach the plugin and are saved, and how to add one.
tags: [settings, config, cet, plugin]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-26
---

# How it works

The **Dryverpunk settings** CET window (`cet/dryverpunk/settings.lua`) is where the plugin is configured. It replaces the earlier plan of a TOML file with hot reload. Open it with the **Settings...** button in the Dryverpunk window or the "Toggle Dryverpunk settings" binding.

- **The plugin defines the settings.** `plugin/src/settings.rs` has one list, and a macro generates three things from it: the `Settings` struct, its defaults and the schema. The window reads the schema (`Dryverpunk_SettingsSchema()`, one line per setting: `key|group|label|kind|default|min|max|choices|help`) and builds a control for each setting, grouped. Floats get a slider, ints an input box, bools a checkbox and choices a combo box. The help text shows on hover, and each group has a **Defaults** button.
- **Values go to the plugin as text.** The window sends every value as `key=value` lines (`Dryverpunk_SetSettings(text)`) once the schema arrives and again on each change. The plugin clamps each value to its range, skips unknown keys and returns the errors, which the window shows. The plugin reads the settings once at the start of each tick.
- **The defaults are the values used before.** Each default equals the constant it replaced, so without the CET mod the plugin behaves as it did before.
- **Saved in `settings.txt`** in the CET mod folder, one `key=value` line each. A file is written at most once a second while values change (slider drags) and again on shutdown, to `settings.txt.tmp` first and then moved over the old file, so a crash mid-save can't truncate it (if only the `.tmp` survives, it is read at start). A failed save is retried after a second. Lines this version doesn't know are kept.

The window also holds two things that aren't plugin settings:

- The **manual gearbox** switch ([task 9](tasks/09-manual-gearbox.md)) sets a game option from Lua, so it stays in `gearbox.lua`. It's saved as `gearbox.manual`. When saved on, it's turned back on at start and retried each tick for about 10 s if the game option can't be set yet; the saved choice only changes when you use the switch. Turning it off sets `Vehicle/BlockChangeGear` back to false.
- The **FFB category** on/off switches (`ffb::Category`), for testing effects one at a time. They're saved by label (`label=0|1`), and the bitmask goes to the plugin every tick (`Dryverpunk_SetFfbEnabled`). On a motorcycle the plugin also turns off aligning torque and the front grip buzz, whatever the switches say ([task 8](tasks/08-ffb.md#result)).

The top of the window shows the detected wheel and the mapping in use (`Dryverpunk_Wheel()`): the profile, the rotation, the axes, the pedal direction, the force sign and the buttons ([Wheels](hardware/wheels.md)).

# Settings

| Group | Key | Default | Replaces | Meaning |
| --- | --- | --- | --- | --- |
| Wheel | `wheel.rotation_deg` | 0 (profile; anything below 90 counts as 0) | `ffb::WHEEL_HALF_DEG`, the CET export's `WHEEL_ROTATION_DEG` | The wheel's rotation lock to lock, as its driver reports it (G HUB's operating range). |
| Wheel | `wheel.steer_axis`, `throttle_axis`, `brake_axis`, `clutch_axis` | -1 (profile) | `STEER_AXIS` and the others in `lib.rs` | Axis index: 0..7 = X, Y, Z, Rx, Ry, Rz, slider 0, slider 1. |
| Wheel | `wheel.invert_pedals` | off | the fixed direction in `pedal_value` | Flips the profile's pedal direction. |
| Wheel | `wheel.invert_force` | off | `wheel::FORCE_SIGN` | Flips the profile's force sign. |
| Wheel | `wheel.shifter_reverse_button`, `wheel.handbrake_button` | -1 (profile) | `SHIFTER_REVERSE_BUTTON`, `wheel_keys::HANDBRAKE_BUTTON` | Button numbers as the plugin log prints them. Gears 1–6 are the six buttons after reverse. |
| Wheel | `wheel.rev_lights` | on | `rev_lights::update` | The G923 (Xbox) rev LEDs follow the RPM: dark below 60% of the range, all lit at 93%, blinking above ([G923 rev lights](hardware/g923.md#rev-lights)). Turn off if G HUB fights it. |
| Input | `input.mode` | direct | the **Input** cycle button | off, xinput or direct ([task 4](tasks/04-xinput-steering-linearity.md)). |
| Steering | `steer.range_deg` | 540 | `DIRECT_STEER_RANGE`, `STEER_RANGE` (0.6 of 900°) | Wheel degrees lock to lock that give the car's full lock. Also sets where the soft-lock wall sits ([08.4](tasks/08-ffb/08.4-soft-lock.md)). |
| Steering | `steer.curve` | 1.4 | `STEER_CURVE_EXP` | Direct mode sends wheel^(1/curve). |
| Steering | `steer.xinput_deadzone` | 0.24 | `GAME_STICK_DEADZONE` | XInput mode only: the game's stick deadzone that the smallest wheel movement skips past. |
| Force feedback | `ffb.gain` | 0.8 | `ffb::GAIN` | Master gain on the shaped force. The soft-lock wall and impact jolts aren't scaled by it. |
| Force feedback | `ffb.min_force` | 0.04 | `Conditions::min_force`, `ffb::shape` | 0–0.2. Lifts small forces past the wheel's weak zone; ramps in through center over requests up to 0.04 ([08.9](tasks/08-ffb/08.9-output-shaping.md)). 0 turns it off. |
| Force feedback | `ffb.engine_buzz` | 1 | new ([08.8](tasks/08-ffb/08.8-engine-drivetrain.md)) | Engine buzz strength, rising with RPM; 1 = the designed level. Was 0 (off) until 2026-11-30, which looked like a bug next to the Engine buzz on/off switch (on by default). |
| Force feedback | `ffb.shift_kick` | 1 | new ([08.8](tasks/08-ffb/08.8-engine-drivetrain.md)) | Gear-shift kick strength; 0 = off. |
| Gearbox | `gearbox.strict_clutch` | off | `Dryverpunk_SetStrictClutch` | No automatic clutch: braking to a stop in gear without the clutch stalls (mild: the clutch, neutral or releasing the brake ends it), and a gear stalls below its full minimum speed instead of the stall share of it. See [task 9](tasks/09-manual-gearbox.md). |
| Gearbox | `gearbox.clutch_bite` | 0.5 | `gearbox::CLUTCH_PEDAL` | Clutch pedal travel past which the gear is disengaged. |
| Gearbox | `gearbox.stall_share` | 0.5 | `gearbox::STALL_SHARE` | Without strict clutch, a gear stalls below this share of its minimum speed. |
| HUD | `hud.ffb`, `hud.drivetrain`, `hud.wheel` | on | new ([task 11](tasks/11-hud-widgets.md)) | The in-game widgets while driving: the FFB meter, the drivetrain panel and the steering wheel. |
| HUD | `hud.scale` | 1 | new | The widgets' size, 0.5–2. |
| Debug | `debug.enabled` | off | new | The developer tools. Off, the Dryverpunk window shows only the version, the plugin status and the Settings button; the export telemetry window is hidden; F6 (recording the CSV and the memory scan) does nothing, and a running CSV, memory scan or poke is stopped; no `triage.txt` lines or `wheel-presets-*.txt` files are written; the CET mod reads only what the plugin and the gearbox need (blackboard gear and RPM, the full lock, the gear table, the RPM range). F8 (FFB kill) and F10/F11 (test push) work either way. |

FFB tuning is paused (2026-11-26). The master gain and the strengths of the newer cues (engine buzz, shift kick) are settings; the other FFB constants stay in `plugin/src/ffb.rs` until tuning resumes.

# Adding a setting

1. Add a line to the `settings!` list in `plugin/src/settings.rs`. It needs the field, kind, range, default, key, group, label and help. A new group name becomes a new header in the window.
2. Read it in the plugin from the tick's `settings` value (`settings::get()`).
3. Add it to the table above.

The window needs no change.
