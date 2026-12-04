---
type: Hardware Reference
diataxis: [how-to, reference]
title: Wheels
description: Wheel profiles, the generic fallback for unknown wheels, the settings that override a profile, and how to add a wheel.
tags: [hardware, wheels, profiles, directinput]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-26
---

# Status

Groundwork. Only the [G923](g923.md) has been tested. Other wheels use a generic profile, which is a guess, and the settings can correct it.

# Profiles

A profile (`src/profile.rs`, `WheelProfile`) holds what differs between wheels:

| Field | G923 | Generic |
| --- | --- | --- |
| Match | `046D:C26E` | any other force-feedback controller of DirectInput type "driving" |
| Rotation lock to lock | 900° | 900° |
| Force sign (our positive = push right, times this = DirectInput magnitude) | -1 | +1 |
| Steering, throttle, brake, clutch axes | X, Y, Rz, slider 0 | X, Y, Rz, slider 0 |
| Pedals released at | +max | +max |
| Shifter reverse button (gears 1–6 follow it) | 11 | none |
| Handbrake button | 22 | none |
| Paddles (up, down) | 4, 5 | none |
| FFB toggle, [manual gearbox](../../tasks/09-manual-gearbox.md) toggle | 18 (+), 19 (−) | none |
| Pad pass-through ([Input mappings](../input-mappings.md)) | A, B, X, Y, Menu, View, RSB, LSB (0–3, 6–9), accept (22) as A, Xbox (10) as RB (radio) | none (D-pad only) |

Other Logitech wheels (G29, G920, G27...) get a vendor-wide **Logitech** profile with the G923's values, which is how every Logitech wheel was driven before profiles; unverified.

`Wheel::open` (`src/directinput/wheel.rs`) opens an attached force-feedback controller that matches a profile, else the first one DirectInput reports as a driving device (a wheel). Force-feedback joysticks and gamepads aren't opened: they would be taken over in exclusive mode and read with the wheel mapping. `Wheel::profile()` returns the profile it matched. `task probe -- --list` lists the attached controllers with the profile each would get.

# Overrides

Every profile value can be overridden in the [settings](../settings.md) page's **Wheel** group: the rotation, each axis, the shifter reverse, handbrake and paddle buttons, and inversions of the pedal direction (all pedals, or one at a time) and the force sign. **Clutch pedal brakes** (`wheel.clutch_as_brake`) makes the clutch pedal brake too (the harder-pressed of the two counts) and takes it away from the manual gearbox, for pedal sets where the clutch is the softer pedal. A value of -1 (shown as 0 on the page; or under 90 for the rotation, up to 3,600 for direct-drive wheels) keeps the profile's value. Each tick the plugin resolves the profile plus the overrides into one mapping (`Mapping` in `plugin/src/tick/mapping.rs`). The CET Dryverpunk window shows that mapping (`Dryverpunk_Wheel()`).

The steering range (`steer.range_deg`) is in wheel degrees, so it works out to the same physical rotation on wheels with different rotations.

# Adding a wheel

1. Run `task probe` with the wheel attached. Note its VID:PID, which axis moves with the wheel and each pedal, whether the pedals read +1 or -1 when released, and the button numbers of the shifter and of a button for the handbrake.
2. Hold the right arrow key in the probe. If the wheel turns left, its force sign is the opposite of the generic profile's.
3. Add a `WheelProfile` to `PROFILES` in `src/profile.rs` and a page under `docs/using/hardware/`.

Until then, the Wheel settings can do the same in game.

# Separate pedals

Pedals on their own USB device (for example a Moza or Fanatec pedal set next to a Logitech wheel), added 2026-12-01 after [Direct Wheel](../../references/direct-wheel-comparison.md), which has the same feature. Not yet checked with real pedals.

- **Turn on** `pedals.enabled` (group "Separate pedals"). The plugin opens the first game controller without force feedback whose name contains "pedal", or the one with `pedals.vid` (and `pedals.pid`, if set), in decimal as the plugin log lists them. It's opened non-exclusively (`InputDevice`, as for the [external handbrake](handbrake.md)), read once per game frame (`plugin/src/input/pedals.rs`), and reopened every few seconds if it's unplugged.
- **Axes:** while the pedal device is in use, the Wheel group's throttle, brake and clutch axis settings pick its axes, which default to X, Y and Z. The pedals count as released at the low end of the axis (most standalone pedals); **Invert pedals** and the per-pedal inversions flip that. The steering stays on the wheel.
- **Until it's found**, and if it's unplugged, the wheel's own pedal axes are used. The CET Dryverpunk window shows the mapping in use ("on the pedal device: ...") and the overlay's `pedals` field shows the device or "searching".

# Not covered yet

- Wheel-specific FFB quirks, such as the G923's minimum-force offset, are tuned for the G923; the minimum force is a setting (`ffb.min_force`), not a per-profile value.
- A wheel without a shifter or paddles has no gear input. The manual gearbox needs the H-shifter or two buttons set as paddles (`gearbox.shift_mode`).
- A shifter on its own USB device isn't supported; the plugin reads the shifter only from the wheel device.
