---
type: Task
title: "Task 12: Device binds"
description: "Can every input Dryverpunk reads be bound by pressing it, on any game controller, so separate pedals, handbrakes, shifters and button boxes work without VID/PID settings?"
tags: [task, input, binds, directinput, settings, mod-settings]
status: draft
task_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-11
---

# Question

Can every input Dryverpunk reads (the actions, the pedal and steering axes, the H-shifter's gates, a handbrake lever) be bound on the Mod Settings pages by clicking the row and pressing the input, on the wheel or any other game controller, in place of typed button and axis numbers and decimal VID/PID settings?

# Background

Until 2026-12-11 the [wheel overrides](../using/hardware/wheels.md#overrides) were numbers: a wheel button or axis index, shown one higher on the page than in the plugin log, and only on the wheel. Separate pedals and an external handbrake were found by name or by their VID and PID in decimal, read out of the plugin log. Keys were Mod Settings key rows, separate from the wheel button for the same action. The only row that listened for its input was the H-shifter handbrake gate (`handbrake.bind`), and it read the wheel's buttons only. A shifter or button box on its own USB device couldn't be used at all.

The owner asked for (2026-12-11): binds that know their device; every override set with the gate's listener; one bind row per action, taking a key or a button on any device; and a USB sequential shifter (two binds feeding the paddles' gearbox; next, on its own branch). More DirectInput actions come later.

# Findings

- **A bind is text** that names its device by VID and PID (`D-input: <name> (046D:C26E) button 15`, `... POV up`, `Axis: <name> (0EB7:1839) Y+`, `Key: Space`, `Profile`, `Unset`; [Binds](../using/settings.md#binds)). The name is for reading only. `Profile` keeps the wheel profile's value, so a known wheel needs no setup. Code: `crates/plugin/src/input/bind.rs`.
- **Devices come from the binds.** Every device a bind names is opened non-exclusively (`crates/plugin/src/input/devices.rs`); a device with the wheel's IDs is read from the wheel, which the device thread holds exclusively. No device, enable or VID/PID settings are left.
- **Listening.** While a row listens, every attached controller is opened, and the first button, POV direction or key that goes down, or axis that moves a quarter of its range from where it rested (taken 10 ticks after the device is first read, since a device just opened reads 0 on every axis), is written into the row with the device's name (`bind::Listener`). An axis keeps the direction it moved, so the four pedal invert switches went away. Each row takes only its kind (`bind::Accepts`); the steering axis has to be on the wheel, since the force feedback turns that device and its soft lock reads that axis (`device::Frame::steer_sign` carries the direction).
- **One row per action** (`controls.*`, `debug.record`, `debug.mark`) replaces both the key and the wheel-button setting. Pause stays the kill switch's fixed key, outside the settings, so no setting can leave the kill switch without a key ([Safety rules](../design/ffb/safety.md)).
- **The row hook** (`redscript/dryverpunk/bind_rows.reds`, was `handbrake_bind.reds`) works for every bind row: the plugin generates `DryverpunkBindPrompt(name)` into `settings.reds`, which says whether a row is a bind's and what its label asks for.
- **Freezes while listening** (owner's first in-game test, 2026-12-11): binding the wheel's axis worked, but binding some other rows froze the game for over 10 s (music playing, no mouse), and the input pressed during the freeze wasn't taken; trying again worked. The hub found and opened devices on the game thread: a row starting to listen listed every controller, then opened each one, and every open listed them again (two `EnumDevices` calls each), and a controller that wouldn't open did it again every 5 s. `EnumDevices` can take seconds with some USB devices attached. Now a thread of its own lists the controllers once per search, opens each from that list (`InputDevice::open` takes a listed device), polls them and hands the game tick their latest states. In the retest nothing froze, but no input registered at all: the wheel read zeros on every axis the whole session. The new thread listed the controllers 14 ms before the device thread had opened the wheel, and since the binds named the G923 by its IDs and the wheel's IDs weren't known yet, it opened the G923 at the same moment the device thread opened it exclusively; that thread never logged again. Now a device the wheel thread may take (`DeviceInfo::wheel_candidate`: force feedback, and a profile or typed as a wheel; `Wheel::open` uses the same test) is never opened by the hub; binds on it read the wheel. Not yet retested.
- **Sequential shifter** (2026-12-11): `controls.seq_up` and `controls.seq_down` bind a sequential shifter on its own USB device (or any button); each shifts like its paddle and is ORed with it in the tick, into the same `gearbox::paddles::Paddles`, so the paddles keep working.
- **Not done:** device cycling on a row (stepping a bind's device through the attached controllers) was dropped once binds carry their device; X-input (gamepad) binds were dropped, since nothing read them; only the first POV hat is read. A recording's mapping keeps each bind's button or axis number, not its device.
- **Breaking:** the old key, axis, button, invert, pedal and lever settings are gone, with no migration ([Settings](../using/settings.md#binds)).

# Result

Pending: unit tests (bind text, capture, resolution, the mapping) and a redscript compile pass; nothing tried in game yet ([In-game checks](../contributing/in-game-checks.md#device-binds)).
