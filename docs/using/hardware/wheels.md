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

Groundwork. The [G923](g923.md) and the G29 (with the Driving Force Shifter, [#31](https://github.com/adam-huganir/dryverpunk/issues/31)) have been tested. Players on the [Nexus page](https://www.nexusmods.com/cyberpunk2077/mods/40225?tab=posts) report these working (read 2026-12-29):

- **Moza R12**: detected and drives since 0.5.1.
- **Moza R21**: drives, also in VR, with its paddles, wheel buttons and a handbrake on the base bound. Its force feedback was reported as pulling into left turns above 40–50 mph, with a notch at center and a snap at full lock ([#72](https://github.com/adam-huganir/dryverpunk/issues/72)); no report since the changes for it.
- **Thrustmaster TMX** with two pedals, on the generic profile: throttle and brake came up swapped. The player was told to bind them and hasn't said how it went.

No recording or probe came with them, so the Moza profile stays marked unverified. Other wheels get a profile built from outside sources ([Wheel references](../../references/wheels.md)), marked unverified, or the generic profile, which is a guess. The settings can correct either.

# Profiles

A profile (`crates/core/src/profile/`, `WheelProfile`, one file per vendor) holds what differs between wheels. Each one matches a vendor ID and either a list of product IDs (one model's IDs in its different modes) or any product of the vendor. A profile not measured on the device is marked unverified (`verified: false`). The plugin log, the CET Dryverpunk window and `task probe -- --list` add "(unverified)" to its name.

| Field | G923 (verified) | Generic |
| --- | --- | --- |
| Match | `046D:C26E` | any other force-feedback controller of DirectInput type "driving" (0x16) or "first person" (0x18) |
| Rotation lock to lock | 900° | 900° |
| Force sign (our positive = push right, times this = DirectInput magnitude) | -1 | +1 |
| Minimum force (lift past a weak zone near zero force; `wheel.min_force` overrides) | 0.04 | 0 |
| Soft-lock ramp (degrees past the steering range to the wall's full force) | 10° | 20° |
| Steering, throttle, brake, clutch axes | X, Y, Rz, slider 0 | X, Y, Rz, slider 0 |
| Pedals released at | +max | +max |
| Shifter reverse, 1st gear (gears 2–6 follow 1st) | 11, 12 | none |
| Handbrake button | 22 | none |
| Paddles (up, down) | 4, 5 | none |
| FFB toggle, [manual gearbox](../../tasks/09-manual-gearbox.md) toggle | 18 (+), 19 (−) | none |
| Game actions defaults ([Input mappings](../input-mappings.md)) | A, B, X, Y, Menu, View, RSB, LSB (0–3, 6–9), Xbox (10) as RB (radio) | none (D-pad only) |
| Rev lights | Logitech driver escape | none |

Unverified profiles, from the [Wheel references](../../references/wheels.md) (the force sign is the first thing to check on each, see [Adding hardware support](../../contributing/hardware.md#measure-the-device)):

| Profile | Match | Differs from the G923 |
| --- | --- | --- |
| Logitech G920 | `046D:C262` | No + / − or dial: no handbrake or toggle buttons. Pad: A, B, X, Y, Menu, View, RSB, LSB, Xbox as RB. |
| Logitech G29 / G923 PlayStation | `046D:C24F`, `C260`, `C266` | Verified on a G29; the G923 PlayStation is untested. Shifter 1st–6th on 12–17 and reverse **after** them on 18. Handbrake: Cross (0). Engine start: dial press (23), which held for 0.7 s switches the engine off. R2 (6), L2 (7), + (19) and − (20) are free: no FFB or gearbox toggle button by default. Pad: Cross A, Circle B, Square X, Triangle Y, Options Menu, Share View, R3, L3, PS (24) as RB. |
| Logitech G25 / G27 | `046D:C299`, `C29B` | Clutch on slider 1. No shifter (the sources disagree on its buttons: set it with the shifter settings), handbrake, toggles or pad buttons. |
| Logitech wheel (G923 values) | any other `046D` product (Driving Force GT, MOMO...) | Nothing: the G923's values, as every Logitech wheel got before there were per-model profiles. |
| Moza wheel base | `346E`: R3 `0005`/`0015`, R5 `0004`/`0014`, R9 `0002`/`0012`, R12 `0006`/`0016`, R16 / R21 / R25 Ultra `0000`/`0010` | Force sign +1 (a player on an R21 felt the wheel pull into turns, which a wrong sign would do; not confirmed, [#72](https://github.com/adam-huganir/dryverpunk/issues/72)). Minimum force 0, soft-lock ramp 20°. Throttle Z, brake Rz, no clutch, pedals released at the low end (a guess). Paddles 12 / 13. No shifter, handbrake, toggles, pad buttons or rev lights. The rotation is Pit House's maximum steering angle: the profile says 900°, so set Pit House to 900°, or `wheel.rotation_deg` to Pit House's angle. Moza's pedals, shifters and handbrakes share the vendor ID and don't match. |

`Wheel::open` (`crates/core/src/directinput/wheel.rs`) opens an attached force-feedback controller that matches a profile, else the first one DirectInput types as "driving" or "first person" (`DeviceInfo::wheel_type`). Moza bases report "first person", not "driving". Force-feedback joysticks and gamepads aren't opened: they would be taken over in exclusive mode and read with the wheel mapping. `Wheel::profile()` returns the profile it matched. `task probe -- --list` lists the attached controllers with their DirectInput type and the profile each would get, and the plugin log lists them with their type.

Rev lights are sent only to a profile with the Logitech driver escape (`RevLights::LogitechEscape`).

# Overrides

Every profile value can be overridden in game, by [binding](../settings.md#binds) it: click the row and press the button, move the H-shifter into the gate, press the pedal all the way or turn the wheel right. **Custom wheel overrides** on **Dryverpunk: Advanced** has the rotation (`wheel.rotation_deg`; under 90 keeps the profile's, up to 3,600 for direct-drive wheels), the force sign (`wheel.invert_force`), the steering, throttle, brake and clutch axes, and the shifter's reverse and 1st gear (each on its own; on a wheel whose profile has no shifter, binding reverse alone puts 1st gear on the next button). **Controls** on **Dryverpunk** has the handbrake, the paddles and the two toggles. A bind set to Profile (the default; a middle click puts it back) keeps the profile's value. An axis bind keeps the direction it moved, so a pedal that reads high when released works without an invert switch. **Clutch pedal brakes** (`wheel.clutch_as_brake`) makes the clutch pedal brake too (the harder-pressed of the two counts) and takes it away from the manual gearbox, for pedal sets where the clutch is the softer pedal. Each tick the plugin resolves the profile plus the overrides into one mapping (`Mapping` in `crates/plugin/src/tick/mapping.rs`). The CET **Dryverpunk debug** window (debug tools on) shows that mapping under **Wheel mapping** (`Dryverpunk_Wheel()`).

The steering range (`steer.range_deg`) is in wheel degrees, so it works out to the same physical rotation on wheels with different rotations.

# Adding a wheel

For the full procedure — measuring the wheel with `task probe`, adding a `WheelProfile` to `PROFILES` in `crates/core/src/profile/`, and the hardware page that goes with it — see [Adding hardware support](../../contributing/hardware.md).

Until a profile lands, binding the overrides does the same in game.

# Separate pedals

Pedals on their own USB device (for example a Moza or Fanatec pedal set next to a Logitech wheel), added 2026-12-01 after [Direct Wheel](../../references/direct-wheel-comparison.md), which has the same feature. Not yet checked with real pedals.

- **Bind each pedal** under **Custom wheel overrides** (`wheel.throttle`, `wheel.brake`, `wheel.clutch`): click the row and press the pedal all the way. The bind names the pedal set by its VID and PID, its axis and the direction it moved (`Axis: Fanatec Pedals (0EB7:1839) Y+`), so no invert switch is needed. Each pedal can be on a different device. The steering stays on the wheel.
- The pedal set is opened non-exclusively (`InputDevice`, as for the [external handbrake](handbrake.md)) once a bind names it, read on a thread of its own a few times a game frame (`crates/plugin/src/input/devices.rs`), and looked for again every 5 s if it's unplugged. Until it's found a pedal reads released. The CET **Dryverpunk debug** window's **Wheel mapping** shows each axis with its device, and the overlay's `devices` field shows each device or "searching".
- Before 2026-12-11 the pedal set was turned on with `pedals.enabled` and found by name or by decimal VID/PID settings, with fixed X, Y, Z axes and invert switches; those are gone ([Settings](../settings.md#binds)).

# Not covered yet

- The FFB is tuned on the G923. The minimum force is per profile (0.04 on Logitech wheels, 0 on others), and the soft-lock wall and the parking weight have settings for strong bases (`ffb.soft_lock`, `ffb.parking_weight`); the other strengths are the G923's.
- A wheel without a shifter or paddles has no gear input until the paddles (`controls.upshift`, `controls.downshift`), a sequential shifter (`controls.seq_up`, `controls.seq_down`) or the H-shifter's gates are bound, on any device. A sequential shifter shifts next to the paddles. Not checked with a real one.
- An H-shifter on its own USB device is bound with `wheel.shifter_reverse` and `wheel.shifter_first_gear` (the other gears are the buttons after 1st on that device). A shifter with 7 gears also needs `wheel.shifter_gears` at 7. That the 7th is next to the 6th comes from users' reports only: a Thrustmaster T500RS owner's shifter has gears 1–7 on 0–6 and reverse on 7 ([Steam](https://steamcommunity.com/app/3058630/discussions/0/756142351544560213)), and a Moza HGP had gears 4–7 on 113–116 ([Reiza forum](https://forum.reizastudios.com/goto/post?id=275597)). Not checked with a real one.
