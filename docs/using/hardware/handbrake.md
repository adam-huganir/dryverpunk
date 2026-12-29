---
type: Hardware Reference
title: External handbrake
description: A standalone USB handbrake lever read as a second DirectInput device and used as the game's on/off handbrake.
tags: [hardware, handbrake, directinput, input]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-30
---

# Status

Works with a PXN-HB in game (2026-12-19, and 2026-12-26 on game 2.51). No other lever has been tried. That the lever does nothing on foot and in menus is not checked in game yet ([In-game checks](../../contributing/in-game-checks.md#handbrake-lever-outside-the-car)).

# How it works

A standalone handbrake is its own USB game controller, not part of the wheel. Most report one analog axis; some report a button, or have a switch for either. It's bound like any input ([Binds](../settings.md#binds)): the **Handbrake lever** bind (`handbrake.lever`) names the device by its VID and PID, and the plugin opens it as an input-only device (`InputDevice` in `crates/core/src/directinput/input_device.rs`, through `crates/plugin/src/input/devices.rs`): no force feedback, non-exclusive, so SimHub and others can still read it. `crates/plugin/src/input/handbrake.rs` reads the bind.

The game's handbrake is on or off (`Vehicle_Handbrake`, a button), so an analog lever counts as pulled past `handbrake.on_at` (0.3) and released 0.1 below that, so a lever resting at the line doesn't flicker. Until the axis first reports, it counts as released: an unread axis reads 0, which is half way. The lever goes to the game as the pad's A button, the pad handbrake, ORed with the Handbrake bind (`controls.handbrake`; [Input mappings](../input-mappings.md)). It does so only while driving and out of menus: on foot A is jump. The [manual gearbox](../../tasks/09-manual-gearbox.md) sees it as the handbrake too.

A progressive handbrake (partial braking) would need the game's handbrake value written directly. That's left for later.

# Known levers

With **Handbrake lever** unset, a known lever that is plugged in at game start is used without binding it, on its own axis and travel (`crates/core/src/profile/lever.rs`, `Mapping::known_lever`), in place of **On past**:

| Lever | VID:PID | Axis | On past |
| --- | --- | --- | --- |
| PXN handbrake (PXN-HB) | `11FF:A701` | Z, rising as pulled (-32768 at rest, 32767 full; measured 2026-12-19 with a scratch probe) | 0.45, where the owner wants it |

Binding the lever by hand still wins. Checked in game on 2026-12-19.

# Setup

1. On **Dryverpunk: Advanced**, group **External handbrake**, click **Handbrake lever**: its label reads "Pull the handbrake lever".
2. Pull the lever all the way. The row shows the lever's name, its VID:PID and the axis with its direction (`Axis: Handbrake (30B7:1001) Y+`); for a lever in button mode, the button. Click **Apply**.
3. Set **On past** if the handbrake should come on sooner or later. The CET debug window's status line shows the lever's value (`lever 0.42 (on at 0.30) ON`).

The direction the lever moved is kept, so a lever that reads high when released needs nothing more. Unplugging it mid-drive releases the handbrake; it's looked for again every 5 s. A middle click on the row unbinds it.

Before 2026-12-11 the lever was found by name or by decimal VID/PID settings, with axis, button and invert settings; those are gone ([Settings](../settings.md#binds)).

# Settings

`handbrake.lever`, `handbrake.on_at` ([Settings](../settings.md)).
