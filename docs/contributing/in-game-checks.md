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

- [ ] **Taper cancellation with wheel disabled.** Set `general.enabled` to off and drive with a pad or keyboard at highway speed (`input.mode` was removed 2026-12-04; with `general.enabled` off, `steer_taper` is also off so vanilla behavior applies). Verify steering behaves cleanly with no stutter or stuck lock when toggling `general.enabled` off and back on.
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

From the telemetry export module (`src/telemetry_export/`, `plugin/src/tick/mod.rs`, 2026-12-03). Unit tested over loopback and verifiable standalone with `task probe:telemetry`. The `.drvp` dump passed in game on 0.3.1-alpha.0; the items below haven't been tried yet.

- [ ] **Forza Data Out to SIM Dashboard / SimHub.** In Mod Settings → Dryverpunk → Telemetry out, turn on `Enable UDP telemetry`, set `UDP telemetry protocol` to `forza_dash` (or `forza_horizon`) and enter `Target address (IP:port)` matching your server (e.g. `127.0.0.1:5300` or your phone/tablet `IP:port`). Speed, RPM, gear (`R`, `N`, `1`–`6`), throttle/brake/clutch/handbrake, steering and g-forces update live while driving, a heading or map view turns the same way as the car, and `IsRaceOn` drops to `0` in the Esc pause menu, on loading screens and on foot.
- [ ] **Bike wheels and slopes.** With `debug.telemetry_dump` or a Forza protocol on, ride a motorcycle: the front wheel shows on both front slots and the rear on both rear slots, none reading airborne while riding. Drive a car up a steady ramp: vertical speed and vertical g stay near 0.
- [ ] **`.drvp` v2 troubleshooting dump.** With a debug deploy (`task deploy`), confirm `Debug tools` and `Record telemetry binary per drive` default to on; drive a car, shift through gears including Reverse, press wheel buttons/paddles, hit a curb/prop, exit the car, and run `task telemetry:decode`: verify game version, OS/CPU/RAM/GPU, installed mods, DirectInput controllers + wheel buttons/axes, real XInput state/rumble, all triggered FFB effects, and zero full local paths or non-loopback IPs.
- [ ] **`.drvp` game input instead of keys.** With the dump on, drive with the keyboard (`W`/`S`/`A`/`D`) and press Handbrake, Horn and Cycle lights, tap the FFB kill key, then run `task telemetry:decode`: the Game input line shows accelerate/decelerate/turn peaks and those actions (`Handbrake`, `VehicleHorn`, `CycleLights`, `Dryverpunk:FfbKill`), and the wheel's own throttle doesn't show in `game_input` (it's read before the wheel's values go in). Then, still driving, open the Steam overlay (Shift+Tab) and the Discord overlay and type `wasd` and a space into their chat: no actions or game input appear for that stretch. Also check that `game_input_valid` is set on most driving frames.
- [ ] **No hitch at the first drive.** On a heavily modded install, the first car entry with the dump on doesn't stall; the dump header still lists the environment and controllers.
- [ ] **Legacy `user.ini` warning and `.bak` backup.** Launch once with a pre-split `red4ext/plugins/mod_settings/user.ini`: verify `user.ini.dryverpunk.bak` is created, the plugin log and CET Dryverpunk window show the warning, and loading a save shows the HUD notification. Launch again without changing anything: the backup isn't overwritten, there's no warning or notification, and the log notes the leftover keys. Note whether clicking **Defaults** on both pages removes the old keys from `user.ini` (unknown whether Mod Settings prunes them).

# Mod Settings two-page layout

From the Mod Settings reorganization (2026-12-04; [Settings](../using/settings.md)): split into **Dryverpunk** (`DryverpunkSettings`) and **Dryverpunk: Advanced** (`DryverpunkAdvancedSettings`), added `ModSettings.dependency` gating and `telemetry.enabled`, and removed `input.mode`.

- [ ] **Dependency toggles.** Toggle `Enable force feedback`, `Manual gearbox`, `Show the HUD`, `CyberpunkVR Port compatibility`, `Enable UDP telemetry` (on **Dryverpunk**), and `Pedals on their own device`, `External handbrake`, `Debug tools` (on **Dryverpunk: Advanced**): dependent rows show and hide cleanly.
- [ ] **Persistence and round-trip.** Change one setting on **Dryverpunk** and one on **Dryverpunk: Advanced**: the plugin log shows both arriving via `Dryverpunk_SetNativeSettings` without clobbering each other or logging duplicates on resend. Restart the game and load a save: both saved values persist in `red4ext/plugins/mod_settings/user.ini` and reach the plugin.
