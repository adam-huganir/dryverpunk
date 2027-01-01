---
type: Guide
title: Reporting a bug
description: Recording a .drvp telemetry dump and attaching a bug report zip on GitHub.
tags: [bug-report, troubleshooting, telemetry, drvp]
status: draft
generated:
  by: antigravity/gemini-4-hydrogen
  at: 2026-12-04
---

# Steps

1. **Enable recording:** In **Mod Settings → Dryverpunk: Advanced → Debug**, turn on **Debug tools** (`debug.enabled`) and **Record telemetry binary per drive** (`debug.telemetry_dump`). (You can also toggle manual recording with `F6` and add markers with `debug.mark`: each flashes its number at the top of the screen, so the moment can be found in a video too.)
2. **Reproduce cleanly:** Close menus, enter a vehicle, drive 10–30 s reproducing the issue, then **exit the vehicle** (flushes and closes `telemetry-<unix>.drvp`).
3. **Package the report:** Open the CET overlay → **Dryverpunk debug → Recordings** → click **Make bug report zip**. Explorer opens with `dryverpunk-report-<unix>.zip` (latest `.drvp` + newest plugin log).
   - *Manual paths (under the Cyberpunk 2077 install folder):* `.drvp` in `bin\x64\plugins\cyber_engine_tweaks\mods\dryverpunk\`, log in `red4ext\logs\dryverpunk_plugin-*.log`. Zip the `.drvp` before uploading (GitHub rejects raw `.drvp`).
4. **Submit on GitHub:** Open a [Bug report](https://github.com/adam-huganir/dryverpunk/issues/new?template=bug.yaml):
   - Describe what happened, expected behavior, and approximate timestamps.
   - Include the **Dryverpunk version** from the CET **Dryverpunk** window (for example `0.18.0-alpha.0`), game version, wheel/pedals, VR status, changed settings, and the tail of the plugin log.
   - Drag `dryverpunk-report-<unix>.zip` into the description box.
5. **Clean up:** Turn **Record telemetry binary per drive** (or **Debug tools**) back off so normal drives don't keep saving `.drvp` files.

# Recording the unmodified game

1. In Mod Settings, turn **Enable Dryverpunk** off, and **Debug tools** and **Record telemetry binary per drive** on.
2. Restart the game, and drive with the keyboard or a gamepad.

The recording has the car, its physics and the game's own inputs, but no wheel, pedal or `device` rows. `ffb_model` holds what the force feedback would have asked for; none of it is sent. In the `cet` stream, `turnUpdateInputFastChangeSpeed` is 100 if the steering changes were still in (no restart). Other mods still count.

# Privacy (what's inside `.drvp`)

Captures game version, generic hardware specs (OS/CPU/RAM/GPU — no usernames, hostnames, or serials), installed mod names/versions, DirectInput controller IDs, settings (non-loopback `telemetry.target` IPs redacted), car physics/gear tables, per-frame telemetry/FFB/wheel/game driving inputs, and Dryverpunk log/hotkey events. Never records raw keyboard typing; pauses in menus/overlays.
