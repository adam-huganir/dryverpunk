---
type: Checklist
title: In-game checks pending
description: Changes merged with unit tests and compile checks only, waiting for a drive in game, with what to look for in each.
tags: [testing, checklist, in-game]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-03
---

# Steering

From PR #19 (`ca5d77e`, 2026-12-03). See [task 4](../tasks/04-xinput-steering-linearity.md) and [Settings](../using/settings.md).

- [ ] **Taper cancellation with input mode off.** Set `input.mode` to off and drive with a pad or keyboard at highway speed. Lock should not drop with speed. Steering is linear rather than squared now, so it may feel sharper near center.
- [ ] **CSV `maxWheelTurnDeg`.** Record with F6 at highway speed. The `maxWheelTurnDeg` column should stay at the car's own value and not change with speed.

# VR (CyberpunkVR Port)

From PR #19. See [VR compatibility](../using/vr-compatibility.md).

- [ ] **Wheel unplugged mid-drive.** In VR, in direct mode, unplug the wheel's USB while driving. Steering lock shouldn't jitter. Plug it back in: Dryverpunk should take over again.
- [ ] **Cabin lock with autodrive.** With `vr.match_cabin_lock` on, turn autodrive on. The rim should follow to where the cabin wheel is. Take over mid-turn: the steering shouldn't jump.
- [ ] **Dash HUD fallback** (only if convenient: it needs a VR Port build without the spawn natives, or a template that won't load). The flat HUD should appear after about 600 frames. The plugin log won't show `VR dash HUD spawned`.

# HUD

- [ ] **Bottom-right position at a larger scale** (PR #24; seen at `hud.scale` 1). Set `hud.scale` to 2: the HUD should grow up and to the left and stay clear of the weapon panel.
- [ ] **Tick generation** (`hud.reds`, ported from PR #20). Load a save, quit to the main menu and load again, two or three times. The HUD should still update smoothly at the same rate, not faster or twice per frame.

# Keys

From the key bindings change (2026-12-03). See [Settings](../using/settings.md).

- [ ] **Rebound keys work.** Bind the kill switch to another key: that key toggles force feedback and Pause no longer does. Bind the gearbox key: each press toggles Manual gearbox (the plugin log says `manual gearbox on (key)`). With the debug tools on, a rebound record key starts and stops a recording.

# Code restructure

From the module restructure (`refactor/modules`, 2026-12-03): the FFB model, gearbox logic, steering math and DirectInput layer moved into the core crate, and the plugin was split into `tick/`, `natives/`, `game/`, `input/`, `device/` and `settings/`. It's meant to change nothing in game; unit tests and `task reds` pass. One drive covers it.

- [ ] **Steering and pedals.** In direct mode the car steers 1:1 with the rim to full lock, and throttle, brake and clutch read right in the CET export telemetry window. With `vr.match_cabin_lock` on in VR, the cabin wheel still matches the rim.
- [ ] **Separate pedals and handbrake lever** (if you have them). Both open and work; unplug and replug one mid-drive: it's found again within a few seconds. The plugin log lists the game controllers once.

# Script restructure

From the CET and redscript split (`refactor/cet-reds`, 2026-12-03): `telemetry.lua` and `init.lua` became several modules, and `hud.reds` became six files. It's meant to change nothing in game; the Lua was run against stubbed game globals (same plugin calls and CSV as before) and `task reds` compiles the redscript. Before the drive, run `task deploy` so every new file is copied.

- [ ] **VR dash HUD** (in VR). It mounts on the dash, follows the `vr.hud_*` offsets, and goes away when you leave the car; the flat HUD fallback still works.
