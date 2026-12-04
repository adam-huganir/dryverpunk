---
type: Tutorial
diataxis: tutorial
title: First drive
description: Install Dryverpunk, check the wheel is detected, and take a first drive with force feedback.
tags: [tutorial, setup, first-drive]
status: draft
generated:
  by: omp/qwen4-35b-a3b
  at: 2026-12-04
---

# Before you start

You need:

- Cyberpunk 2077 **2.5** (executable 3.0.88.46235).
- [RED4ext](https://github.com/WopsS/RED4ext) for game 2.5, and [Cyber Engine Tweaks](https://github.com/maximegmd/CyberEngineTweaks) (the CET overlay and the Dryverpunk window).
- [redscript](https://github.com/jac3km4/redscript), [Codeware](https://github.com/psiberx/cp2077-codeware) and [Mod Settings](https://github.com/jackhumbert/mod_settings) (the settings page; without it the plugin runs on its defaults).
- A Logitech G923. Other wheels may connect through the generic mapping, but their axes and buttons may be mapped differently ([Wheels](hardware/wheels.md)).

# Install

1. Download the zip from [Releases](https://github.com/adam-huganir/dryverpunk/releases) and extract it into the Cyberpunk 2077 folder. It holds `red4ext/plugins/dryverpunk/`, the scripts under `r6/scripts/dryverpunk/` and the CET mod under `bin/x64/plugins/cyber_engine_tweaks/mods/dryverpunk/`.
2. Start the game. The plugin loads with RED4ext; the Dryverpunk window shows while the CET overlay is open (default **Home** or **Insert**, depending on your CET setup).

# Check the wheel is detected

1. Open the CET overlay and look at the Dryverpunk window: it shows the version, the plugin status, the wheel in use and where the settings are.
2. If the wheel isn't listed, check the USB connection and that G HUB isn't holding the device exclusively. The plugin opens a known wheel first (`046D:C26E`, the G923 for Xbox One and PC), else the first force-feedback wheel it finds ([G923](hardware/g923.md)).
3. Open **Mod Settings → Dryverpunk** in the game menu (main or pause menu). The page shows with its groups: Wheel, Steering, Input, Force feedback, and the rest. If Mod Settings isn't installed, the plugin runs on its defaults and you can skip this step.

# Take a first drive

1. Get into a car and drive. With `general.enabled` and `ffb.enabled` on (the defaults), the wheel steers and force feedback comes from the car's physics: aligning torque, road feel, impacts, engine buzz and more ([FFB model](../design/ffb/model.md)).
2. The G923's torque is low (about 2–2.5 Nm) with a weak zone near zero force; `ffb.min_force` (default 0.04) lifts small forces past it ([G923](hardware/g923.md), [Settings](settings.md)).
3. Force goes to zero when the game is paused, a menu or photo mode is open, the game window isn't focused, or the car hasn't updated for more than 100 ms (the watchdog). It fades back in over about half a second after any of those ([Safety rules](../design/ffb/safety.md)).
4. **Pause** turns force feedback off and on (the kill switch); **F6** records with the debug tools on. Both keys can be changed under Keys on the Mod Settings page ([Settings](settings.md)).

# When it feels wrong

- **No force at all:** check the game window is focused and not paused; check `ffb.enabled` and `ffb.gain` (default 0.8) on the Mod Settings page; check the kill switch state (Pause or the wheel's FFB toggle button); the watchdog zeroes force when the car hasn't updated for 100 ms ([Safety rules](../design/ffb/safety.md)).
- **Force too strong or too weak:** `ffb.gain` scales the shaped force; the soft-lock wall and impact jolts aren't scaled by it ([Settings](settings.md)).
- **Steering feels off:** check `steer.range_deg` (default 540, the wheel degrees lock to lock that give the car's full lock) and `input.mode` (direct or off) ([Settings](settings.md), [Input mappings](input-mappings.md)).
- **The wheel isn't detected:** see [Check the wheel is detected](#check-the-wheel-is-detected) above; the plugin log (in the CET window or `red4ext/plugins/dryverpunk/`) lists the game controllers it found.

# Next

- [Settings](settings.md) — every setting on the Mod Settings page, with its default and meaning.
- [Input mappings](input-mappings.md) — what each G923 button does and how the buttons reach the game.
- [VR compatibility](vr-compatibility.md) — if you play with CyberpunkVR Port.
