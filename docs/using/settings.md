---
type: Reference
title: Settings
description: The plugin's settings on the Mod Settings page in the game menu, how they reach the plugin and are saved, and how to add one.
tags: [settings, config, cet, plugin, mod-settings]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-26
---

# In short

- Every setting is on the **Dryverpunk** page of Mod Settings, in the game's main and pause menus. Mod Settings is required; without it the plugin runs on its defaults. Changes apply right away and are saved in `red4ext/plugins/mod_settings/user.ini`.
- Two master switches come first: `general.enabled` (Enable Dryverpunk) and `ffb.enabled` (Enable force feedback).
- The other groups: Wheel, Steering, Input, Force feedback, Force feedback effects, Gearbox, External handbrake, Separate pedals, HUD, VR, Keys and Debug. The [table](#settings) lists every key with its default.
- **No migrations before the first stable release.** While Dryverpunk is a prerelease (`0.x` alphas), a renamed, removed or re-numbered setting or a changed default isn't migrated: a value Mod Settings saved stays, or reads as the nearest valid one. After an upgrade, check the page and reset what changed (the [log](../log.md) lists such changes). Migrations start with the first non-prerelease version.
- For developers: the page is generated from `plugin/src/settings/` ([Adding a setting](#adding-a-setting)).

# How it works

The settings are on the **Dryverpunk** page of [Mod Settings](../references/credits.md) (jackhumbert, MIT; v0.2.32 checked; works on game 2.5) in the game's own menu: Mod Settings, in the main and pause menus. Mod Settings is required; without it the plugin runs on its defaults. Until 2026-11-30 they were in a CET settings window (`settings.lua`, saved in `settings.txt`), which is gone. Values set there aren't carried over.

- **One list.** `plugin/src/settings/schema.rs` has one list, and a macro generates the `Settings` struct and its defaults from it. The page, `redscript/dryverpunk/settings.reds`, is generated from the same list by `task settings:reds`; don't edit it. A test (`settings_reds_is_current`) fails when it's out of date, so `task check` catches a forgotten regeneration.
- **How the page is built.** Each setting is a field of the `DryverpunkSettings` service (Codeware `ScriptableService`) with Mod Settings annotations: the group becomes the category (`category.order` in list order), the label `displayName`, the help `description`. Floats and ints get `min`, `max` and `step` (floats about 1/100 of the range, rounded to a power of ten), bools a switch, and a choice becomes an enum (`DryverpunkInputMode`).
- **Ints that go below zero are shifted.** redscript doesn't accept a negative number as a field default, so every int setting that can be -1 is shifted: the ten "-1 = profile" settings (four axes; the reverse, handbrake, two paddle and two toggle buttons), which default to -1, and `handbrake.axis` (-1 = button). On the page they're shown one higher, so 0 = profile (or button); the page subtracts it again when sending, and their labels and descriptions say so.
- **Keys are key bindings.** A `Key` setting is an `EInputKey` field, which Mod Settings shows as a key binding; the page sends `EnumInt` of it, the Windows virtual-key code for keyboard keys, and the plugin polls that key. A new default key needs its `EInputKey` name in `key_name` in `plugin/src/settings/reds.rs`.
- **Values reach the plugin as text.** The page sends every value as `key=value` lines through `Dryverpunk_SetNativeSettings(text)`: all of them when the service initializes, again when the player is attached (a save loaded; `DryverpunkSettingsResend`), and after each change Mod Settings applies (`OnModSettingsChange`). The resend covers Mod Settings filling in the saved values only after the service registers, which isn't confirmed either way. The plugin clamps each value to its range, skips unknown keys, logs each set that differs from the last (`settings from the Mod Settings page: ...`) and any errors, and reads the settings once at the start of each tick.
- **Saved by Mod Settings** in `red4ext/plugins/mod_settings/user.ini`. Saved values aren't migrated until the first non-prerelease version (see In short).
- **The defaults are the values used before.** Each default equals the constant it replaced.
- **The CET mod reads two settings** from the plugin with `Dryverpunk_Setting(key)` (the value as text, `1`/`0` for a bool): `debug.enabled` for its debug tools, and `gearbox.manual`. The manual gearbox needs the game option `Vehicle/BlockChangeGear`, which only Lua sets: `gearbox.lua` follows the setting each tick, sets the option, and only then turns on the plugin's gearbox (`Dryverpunk_SetManualGearbox`); turning it off clears the option ([task 9](../tasks/09-manual-gearbox.md)). It follows the setting every tick, even while telemetry fails, so turning it off always unblocks the automatic. A block that can't be set (early in loading) is retried once a second, up to 30 times, then given up until the setting changes; the error shows in the Dryverpunk window.
- **FFB effect switches** (`ffb.fx.*`, group "Force feedback effects") turn each `ffb::Category` on or off, for testing effects one at a time (`Settings::ffb_enabled`). On a motorcycle the plugin also turns off [aligning torque](../tasks/08-ffb/08.1-aligning-torque.md) and the front grip buzz, whatever the switches say ([task 8](../tasks/08-ffb.md#result)).

The wheel and the mapping in use (`Dryverpunk_Wheel()`: the profile, the rotation, the axes, the pedal direction, the force sign and the buttons; [Wheels](hardware/wheels.md)) show in the CET Dryverpunk window, which shows only while the CET overlay is open.

To check in game: the page shows with its groups in order; the values the plugin logs at start, or at the latest once a save loads, are the saved ones; a change applies right away; the manual gearbox switch blocks and unblocks the automatic.

# Settings

| Group | Key | Default | Replaces | Meaning |
| --- | --- | --- | --- | --- |
| Wheel | `wheel.rotation_deg` | 0 (profile; anything below 90 counts as 0) | `ffb::WHEEL_HALF_DEG`, the CET export's `WHEEL_ROTATION_DEG` | The wheel's rotation lock to lock, as its driver reports it (G HUB's operating range). |
| Wheel | `wheel.steer_axis`, `throttle_axis`, `brake_axis`, `clutch_axis` | -1 (profile) | the wheel's profile (`src/profile.rs`) | Axis index: 0..7 = X, Y, Z, Rx, Ry, Rz, slider 0, slider 1. |
| Wheel | `wheel.invert_pedals` | off | the fixed direction in `pedal_value` | Flips the profile's pedal direction. |
| Wheel | `wheel.invert_throttle`, `invert_brake`, `invert_clutch` | off | new (2026-12-01) | Flips one pedal, on top of `wheel.invert_pedals`. |
| Wheel | `wheel.clutch_as_brake` | off | new (2026-12-01) | The clutch pedal brakes too (the harder-pressed of the two counts), and the manual gearbox sees no clutch. |
| Wheel | `wheel.invert_force` | off | `wheel::FORCE_SIGN` | Flips the profile's force sign. |
| Wheel | `wheel.shifter_reverse_button`, `wheel.handbrake_button` | -1 (profile) | `SHIFTER_REVERSE_BUTTON`, `wheel_keys::HANDBRAKE_BUTTON` | Button numbers as the plugin log prints them. Gears 1–6 are the six buttons after reverse. The handbrake button holds the pad's A, the game's pad handbrake ([Input mappings](input-mappings.md)). |
| Wheel | `wheel.upshift_button`, `wheel.downshift_button` | -1 (profile; G923 4 and 5) | new | The paddles: gears with the manual gearbox (`gearbox.shift_mode`), else the pad's RB and LB. |
| Wheel | `wheel.ffb_toggle_button`, `wheel.gearbox_toggle_button` | -1 (profile; G923 + 18 and − 19) | new | Each press toggles force feedback (the kill switch, like Pause), or the manual gearbox (`gearbox.manual`; the CET mod follows it and blocks the automatic). Read while the game is focused. The Mod Settings page doesn't show a toggle made with the button, and the next change on the page sends the page's `gearbox.manual` again. |
| Wheel | `wheel.rev_lights_experimental` | off | `rev_lights::update` | The wheel's rev LEDs follow the RPM and blink at the shift point, lit through the Logitech driver (G HUB running; [G923 rev lights](hardware/g923.md#rev-lights)). Passed the force feedback bench test and a drive (2026-12-01). Until 2026-12-01 they were written over HID++, which broke the force feedback; that way, and its setting `wheel.rev_lights_hidpp`, are removed. Mod Settings saves values by the page's field name (`user.ini`), which is why the field is still called `rev_lights_experimental`. |
| Input | `input.mode` | direct | the **Input** cycle button | off or direct ([task 4](../tasks/04-xinput-steering-linearity.md)). An xinput mode (the wheel as Xbox controller 0's stick) was removed on 2026-12-03; a saved xinput reads as direct, and the Mod Settings page may show the old saved value blank until it's set again. |
| Input | `input.game_rumble` | off | new ([08.2](../tasks/08-ffb/08.2-centering.md#high-speed-centering)) | Pass the game's rumble for Xbox controller 0. Off: dropped, because the G923 (Xbox) may turn it into rim torque. On only for a separate gamepad. |
| Input | `input.pad_buttons` | on | `wheel_keys.rs` (Space for the handbrake) | The wheel's buttons and D-pad as Xbox controller 0's buttons, in every input mode ([Input mappings](input-mappings.md)). Off, only the handbrake still goes through. |
| Steering | `steer.range_deg` | 540 | `DIRECT_STEER_RANGE`, `STEER_RANGE` (0.6 of 900°) | Wheel degrees lock to lock that give the car's full lock. Also sets where the soft-lock wall sits ([08.4](../tasks/08-ffb/08.4-soft-lock.md)). |
| Steering | `steer.curve` | 1.0 | `STEER_CURVE_EXP` | Direct mode sends `scaled^(1/curve)` (rescaled past `CENTER_EPSILON` so there is no step jump). Default `1.0` since 2026-12-02 (`startup_tweaks.lua` sets `useAlternativeTurnUpdate = false` to disable the game's squared thumbstick branch; was `1.9` before). Ignored on cars while `vr.match_cabin_lock` is active in VR. A value saved by Mod Settings stays until changed on the page. |
| General | `general.enabled` | on | new | Master switch: off, no force feedback, wheel input, wheel buttons, manual gearbox, HUD, rev lights, handbrake lever, separate pedals or VR overrides (`Settings::effective`). The other settings are kept. The debug tools follow `debug.enabled`. |
| Force feedback | `ffb.enabled` | on | new | Off, no force goes to the wheel (the device thread treats it as killed, like Pause), while steering and pedals still work. |
| Force feedback | `ffb.gain` | 0.8 | `ffb::GAIN` | Master gain on the shaped force. The soft-lock wall and impact jolts aren't scaled by it. |
| Force feedback | `ffb.min_force` | 0.04 | `Conditions::min_force`, `ffb::shape` | 0–0.2. Lifts small forces past the wheel's weak zone; ramps in through center over requests up to 0.04 ([08.9](../tasks/08-ffb/08.9-output-shaping.md)). 0 turns it off. |
| Force feedback | `ffb.engine_buzz` | 1 | new ([08.8](../tasks/08-ffb/08.8-engine-drivetrain.md)) | Engine buzz strength, rising with RPM; 1 = the designed level. Was 0 (off) until 2026-11-30, which looked like a bug next to the Engine buzz on/off switch (on by default). |
| Force feedback | `ffb.shift_kick` | 1 | new ([08.8](../tasks/08-ffb/08.8-engine-drivetrain.md)) | Gear-shift kick strength; 0 = off. |
| Force feedback | `ffb.centering` | 1 | new ([08.2](../tasks/08-ffb/08.2-centering.md#high-speed-centering)) | High-speed centering strength: a pull back to center from the wheel's position above 10 m/s; 0 = off. |
| Force feedback | `ffb.centering_damper` | 1 | new ([08.2](../tasks/08-ffb/08.2-centering.md#high-speed-centering)) | High-speed damper strength: drag against the wheel's speed above 10 m/s, so a released wheel settles instead of swinging; 0 = off, up to 3. |
| Force feedback | `ffb.device_rate` | normal_500 | new ([Update rate](../design/ffb/model.md#update-rate)) | `low_250`, `normal_500` or `high_1000` per second: how often the device thread reads the wheel and sends the force. 250 for slower machines. The tick line in the plugin log shows the thread's busy share and longest send. |
| Force feedback | `ffb.mass_weight` | 0.5 | new ([task 8](../tasks/08-ffb.md#per-car-steering-weight)) | Steering weight by car mass: aligning torque, centering spring, damper and friction scale by (mass / 1,500 kg) to this power, limited to 0.7–1.4 times. 0 = off. Not on motorcycles. |
| Force feedback effects | `ffb.fx.aligning`, `soft_lock`, `impact`, `spring`, `damper`, `friction`, `front_buzz`, `rear_rumble`, `wheelspin`, `thump`, `road`, `stall`, `engine`, `shift`, `limiter`, `centering` | on | `Dryverpunk_SetFfbEnabled` (CET switches) | One switch per FFB effect (`ffb::Category`), for testing them one at a time. |
| Gearbox | `gearbox.manual` | off | the CET switch (`gearbox.lua`) | The H-shifter's gear is written into the transmission and the automatic blocked ([task 9](../tasks/09-manual-gearbox.md)). The CET mod sets the game option; the plugin's gearbox runs once it's set. |
| Gearbox | `gearbox.shift_mode` | both | new | shifter (the H-shifter only), paddles or both. Paddles step R, N, 1, 2, … (N ↔ R only under 1 m/s) with no clutch needed. Both: each move of the H-shifter (neutral too) sets the gear and the paddles go on from there. shifter leaves the paddles as RB/LB. See [task 9](../tasks/09-manual-gearbox.md#paddle-shifting). |
| Gearbox | `gearbox.strict_clutch` | off | `Dryverpunk_SetStrictClutch` | No automatic clutch: braking to a stop in gear without the clutch stalls (mild: the clutch, neutral or releasing the brake ends it), and a gear stalls below its full minimum speed instead of the stall share of it. See [task 9](../tasks/09-manual-gearbox.md). |
| Gearbox | `gearbox.clutch_bite` | 0.5 | `gearbox::CLUTCH_PEDAL` | Clutch pedal travel past which the gear is disengaged. |
| Gearbox | `gearbox.stall_share` | 0.5 | `gearbox::STALL_SHARE` | Without strict clutch, a gear stalls below this share of its minimum speed. |
| Separate pedals | `pedals.enabled`, `pedals.vid`, `pedals.pid` | off, 0 (find by name), 0 (any) | new (2026-12-01) | Throttle, brake and clutch from a separate USB pedal device ([Separate pedals](hardware/wheels.md#separate-pedals)); the Wheel group's axis settings then pick its axes (default X, Y, Z, released at the low end). |
| External handbrake | `handbrake.enabled`, `handbrake.vid`, `handbrake.pid`, `handbrake.axis`, `handbrake.button`, `handbrake.on_at`, `handbrake.invert` | off, 0 (find by name), 0 (any), 0 (X), 0, 0.3, off | new | A standalone USB lever as the game's handbrake ([External handbrake](hardware/handbrake.md)). VID and PID in decimal, as the log prints them; axis -1 reads the button instead. |
| HUD | `hud.wheel` | on (off before 2026-12-03) | new ([task 11](../tasks/11-hud-widgets.md)) | "Show the HUD": the panel in the bottom right of the screen while driving, left of the weapon panel. The top row (the game's autodrive wheel icon turning with the rim, the indicator lights, the gear) is always in it; the key keeps its old name. `hud.ffb` and `hud.drivetrain` were removed 2026-12-01 in the HUD overhaul. |
| HUD | `hud.tach` | on | new | The RPM bars under the top row. |
| HUD | `hud.pedals` | off | new | The clutch, brake and throttle meters. |
| HUD | `hud.cue` | on | new | The name of the vibration cue playing. |
| HUD | `hud.scale` | 1 | new | The widgets' size, 0.5–2. |
| VR | `vr.enabled` | on | new ([VR compatibility](vr-compatibility.md)) | Auto-detect CyberpunkVR Port and apply VR compatibility (focus handling, VR menu [safety gate](../design/ffb/safety.md), steering-curve suppression). |
| VR | `vr.allow_unfocused` | on | new | In VR, keep wheel steering, pedals, gearbox, buttons and FFB active while the OpenXR session is active even if the desktop mirror window loses focus. Desktop hotkeys (`F6`/`Pause`) still require desktop focus. |
| VR | `vr.suppress_hand_steering` | on | new | Suppress `CyberpunkVR_WheelRoadCurve` while the wheel is active (restored on disable/unload) and hold `TurnX` at center in Direct mode while no weapon is drawn so VR hand-grab input doesn't fight the wheel. |
| VR | `vr.match_cabin_lock` | off | new ([task 7](../tasks/07-ingame-wheel-lock-to-lock.md)) | While VR stereo is active on a car, override `steer.range_deg` to `325°` (±162.5°) and invert CyberpunkVR Port's cabin wheel cubic (`112.375·n + 50.125·n³`) so the in-game steering wheel matches your physical wheel 1:1 with no center jump. |
| VR | `vr.hide_hud` | off | new | Automatically hide Dryverpunk's HUD widgets while VR stereo is active. |
| VR | `vr.hud_dash` | on | new ([VR compatibility](vr-compatibility.md)) | While VR stereo is active (and `vr.hide_hud` is off), mount the Dryverpunk HUD as a true 3D `WorldWidgetComponent` panel attached directly to the vehicle's dash (via CyberpunkVR Port) so it rides rigidly with the car inside your field of view. If it hasn't mounted after 600 frames (a VR Port build without the spawn natives, or a template that won't load), the flat HUD shows instead until you leave the car. |
| VR | `vr.hud_right`, `vr.hud_up`, `vr.hud_forward` | 0.0, 0.0, 0.0 m | new | Fine vehicle-local adjustment (meters; positive = right / up / forward) added to the car's default 3D VR dash mount (fallback `(-0.25, 0.0, 0.0)` m from the `steering_wheel` slot). |
| Keys | `keys.record`, `keys.ffb_kill`, `keys.gearbox_toggle` | F6, Pause, none | new (2026-12-03) | Keyboard keys, set by pressing a key on the page (an `EInputKey` key binding). Record starts and stops recording (debug tools only); FFB on/off is the [kill switch](../design/ffb/safety.md); gearbox on/off toggles `gearbox.manual` like the wheel's button. They work only with the game's window in front, also in VR. The plugin gets the key's code, which for keyboard keys is the Windows virtual-key code; a pad or mouse binding counts as none. **A key with a default can't be cleared:** Mod Settings' clear action restores the default (F6, Pause), so only the gearbox key can be set back to none. To take a default key out of use, bind it to a key you never press. |
| Debug | `debug.enabled` | off | new | The developer tools. Off, the CET Dryverpunk window shows only the version, the plugin status, the wheel and where the settings are, without the debug tools and the export telemetry section; F6 (recording the CSV and the [memory scan](../internals/memory-scan.md)) does nothing, and a running CSV, memory scan or poke is stopped; no `triage.txt` lines or `wheel-presets-*.txt` files are written; the CET mod reads only what the plugin and the gearbox need (blackboard gear and RPM, the full lock, the gear table, the RPM range). Pause (FFB kill) works either way. |

FFB tuning is paused (2026-11-26). The master gain and the strengths of the newer cues (engine buzz, shift kick) are settings; the other FFB constants stay in `src/ffb/` until tuning resumes.

# Adding a setting

1. Add a line to the `settings!` list in `plugin/src/settings/schema.rs`. It needs the field, kind, range, default, key, group, label and help. A new group name becomes a new category on the page.
2. Read it in the plugin from the tick's `settings` value (`settings::get()`).
3. Run `task settings:reds` to regenerate the Mod Settings page (`task check` fails until you do).
4. Add it to the table above.
