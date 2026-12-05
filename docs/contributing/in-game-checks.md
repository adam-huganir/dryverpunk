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

# Code restructure

From the module restructure (`refactor/modules`, 2026-12-03): the FFB model, gearbox logic, steering math and DirectInput layer moved into the core crate, and the plugin was split into `tick/`, `natives/`, `game/`, `input/`, `device/` and `settings/`. It's meant to change nothing in game; unit tests and `task reds` pass. One drive covers it.

- [ ] **Cabin lock in VR.** With `vr.match_cabin_lock` on in VR, the cabin wheel still matches the rim.
- [ ] **Separate pedals and handbrake lever** (if you have them). Both open and work; unplug and replug one mid-drive: it's found again within a few seconds. The plugin log lists the game controllers once.

# Script restructure

From the CET and redscript split (`refactor/cet-reds`, 2026-12-03): `telemetry.lua` and `init.lua` became several modules, and `hud.reds` became six files. It's meant to change nothing in game; the Lua was run against stubbed game globals (same plugin calls and CSV as before) and `task reds` compiles the redscript. Before the drive, run `task deploy` so every new file is copied.

- [ ] **VR dash HUD** (in VR). It mounts on the dash, follows the `hud.dash_*` offsets, and goes away when you leave the car; the flat HUD fallback still works.

From the per-car VR dash mounts (`feat/vr-dash-mounts`, 2026-12-04). See [Development](development.md#tuning-vr-dash-mounts).

- [ ] **Per-car dash mounts and the numpad editor** (debug build, in VR, NumLock on). Num / shows the yellow readout on the panel with the car's record. The nudge keys move and tilt the panel live, Page Up / Page Down resize it, and held keys repeat. Num * saves, and `git diff` shows the car's line in `plugin/data/vr-dash-mounts.txt`. After a rebuild and `task deploy`, the same car starts at the saved pose and a car not in the table at the fallback. A release build shows no readout and ignores the numpad.
- [ ] **Dash HUD in a flat game** (VR Port installed, headset off, `hud.dash` on). The panel mounts on the dash and its widgets are painted (the VR Port paints the panel's texture; if it stays blank or black in flat, the flat path needs our own panel). A car not in the table sits at the Outlaw's mount. With `hud.dash` off, the HUD is in the screen's corner.

# Telemetry out

From the telemetry export module (`src/telemetry_export/`, `plugin/src/tick/mod.rs`, 2026-12-03). Unit tested over loopback and verifiable standalone with `task probe:telemetry`. The Forza export, the `.drvp` v2 dump, its game-input capture and the first-drive scan passed in game on 0.4.0-alpha.0; the items below haven't been tried yet.

- [ ] **Bike wheels and slopes.** With `debug.telemetry_dump` or a Forza protocol on, ride a motorcycle: the front wheel shows on both front slots and the rear on both rear slots, none reading airborne while riding. Drive a car up a steady ramp: vertical speed and vertical g stay near 0.
- [ ] **Dump follow-up fixes.** With `general.enabled` off and the dump on, press the gearbox toggle key while driving: `Dryverpunk:GearboxToggle` doesn't appear in the decoded actions (the key doesn't act then). With a real Xbox pad plugged in mid-drive, the decoded XInput state shows the pad's buttons and sticks from the first connected frame.
- [ ] **Legacy `user.ini` warning and `.bak` backup.** Launch once with a pre-split `red4ext/plugins/mod_settings/user.ini`: verify `user.ini.dryverpunk.bak` is created, the plugin log and CET Dryverpunk window show the warning, and loading a save shows the HUD notification. Launch again without changing anything: the backup isn't overwritten, there's no warning or notification, and the log notes the leftover keys. Note whether clicking **Defaults** on both pages removes the old keys from `user.ini` (unknown whether Mod Settings prunes them).
