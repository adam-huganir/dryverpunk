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

# In short

- Merged changes that only unit tests, `task plugin` and `task reds` have checked are listed here until someone drives them in game.
- Each item says what to do and what counts as a pass. When it passes, delete it and add a **Result** line to the [log](../log.md), or to the task page it belongs to. When it fails, open an issue or a fix and note it here.
- Add an item whenever a change merges without an in-game check.

# Steering

From PR #19 (`ca5d77e`, 2026-12-03). See [task 4](../tasks/04-xinput-steering-linearity.md) and [Settings](../using/settings.md).

- [ ] **Speed-taper cancellation** (`game::steer_taper::update`). Drive a car at 15–25 m/s in direct mode and turn to full lock. The front wheels should reach the same lock as at low speed. Before this change, lock was cut to 88% at 15–20 m/s and 79% at 20–25 m/s. The plugin log shows `linear steering speed-taper compensation active` once per car.
- [ ] **Taper cancellation with input mode off.** Set `input.mode` to off and drive with a pad or keyboard at highway speed. Lock should not drop with speed. Steering is linear rather than squared now, so it may feel sharper near center.
- [ ] **Autodrive at speed.** Turn autodrive on at highway speed. The car should keep its lane without weaving, because the taper is back while autodrive steers. Take over: full lock at speed should come back.
- [ ] **Center band.** Move the rim less than 1° from center while driving straight. The car should respond, and the keyboard's steering shouldn't take over inside that band.
- [ ] **CSV `maxWheelTurnDeg`.** Record with F6 at highway speed. The `maxWheelTurnDeg` column should stay at the car's own value and not change with speed.

# VR (CyberpunkVR Port)

From PR #19. See [VR compatibility](../using/vr-compatibility.md).

- [ ] **Wheel unplugged mid-drive.** In VR, in direct mode, unplug the wheel's USB while driving. Steering lock shouldn't jitter. Plug it back in: Dryverpunk should take over again.
- [ ] **Cabin lock with autodrive.** With `vr.match_cabin_lock` on, turn autodrive on. The rim should follow to where the cabin wheel is. Take over mid-turn: the steering shouldn't jump.
- [ ] **Dash HUD fallback** (only if convenient: it needs a VR Port build without the spawn natives, or a template that won't load). The flat HUD should appear after about 600 frames. The plugin log won't show `VR dash HUD spawned`.

# HUD

- [ ] **Bottom-right position at a larger scale** (PR #24; seen at `hud.scale` 1). Set `hud.scale` to 2: the HUD should grow up and to the left and stay clear of the weapon panel.
- [ ] **Tick generation** (`hud.reds`, ported from PR #20). Load a save, quit to the main menu and load again, two or three times. The HUD should still update smoothly at the same rate, not faster or twice per frame.

# Input

From the XInput mode removal (`79da2f0`). See [Settings](../using/settings.md).

- [ ] **Saved input mode.** On a game with Dryverpunk settings saved before the update, open the Mod Settings page. Input mode should read direct. If it's blank, set it to direct once.
- [ ] **Pad buttons.** The wheel's buttons and D-pad should still work as pad buttons (A handbrake, X horn, D-pad dialogue). The status text in the CET window has an `xinput` line with `hook on`.

# Keys

From the key bindings change (2026-12-03). See [Settings](../using/settings.md).

- [ ] **Bindings on the page.** Mod Settings → Dryverpunk → Keys shows three key rows: F6, Pause and an empty one. Binding a key there takes one key press.
- [ ] **Rebound keys work.** Bind the kill switch to another key: that key toggles force feedback and Pause no longer does. Bind the gearbox key: each press toggles Manual gearbox (the plugin log says `manual gearbox on (key)`). With the debug tools on, a rebound record key starts and stops a recording.
- [ ] **Unbinding.** Check whether the page can clear a binding (back to none). If it can't, note it in [Settings](../using/settings.md).

# Dependencies

From PR #22 (`windows` crate 0.62.2 → 0.101.0). The bench probes pass ([log](../log.md)).

- [ ] **Force feedback after the bump.** Drive a few minutes with every effect on. Forces, the rev lights and the wheel's buttons should behave as before. After quitting to the main menu and loading again, the force should come back. The plugin log should show no DirectInput errors.

# CET mod

From PR #23 (the StyLua reformat and comment cleanup of `cet/dryverpunk/`).

- [ ] **The mod loads.** Start the game and open the CET overlay. The Dryverpunk window should show the version and the plugin's status, and the CET console shouldn't show errors from `dryverpunk`. With `debug.enabled` on, F6 should still record, and the Memory scan section should show **Find this car's TweakDB tire values** in a car.
- [ ] **Manual gearbox.** With `gearbox.manual` on, the H-shifter should select gears and the automatic should stay blocked.

# Code restructure

From the module restructure (`refactor/modules`, 2026-12-03): the FFB model, gearbox logic, steering math and DirectInput layer moved into the core crate, and the plugin was split into `tick/`, `natives/`, `game/`, `input/`, `device/` and `settings/`. It's meant to change nothing in game; unit tests and `task reds` pass. One drive covers it.

- [ ] **Steering and pedals.** In direct mode the car steers 1:1 with the rim to full lock, and throttle, brake and clutch read right in the CET export telemetry window. With `vr.match_cabin_lock` on in VR, the cabin wheel still matches the rim.
- [ ] **Each FFB effect.** Parked: friction and the spring. At speed: aligning torque, the high-speed centering and damper, the soft lock at full lock. Road texture on rough ground, the impact thump off a curb, the front buzz and rear rumble when sliding, wheelspin, the engine buzz, a shift kick and the rev limiter. The kill switch (Pause, the wheel's button) and `ffb.enabled` off both zero the force.
- [ ] **Safety gate.** Photo mode, the map and the radial menu close the gate; the pause menu closes it through the watchdog. Alt-tab: force off, back on with the fade-in.
- [ ] **Manual gearbox.** H-shifter and paddles, a stall, the hold at a standstill, reverse. The HUD shows the selected gear.
- [ ] **Separate pedals and handbrake lever** (if you have them). Both open and work; unplug and replug one mid-drive: it's found again within a few seconds. The plugin log lists the game controllers once.
- [ ] **HUD and rev lights.** The flat HUD updates (gear, tach, pedals, cue), and in VR the dash HUD mounts. With `wheel.rev_lights_experimental` on, the lights follow the RPM, and they go dark when you quit to the main menu.
- [ ] **CSV and memory scan** (debug tools on). F6 records a CSV with FFB, HUD and physics columns filled in, and a memory scan; a poke from the Memory scan window holds its value.
- [ ] **Device trace** (debug tools on). Spin the rim fast while driving: a `device-trace-*.csv` appears in the CET mod folder.

# Script restructure

From the CET and redscript split (`refactor/cet-reds`, 2026-12-03): `telemetry.lua` and `init.lua` became several modules, and `hud.reds` became six files. It's meant to change nothing in game; the Lua was run against stubbed game globals (same plugin calls and CSV as before) and `task reds` compiles the redscript. Before the drive, run `task deploy` so every new file is copied.

- [ ] **CET loads.** The Dryverpunk window opens with the overlay and shows the version, the status and the wheel; the CET console and `dryverpunk.log` show no Lua errors.
- [ ] **Debug window** (debug tools on). Recording (F6 and the button), the Memory scan section (status, Apply, Copy current to box, the TweakDB tire values find), Dump vehicle methods, the Drive model section and Export telemetry all work.
- [ ] **CSV.** A recording has the same columns as one from before the change, with the plugin and FFB columns filled in.
- [ ] **Manual gearbox.** Turning `gearbox.manual` on and off still blocks and unblocks the automatic, and the gear table reaches the plugin (the H-shifter's gears work).
- [ ] **Flat HUD.** It appears in the bottom right while driving with the wheel, gear, AUTO/MANUAL, indicator lights, FLAT, tach, pedals and cue as before, and each `hud.*` part switches on and off.
- [ ] **VR dash HUD** (in VR). It mounts on the dash, follows the `vr.hud_*` offsets, and goes away when you leave the car; the flat HUD fallback still works.
- [ ] **Plugin bridge.** Autodrive still turns the rim to follow the tires, and a flat tire still pulls the steering.
