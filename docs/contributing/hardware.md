---
type: Guide
title: Adding hardware support
description: How to add support for a new wheel, a separate pedal set, a handbrake or another external device.
tags: [hardware, contributing, profiles, directinput]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-05
---

# In short

- A new wheel: measure it with `task probe`, add a `WheelProfile` to `PROFILES` in `crates/core/src/profile/`, and add a hardware page under `docs/using/hardware/` (steps below).
- Reference data for wheels without a profile yet — VID:PID, DirectInput mapping and SDK notes — is on the [Wheel references](../references/wheels.md) page; the IDs there still need measuring with `task probe` before a profile pins them.
- Pedals or a handbrake on their own USB device: usually settings only, no code — the `pedals.*` and `handbrake.*` settings find and read them ([Separate pedals](../using/hardware/wheels.md#separate-pedals), [External handbrake](../using/hardware/handbrake.md)).
- A shifter on its own USB device: not supported. The plugin reads an H-shifter only from buttons on the wheel device ([Not covered yet](../using/hardware/wheels.md#not-covered-yet)).
- Before any code: every profile value can be overridden in the [settings](../using/settings.md), which is how an untested wheel is driven meanwhile.

# Measure the device

With the device attached and the game closed:

- `task probe -- --list` lists every attached controller with its `VID:PID` (hex), its force-feedback flag, its DirectInput type (`type=0x16` driving, `0x18` first person) and the profile it would get, marked "(unverified)" if it wasn't measured.
- `task probe` opens the wheel with the profile it matched, shows its live axes, buttons and shifter gear, and pushes the wheel with the arrow keys. Note:
  - which axis moves with the wheel, and which with each pedal;
  - whether the pedals read +1 or -1 when released;
  - the button numbers of the shifter's reverse and 1st gear, a handbrake button, the paddles and the toggles.
- Force sign: hold the right arrow key in the probe. If the wheel turns left, the opened profile's force sign is wrong for this wheel: flip it in the profile (or with `wheel.invert_force` in game). A wrong force sign pushes the wheel away from center, so this is the measurement that matters most. `task probe:release` also runs a sign check and says if the sign is wrong.
- The plugin log prints every controller once per load, the first time the binds look for a device, as `game controller: <name> (<hex VID:hex PID>), type 0x<type>` (`crates/plugin/src/input/devices.rs`, shown by `task plugin:log`). Binds name devices by the same hex IDs.
- Without the device, or for an ID in another mode: Windows Device Manager → the device → Properties → Details → **Hardware Ids** shows `USB\VID_XXXX&PID_XXXX`. Check it in every mode or switch position, because several wheels change their ID with the mode ([Wheel references](../references/wheels.md)).

# Add a wheel profile

1. Add a `pub const <NAME>: WheelProfile` to the vendor's file in `crates/core/src/profile/` (`logitech.rs`, `moza.rs`; a new vendor gets a new file, declared and re-exported in `crates/core/src/profile/mod.rs`). Copy `G923` as the template, or start from a similar model with the `..BASE` struct-update syntax, as `G29` does. The fields:
   - `name`, `vid`, and `products`: `Products::Only(&[...])` with the model's product IDs in each of its modes (for example the G29's PC `C24F` and PS4-switch `C260`), or `Products::Any` for any product of the vendor;
   - `verified`: true only once the values were measured on the device; a profile built from the [Wheel references](../references/wheels.md) is false;
   - `rotation_deg`, lock to lock in wheel degrees;
   - `force_sign`, the DirectInput force direction (+1 or -1);
   - `steer_axis`, `throttle_axis`, `brake_axis`, `clutch_axis`: indices into the DirectInput axis order X, Y, Z, Rx, Ry, Rz, slider 0, slider 1 (`AXIS_NAMES` in `crates/core/src/profile/mod.rs`);
   - `pedals_released_at_max`: true when the pedals read +max when released (most standalone pedals read the low end);
   - `shifter`: `Some(Shifter { reverse, first_gear })`, the H-shifter's reverse button and its 1st gear button; gears 2–6 are the five buttons after 1st (`State::gear` in `crates/core/src/input.rs`). Reverse can come before the gears (G923 Xbox: 11, then 12–17) or after them (G29: 12–17, then 18);
   - `handbrake_button`, `upshift_button`, `downshift_button`, `ffb_toggle_button`, `gearbox_toggle_button`, `engine_start_button`;
   - `pad_buttons`: wheel button to Xbox pad button pairs, the Profile values of the Game actions binds ([Input mappings](../using/input-mappings.md)); the D-pad rows default to the wheel's D-pad;
   - `rev_lights`: `RevLights::LogitechEscape` for a wheel the Logitech driver lights, else `RevLights::None`.
2. Add the constant to `PROFILES` in `crates/core/src/profile/mod.rs`. Exact product matches go before their vendor's `Products::Any` profile: the first match wins (`known`), and a test checks the order.
3. Use `Products::Any` only for a vendor whose ID covers nothing the profile would misread. Moza's VID also covers its pedals, shifters and handbrakes, and Simagic's (`0483`, STMicroelectronics) other vendors' devices, so list their product IDs.
4. Add the new IDs to the tests at the bottom of `crates/core/src/profile/mod.rs` (`logitech_models_get_their_profiles`, `moza_bases_match_and_its_peripherals_do_not`).
5. Add a page under `docs/using/hardware/` modeled on [G923](../using/hardware/g923.md) with the measured device map, and a bullet in [its index](../using/hardware/index.md).
6. Run `task check` before the PR.

`Wheel::open` (`crates/core/src/directinput/wheel.rs`) opens the first attached force-feedback controller that matches a profile, else the first DirectInput device typed "driving" (0x16) or "first person" (0x18, what Moza bases report; `DeviceInfo::wheel_type`). `task probe -- --list` and the plugin log show each controller's type. A device that matches nothing still opens with the [generic profile](../using/hardware/wheels.md#profiles), so a missing profile degrades, never blocks.

# Override in game instead

The **Custom wheel overrides** settings override every profile value except the pad buttons and the rev lights ([Overrides](../using/hardware/wheels.md#overrides); each setting is in the [Settings](../using/settings.md) table). Each tick the plugin resolves the profile plus the overrides into one mapping (`Mapping::resolve` in `crates/plugin/src/tick/mapping.rs`). The CET **Dryverpunk debug** window (debug tools on) shows the resolved mapping under **Wheel mapping**, which is how you check a setting took. A wheel that's driven this way is the measurement a profile needs: copy the values that worked into the profile.

# Add separate pedals, a handbrake or a shifter

A pedal set, a handbrake lever or an H-shifter on its own USB port needs no code: bind it ([Binds](../using/settings.md#binds); [Separate pedals](../using/hardware/wheels.md#separate-pedals), [External handbrake](../using/hardware/handbrake.md)). A bind names the device by its VID and PID; `crates/plugin/src/input/devices.rs` opens every device a bind names, non-exclusively, on a thread of its own (listing the controllers can take seconds with some USB devices attached), and looks for it again every few seconds when it's unplugged.

# Add a new action

An input Dryverpunk should act on, from any device:

1. A `Bind { ACTION, "Press the ... input" }` entry in `crates/plugin/src/settings/schema.rs` (`accepts` in `crates/plugin/src/input/bind.rs` says what its row takes), then `task settings:reds`; the `settings_reds_is_current` test fails until it's run. See [Adding a setting](../using/settings.md#adding-a-setting).
2. Resolve it in `Mapping::resolve` (`crates/plugin/src/tick/mapping.rs`; a profile button if the profile has one), and list it in `Mapping::devices` so its device is opened.
3. Read it in the tick with `Tick::held` (`crates/plugin/src/tick/mod.rs`), which reads it only while focused and not while a row listens; an action that acts on a press goes in `Probe::actions` (the `Action` enum and `ACTIONS`). A game action that is a pad button is a `pad.*` row in the Game actions group instead, with its button in `PAD_ROWS` (`crates/plugin/src/tick/mapping.rs`), read by `Probe::pad_buttons`.
4. Add it to the [Settings](../using/settings.md) table.

# Report a wheel that isn't supported yet

Without the device, ask for a [Wheel report](https://github.com/adam-huganir/dryverpunk/issues/new/choose) (`.github/ISSUE_TEMPLATE/wheel-report.yaml`): the wheel, pedals and shifter models, the `VID:PID`, the DirectInput type and the profile the log or `task probe -- --list` shows, the Dryverpunk version, a "what works" checklist, the axes, buttons and settings used, and notes. A `.drvp` capture of a drive where every axis and button is moved once ([Reporting a bug](../using/reporting-a-bug.md)) records the raw axes and buttons, the device list and the resolved mapping, which is most of a device map. A report like this is how another wheel gets a profile.

# Before merging

- Run `task check` (Rust format, clippy, tests and lint), and `task reds` if you touched redscript and have the game.
- Keep the docs current in the same PR, with a line in [the log](../log.md) ([`CONTRIBUTING.md`](https://github.com/adam-huganir/dryverpunk/blob/main/CONTRIBUTING.md)).
- A change not tried in game goes on [In-game checks pending](in-game-checks.md), with what to look for.
