---
type: Guide
title: Adding hardware support
description: How to add support for a new wheel, a separate pedal set, a handbrake or another external device.
tags: [hardware, contributing, profiles, directinput]
status: draft
generated:
  by: omp/claude-opus-4.6
  at: 2026-12-05
---

# In short

- A new wheel: measure it with `task probe`, add a `WheelProfile` to `PROFILES` in `src/profile.rs`, and add a hardware page under `docs/using/hardware/` (steps below).
- Reference data for wheels without a profile yet — VID:PID, DirectInput mapping and SDK notes — is on the [Wheel references](../references/wheels.md) page; the IDs there still need measuring with `task probe` before a profile pins them.
- Pedals or a handbrake on their own USB device: usually settings only, no code — the `pedals.*` and `handbrake.*` settings find and read them ([Separate pedals](../using/hardware/wheels.md#separate-pedals), [External handbrake](../using/hardware/handbrake.md)).
- A shifter on its own USB device: not supported. The plugin reads an H-shifter only from buttons on the wheel device ([Not covered yet](../using/hardware/wheels.md#not-covered-yet)).
- Before any code: every profile value can be overridden in the [settings](../using/settings.md), which is how an untested wheel is driven meanwhile.

# Measure the device

With the device attached and the game closed:

- `task probe -- --list` lists every attached controller with its `VID:PID` (hex), its force-feedback flag, and the profile it would get.
- `task probe` shows the device's live axes and buttons, and pushes the wheel with the arrow keys. Note:
  - which axis moves with the wheel, and which with each pedal;
  - whether the pedals read +1 or -1 when released;
  - the button numbers of the shifter's reverse, a handbrake button, the paddles and the toggles.
- Force sign: hold the right arrow key in the probe. If the wheel turns left, its force sign is the opposite of the generic profile's (+1). A wrong force sign pushes the wheel away from center, so this is the measurement that matters most.
- The plugin log prints every controller once per load, as `game controller: <name> (<hex VID:hex PID> = VID <decimal> PID <decimal>)` (`plugin/src/input/external_device.rs`, shown by `task plugin:log`). The device settings take decimal numbers; the log shows both.

# Add a wheel profile

1. Add a `pub const <NAME>: WheelProfile` to `src/profile.rs`, copying the `G923` constant as the template. The fields:
   - `name`, `vid`, `pid` (`None` = any product of that vendor);
   - `rotation_deg`, lock to lock in wheel degrees;
   - `force_sign`, the DirectInput force direction (+1 or -1);
   - `steer_axis`, `throttle_axis`, `brake_axis`, `clutch_axis`: indices into the DirectInput axis order X, Y, Z, Rx, Ry, Rz, slider 0, slider 1 (`AXIS_NAMES` in the same file);
   - `pedals_released_at_max`: true when the pedals read +max when released (most standalone pedals read the low end);
   - `shifter_reverse_button`: the H-shifter's reverse button; gears 1–6 are the next six buttons after it (`State::gear` in `src/input.rs` decodes `reverse+1..=reverse+6`);
   - `handbrake_button`, `upshift_button`, `downshift_button`, `ffb_toggle_button`, `gearbox_toggle_button`;
   - `pad_buttons`: wheel button to Xbox pad button pairs ([Input mappings](../using/input-mappings.md)); the D-pad always passes through.
2. Add the constant to `PROFILES` in the same file and bump the array length, `pub const PROFILES: [WheelProfile; 2]`. Exact product matches go before vendor-wide ones: the first match wins (`WheelProfile::known`).
3. For a whole vendor's wheels sharing one device family, use a vendor-wide profile: `pid: None` with the `..BASE` struct-update syntax, as `LOGITECH` does. Mark it unverified until measured.
4. Add a test mirroring the existing ones at the bottom of `src/profile.rs` (`g923_matches_its_profile`, `other_logitech_wheels_get_the_g923_values`, `unknown_devices_get_the_generic_profile`).
5. Add a page under `docs/using/hardware/` modeled on [G923](../using/hardware/g923.md) with the measured device map, and a bullet in [its index](../using/hardware/index.md).
6. Run `task check` before the PR.

A profile carries no rev-light behavior: the Logitech LED escape (`src/directinput/logitech.rs`) is sent to whatever wheel is open, and other wheels ignore it.

`Wheel::open` (`src/directinput/wheel.rs`) opens the first attached force-feedback controller that matches a profile, else the first DirectInput device typed "driving". A device that matches nothing still opens with the [generic profile](../using/hardware/wheels.md#profiles), so a missing profile degrades, never blocks.

# Override in game instead

The [settings](../using/settings.md) page's **Custom wheel overrides** group overrides every profile value, and the plugin resolves profile plus overrides into one mapping each tick (`Mapping` in `plugin/src/tick/mapping.rs`):

- `wheel.rotation_deg` (a value of 90 or more overrides; under it keeps the profile),
- `wheel.steer_axis` / `throttle_axis` / `brake_axis` / `clutch_axis` (-1 = profile, 0–7 = axis index),
- `wheel.invert_pedals`, `wheel.invert_throttle`, `wheel.invert_brake`, `wheel.invert_clutch`,
- `wheel.invert_force`, `wheel.clutch_as_brake`,
- `wheel.shifter_reverse_button` / `handbrake_button` / `upshift_button` / `downshift_button` / `ffb_toggle_button` / `gearbox_toggle_button` (-1..127, -1 = profile).

The CET Dryverpunk window shows the resolved mapping, which is how you check a setting took. See [Overrides](../using/hardware/wheels.md#overrides) and the page's [Adding a setting](../using/settings.md#adding-a-setting).

# Add separate pedals or a handbrake

A device on its own USB port, no code:

- **Pedals:** turn on `pedals.enabled`, then set `pedals.vid` and `pedals.pid` (decimal, as the plugin log lists them), or leave them 0 and the plugin opens the first game controller without force feedback whose name contains "pedal". The axes default to X, Y and Z and the pedals count as released at the low end; **Invert pedals** and the per-pedal inversions flip that. The steering stays on the wheel. (`plugin/src/input/pedals.rs`; [Separate pedals](../using/hardware/wheels.md#separate-pedals).)
- **Handbrake:** turn on `handbrake.enabled`, then `handbrake.vid`/`handbrake.pid`, and either `handbrake.axis` (-1 to use a button) or `handbrake.button`; `handbrake.on_at` and `handbrake.invert` tune the reading. Its state is ORed with the wheel's handbrake button. (`plugin/src/input/handbrake.rs`; [External handbrake](../using/hardware/handbrake.md).)

Both devices open non-exclusively and reopen every few seconds when unplugged (`plugin/src/input/external_device.rs`).

# Add a new external device type

For a device that isn't found by name or VID/PID, follow the two existing examples (`plugin/src/input/pedals.rs`, `plugin/src/input/handbrake.rs`):

1. New module `plugin/src/input/<device>.rs`, declared in `plugin/src/input/mod.rs`: a struct holding an `ExternalDevice`, plus a `picks(d: &DeviceInfo, s: &Settings) -> bool` matcher, an `update` poll step and an overlay `text()` line.
2. Settings: one `settings!` block in `plugin/src/settings/schema.rs` — an enabling Bool plus per-device entries depending on it, copying the `pedals` and `handbrake` blocks. Then run `task settings:reds` to regenerate `redscript/dryverpunk/settings.reds`; the `settings_reds_is_current` test fails until it does. See [Adding a setting](../using/settings.md#adding-a-setting).
3. Wire it into the tick: a field on `Probe` in `plugin/src/tick/mod.rs` (`::default()`), `.update(...)` each tick, its result consumed by the game logic that needs it. A shifter on its own device would need its buttons decoded into the gearbox's `Sequential` (`src/gearbox.rs`), not just opened; nothing reads a standalone shifter today.
4. No core-crate change is needed: `InputDevice::open` in `src/directinput/input_device.rs` already covers any input-only game controller.
5. Add a page under `docs/using/hardware/` and its bullet in [its index](../using/hardware/index.md).

# Report a wheel that isn't supported yet

Without the device, ask for a [Wheel report](https://github.com/adam-huganir/dryverpunk/issues/new/choose): the wheel, pedals and shifter models, the `VID:PID` if known, the Dryverpunk version, a "what works" checklist (steering direction, throttle and brake, clutch, force feedback direction, buttons and D-pad, H-shifter or paddles, rev lights), the axes, buttons and settings used, and notes. A report like this is how another wheel gets a profile.

# Before merging

- Run `task check` (Rust format, clippy, tests and lint), and `task reds` if you touched redscript and have the game.
- Keep the docs current in the same PR, with a line in [the log](../log.md) ([CONTRIBUTING](../../CONTRIBUTING.md)).
- A change not tried in game goes on [In-game checks pending](in-game-checks.md), with what to look for.
