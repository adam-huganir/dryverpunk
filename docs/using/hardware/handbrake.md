---
type: Hardware Reference
diataxis: [how-to, reference]
title: External handbrake
description: A standalone USB handbrake lever read as a second DirectInput device and used as the game's on/off handbrake.
tags: [hardware, handbrake, directinput, input]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-30
---

# Status

Written 2026-11-30, **not tested with any real lever**. No values here are measured.

# How it works

A standalone handbrake is its own USB game controller, not part of the wheel. Most report one analog axis; some report a button, or have a switch for either. The plugin (`plugin/src/input/handbrake.rs`) opens it as an input-only device (`InputDevice` in `src/directinput/input_device.rs`): no force feedback, non-exclusive, so SimHub and others can still read it.

The game's handbrake is on or off (`Vehicle_Handbrake`, a button), so an analog lever counts as pulled past `handbrake.on_at` (0.3) and released 0.1 below that, so a lever resting at the line doesn't flicker. Until the axis first reports, it counts as released: an unread axis reads 0, which is half way. The lever goes to the game as the pad's A button, the pad handbrake, ORed with the wheel's handbrake button ([Input mappings](../input-mappings.md)). The [manual gearbox](../../tasks/09-manual-gearbox.md) sees it as the handbrake too.

A progressive handbrake (partial braking) would need the game's handbrake value written directly. That's left for later.

# Setup

1. Turn on **External handbrake** (`handbrake.enabled`, off by default: looking for the device enumerates every game controller, retried every 5 s until found).
2. Start the game and look in the plugin log (`task plugin:log`) for the `game controller:` lines: each attached controller with its VID:PID in hex and decimal.
3. If the lever's name contains "handbrake" it's found by itself. Otherwise set **Device VID** (and **PID**) to its decimal numbers.
4. Pick the **Axis** (0..7 = X, Y, Z, Rx, Ry, Rz, slider 0, slider 1), or -1 (0 on the page, which shows these numbers one higher) and a **Button** for a lever in button mode. The CET window's status line shows the lever's value (`lever <name>: 0.42 (on at 0.30) ON`), so you can find the axis by pulling it.
5. Turn on **Invert lever** if it reads 1 released.

Unplugging it mid-drive releases the handbrake and starts the search again.

# Settings

`handbrake.enabled`, `handbrake.vid`, `handbrake.pid`, `handbrake.axis`, `handbrake.button`, `handbrake.on_at`, `handbrake.invert` ([Settings](../settings.md)).
