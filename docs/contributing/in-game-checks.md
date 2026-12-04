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

- [ ] **Default scale 0.75.** On the Mod Settings page, reset Widget scale to its default (a saved 1 is kept otherwise): it reads 0.75, and the flat HUD is about three quarters of its old size in the same corner. In VR the dash HUD shrinks the same way.
- [ ] **Tick generation** (`hud.reds`, ported from PR #20). Load a save, quit to the main menu and load again, two or three times. The HUD should still update smoothly at the same rate, not faster or twice per frame.

# Code restructure

From the module restructure (`refactor/modules`, 2026-12-03): the FFB model, gearbox logic, steering math and DirectInput layer moved into the core crate, and the plugin was split into `tick/`, `natives/`, `game/`, `input/`, `device/` and `settings/`. It's meant to change nothing in game; unit tests and `task reds` pass. One drive covers it.

- [ ] **Cabin lock in VR.** With `vr.match_cabin_lock` on in VR, the cabin wheel still matches the rim.
- [ ] **Separate pedals and handbrake lever** (if you have them). Both open and work; unplug and replug one mid-drive: it's found again within a few seconds. The plugin log lists the game controllers once.

# Script restructure

From the CET and redscript split (`refactor/cet-reds`, 2026-12-03): `telemetry.lua` and `init.lua` became several modules, and `hud.reds` became six files. It's meant to change nothing in game; the Lua was run against stubbed game globals (same plugin calls and CSV as before) and `task reds` compiles the redscript. Before the drive, run `task deploy` so every new file is copied.

- [ ] **VR dash HUD** (in VR). It mounts on the dash, follows the `vr.hud_*` offsets, and goes away when you leave the car; the flat HUD fallback still works.

# Telemetry out

From the telemetry export module (`src/telemetry_export/`, `plugin/src/tick/mod.rs`, 2026-12-03). Unit tested over loopback and verifiable standalone with `task probe:telemetry`; not yet driven in game.

- [ ] **Forza Data Out to SIM Dashboard / SimHub.** In Mod Settings → Dryverpunk → Telemetry out, set `UDP telemetry protocol` to `forza_dash` (or `forza_horizon`) and enter `Target address (IP:port)` matching your server (e.g. `127.0.0.1:5300` or your phone/tablet `IP:port`). Speed, RPM, gear (`R`, `N`, `1`–`6`), throttle/brake/clutch/handbrake, steering and g-forces update live while driving, a heading or map view turns the same way as the car, and `IsRaceOn` drops to `0` in the Esc pause menu, on loading screens and on foot.
- [ ] **Bike wheels and slopes.** With `dryverpunk-debug` or a Forza protocol on, ride a motorcycle: the front wheel shows on both front slots and the rear on both rear slots, none reading airborne while riding. Drive a car up a steady ramp: vertical speed and vertical g stay near 0.
- [ ] **Per-drive binary telemetry dump.** Turn on `Debug → Record telemetry binary per drive` (`debug.telemetry_dump`), enter a car, drive briefly and exit. A `telemetry-<unix>.drvp` file appears in the CET mod folder starting with `DRVL` + JSON car metadata (display name, record ID, mass, RPM range, gear table, radii, suspension travel) followed by back-to-back 236-byte `dryverpunk-debug` (`DRVP`) packets, closes cleanly on exit, and decodes with `task telemetry:decode`. The summary's packet rate matches `telemetry.rate_hz` (within a few percent at a frame rate at least that high), the pause menu adds no packets, and a direct switch to another car gives a second file whose name and record are the new car's. Needs `debug.enabled` on.
