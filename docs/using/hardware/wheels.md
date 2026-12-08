---
type: Hardware Reference
title: Wheels
description: Wheel profiles, the generic fallback for unknown wheels, the settings that override a profile, and how to add a wheel.
tags: [hardware, wheels, profiles, directinput]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-05
---

# Status

Groundwork. Only the [G923](g923.md) has been tested. Other wheels get a profile built from outside sources ([Wheel references](../../references/wheels.md)), marked unverified, or the generic profile, which is a guess. The settings can correct either.

# Profiles

A profile (`src/profile/`, `WheelProfile`, one file per vendor) holds what differs between wheels. Each one matches a vendor ID and either a list of product IDs (one model's IDs in its different modes) or any product of the vendor. A profile not measured on the device is marked unverified (`verified: false`). The plugin log, the CET Dryverpunk window and `task probe -- --list` add "(unverified)" to its name.

| Field | G923 (verified) | Generic |
| --- | --- | --- |
| Match | `046D:C26E` | any other force-feedback controller of DirectInput type "driving" (0x16) or "first person" (0x18) |
| Rotation lock to lock | 900° | 900° |
| Force sign (our positive = push right, times this = DirectInput magnitude) | -1 | +1 |
| Steering, throttle, brake, clutch axes | X, Y, Rz, slider 0 | X, Y, Rz, slider 0 |
| Pedals released at | +max | +max |
| Shifter reverse, 1st gear (gears 2–6 follow 1st) | 11, 12 | none |
| Handbrake button | 22 | none |
| Paddles (up, down) | 4, 5 | none |
| FFB toggle, [manual gearbox](../../tasks/09-manual-gearbox.md) toggle | 18 (+), 19 (−) | none |
| Pad pass-through ([Input mappings](../input-mappings.md)) | A, B, X, Y, Menu, View, RSB, LSB (0–3, 6–9), accept (22) as A, Xbox (10) as RB (radio) | none (D-pad only) |
| Rev lights | Logitech driver escape | none |

Unverified profiles, from the [Wheel references](../../references/wheels.md) (the force sign is the first thing to check on each, see [Adding hardware support](../../contributing/hardware.md#measure-the-device)):

| Profile | Match | Differs from the G923 |
| --- | --- | --- |
| Logitech G920 | `046D:C262` | No + / − or dial: no handbrake or toggle buttons. Pad: A, B, X, Y, Menu, View, RSB, LSB, Xbox as RB. |
| Logitech G29 / G923 PlayStation | `046D:C24F`, `C260`, `C266` | Shifter 1st–6th on 12–17 and reverse **after** them on 18. Handbrake: dial press (23). + (19) toggles FFB, − (20) the manual gearbox. Pad: Cross A, Circle B, Square X, Triangle Y, Options Menu, Share View, R3, L3, dial press as A, PS (24) as RB. |
| Logitech G25 / G27 | `046D:C299`, `C29B` | Clutch on slider 1. No shifter (the sources disagree on its buttons: set it with the shifter settings), handbrake, toggles or pad buttons. |
| Logitech wheel (G923 values) | any other `046D` product (Driving Force GT, MOMO...) | Nothing: the G923's values, as every Logitech wheel got before there were per-model profiles. |
| Moza wheel base | `346E`: R3 `0005`/`0015`, R5 `0004`/`0014`, R9 `0002`/`0012`, R12 `0006`/`0016`, R16 / R21 / R25 Ultra `0000`/`0010` | Force sign +1. Throttle Z, brake Rz, no clutch, pedals released at the low end (a guess). Paddles 12 / 13. No shifter, handbrake, toggles, pad buttons or rev lights. The rotation is Pit House's maximum steering angle: the profile says 900°, so set Pit House to 900°, or `wheel.rotation_deg` to Pit House's angle. Moza's pedals, shifters and handbrakes share the vendor ID and don't match. |

`Wheel::open` (`src/directinput/wheel.rs`) opens an attached force-feedback controller that matches a profile, else the first one DirectInput types as "driving" or "first person" (`DeviceInfo::wheel_type`). Moza bases report "first person", not "driving". Force-feedback joysticks and gamepads aren't opened: they would be taken over in exclusive mode and read with the wheel mapping. `Wheel::profile()` returns the profile it matched. `task probe -- --list` lists the attached controllers with their DirectInput type and the profile each would get, and the plugin log lists them with their type.

Rev lights are sent only to a profile with the Logitech driver escape (`RevLights::LogitechEscape`).

# Overrides

Every profile value can be overridden in the [settings](../settings.md) page's **Wheel** group: the rotation, each axis, the shifter's reverse and 1st gear buttons (each on its own; on a wheel whose profile has no shifter, setting reverse alone puts 1st gear on the next button), the handbrake and paddle buttons, and inversions of the pedal direction (all pedals, or one at a time) and the force sign. **Clutch pedal brakes** (`wheel.clutch_as_brake`) makes the clutch pedal brake too (the harder-pressed of the two counts) and takes it away from the manual gearbox, for pedal sets where the clutch is the softer pedal. A value of -1 (shown as 0 on the page; or under 90 for the rotation, up to 3,600 for direct-drive wheels) keeps the profile's value. Each tick the plugin resolves the profile plus the overrides into one mapping (`Mapping` in `plugin/src/tick/mapping.rs`). The CET **Dryverpunk debug** window (debug tools on) shows that mapping under **Wheel mapping** (`Dryverpunk_Wheel()`).

The steering range (`steer.range_deg`) is in wheel degrees, so it works out to the same physical rotation on wheels with different rotations.

# Adding a wheel

For the full procedure — measuring the wheel with `task probe`, adding a `WheelProfile` to `PROFILES` in `src/profile/`, and the hardware page that goes with it — see [Adding hardware support](../../contributing/hardware.md).

Until a profile lands, the Wheel settings can do the same in game.

# Separate pedals

Pedals on their own USB device (for example a Moza or Fanatec pedal set next to a Logitech wheel), added 2026-12-01 after [Direct Wheel](../../references/direct-wheel-comparison.md), which has the same feature. Not yet checked with real pedals.

- **Turn on** `pedals.enabled` (group "Separate pedals"). The plugin opens the first game controller without force feedback whose name contains "pedal", or the one with `pedals.vid` (and `pedals.pid`, if set), in decimal as the plugin log lists them. It's opened non-exclusively (`InputDevice`, as for the [external handbrake](handbrake.md)), read once per game frame (`plugin/src/input/pedals.rs`), and reopened every few seconds if it's unplugged.
- **Axes:** while the pedal device is in use, the Wheel group's throttle, brake and clutch axis settings pick its axes, which default to X, Y and Z. The pedals count as released at the low end of the axis (most standalone pedals); **Invert pedals** and the per-pedal inversions flip that. The steering stays on the wheel.
- **Until it's found**, and if it's unplugged, the wheel's own pedal axes are used. The CET **Dryverpunk debug** window's **Wheel mapping** shows the mapping in use ("on the pedal device: ...") and the overlay's `pedals` field shows the device or "searching".

# Not covered yet

- Wheel-specific FFB quirks, such as the G923's minimum-force offset, are tuned for the G923; the minimum force is a setting (`ffb.min_force`), not a per-profile value.
- A wheel without a shifter or paddles has no gear input. The manual gearbox needs the H-shifter or two buttons set as paddles (`gearbox.shift_mode`).
- A shifter on its own USB device isn't supported; the plugin reads the shifter only from the wheel device.
