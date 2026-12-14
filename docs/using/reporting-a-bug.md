---
type: Guide
title: Reporting a bug
description: How to enable debug telemetry dumps, reproduce a driving issue, find the .drvp file, and attach it to a GitHub bug report.
tags: [bug-report, troubleshooting, telemetry, debug, drvp]
status: draft
generated:
  by: antigravity/gemini-4-hydrogen
  at: 2026-12-04
---

# In short

1. Open **Mod Settings → Dryverpunk: Advanced → Debug** and turn on **Debug tools** and **Record telemetry binary per drive**.
2. Close the menus, get in a car, reproduce the bug cleanly (for example, trying to shift into Reverse when Reverse isn't working), then **exit the car** so the capture saves.
3. Open the CET overlay, and in the **Dryverpunk debug** window's Recordings section press **Make bug report zip**. Explorer opens with `dryverpunk-report-<unix>.zip` selected: the last recording and the plugin log together.
4. Drag that zip into a [Bug report](https://github.com/adam-huganir/dryverpunk/issues/new?template=bug.yaml).
5. Turn **Debug tools** (or **Record telemetry binary per drive**) back off when you're done so normal drives don't keep saving capture files.

# 1. Enable the telemetry dump

1. Launch Cyberpunk 2077 and open the main menu or pause menu.
2. Go to **Mod Settings → Dryverpunk: Advanced** and scroll down to the **Debug** category.
3. Turn on **Debug tools** (`debug.enabled`).
4. Turn on **Record telemetry binary per drive** (`debug.telemetry_dump`), which appears directly below **Debug tools** once it's enabled.

Changes apply immediately and are saved in `red4ext/plugins/mod_settings/user.ini`. In official release builds, both switches are off by default. (If you built and deployed a debug build locally with `task deploy`, both already default to on.)

The plugin also writes a text log automatically on every launch (`red4ext/logs/dryverpunk_plugin-*.log`); you don't need any extra setting for the log.

# 2. Go for a drive and reproduce the problem

Once **Record telemetry binary per drive** is on, recording runs automatically:

- **Starts** when you enter a vehicle and begin driving (the game waits up to half a second for car info; time spent in pause menus or loading screens isn't recorded).
- **Stops and saves** when you step out of the vehicle (or switch to a different vehicle).
- If you open the Cyber Engine Tweaks (CET) overlay while inside the car, the **Dryverpunk** window shows the live status on the `telemetry ... | dump ...` line (for example `dump telemetry-1764875123.drvp (312 frames)`).
- With **Debug tools** on, the **Record** key (F6 by default) also records the drive you're in, even with **Record telemetry binary per drive** off: press it to start and again to stop (stepping out of the car stops it too). The optional **Mark** key adds a marker to the recording, for example at the moment the problem happens.

## Example: reverse gear doesn't work

A focused, 10–30 second drive is much easier to diagnose than a 20-minute session. If reverse gear isn't working for you, record a short drive like this:

1. **Check your gearbox mode first** if relevant: in **Mod Settings → Dryverpunk → Transmission**, note whether **Manual gearbox** is on and what **Shift mode** (`both`, `shifter`, or `paddles`) is selected.
2. **Get into a car** and close all menus and the CET overlay so the game window is in front (your driving input is only captured while you're actively driving).
3. **Drive forward for 2–3 seconds** to record baseline speed, RPM, pedals, and 1st gear, then brake to a full stop. (With **Manual gearbox** using paddles, Neutral ↔ Reverse only shifts below 1 m/s.)
4. **Reproduce the broken reverse behavior cleanly** two or three times:
   - **H-shifter:** Move the shifter into Reverse, hold it there for a second, press the throttle briefly (and release/press the clutch if testing **Strict clutch**), then return to Neutral. Repeat once or twice.
   - **Paddles:** While stopped, pull the downshift paddle past 1st and Neutral, hold or tap it a couple of times, and press the throttle briefly.
5. **Exit the vehicle.** Stepping out of the car automatically flushes and closes the `.drvp` file. Wait 1–2 seconds before closing the game or switching windows.

# 3. Get the recording and plugin log

**The quick way:** open the CET overlay (still in the game). The **Dryverpunk debug** window's Recordings section shows the last recording's name and size, with two buttons:

- **Make bug report zip** puts the last recording and the newest plugin log into `dryverpunk-report-<unix>.zip` (next to the recordings), then opens Explorer with the zip selected, ready to drag into GitHub. Then skip ahead to step 5, item 2.
- **Show in folder** opens Explorer with the last recording selected.

Explorer comes to the front, so the game loses focus; in exclusive fullscreen the game minimizes. The default borderless window just stays behind Explorer.

**By hand,** if you can't use CET: open your **Cyberpunk 2077 install folder** (the folder that contains `bin`, `r6`, and `red4ext`):

- **Steam default:** `C:\Program Files (x86)\Steam\steamapps\common\Cyberpunk 2077\`
- **GOG Galaxy default:** `C:\Program Files (x86)\GOG Galaxy\Games\Cyberpunk 2077\`

You want two files from that folder:

1. **The telemetry capture (`.drvp`):**
   Go to `bin\x64\plugins\cyber_engine_tweaks\mods\dryverpunk\` and sort the folder by **Date modified** (newest first). Look for the newest file named:
   `telemetry-<unix-timestamp>.drvp` (for example `telemetry-1764875123.drvp`).
   Each car you entered creates its own `.drvp` file.
2. **The plugin log (`.log`):**
   Go to `red4ext\logs\` and open the newest `dryverpunk_plugin-<timestamp>.log` in Notepad. Near the bottom, you should see a line confirming your file saved, such as `telemetry dump saved (940 frames, 2870 rows, 12 events, 0 dropped, 61230 bytes): ...`. Copy the last ~50 lines (or keep the file handy to include with your report).

# 4. What is inside the `.drvp` file

The `.drvp` capture is designed for troubleshooting bug reports without leaking personal details:

- **Environment header (captured once per drive):** game executable version (`Cyberpunk2077.exe`), generic PC specs (Windows version, CPU model, RAM size, GPU model and VRAM — no computer name, Windows username, or serial numbers), active installed Cyberpunk mods under the game folder (folder/DLL/manifest names and versions only — no personal paths outside the game folder and no mod config or Lua contents), connected controllers (names and USB IDs), active wheel mapping, your Dryverpunk settings (non-loopback `telemetry.target` IPs are replaced with `<redacted>`), and the car's physics/gear tables.
- **Per-frame drive data:** speed, RPM, gear, tire/suspension/slip telemetry, the car physics Dryverpunk reads from memory, every force feedback value (and each update the wheel received), the values the CET mod reads, raw wheel/pedal/button/XInput inputs, and what the game itself received from your keyboard or pad: its throttle, brake and steering values and a fixed list of vehicle actions (handbrake, horn, lights, exit, camera, autodrive, combat mode, siren, radio wheel).
- **Events:** Dryverpunk's log lines, settings you change during the drive, and when Dryverpunk's own keys (record, FFB on/off, gearbox, mark) or the wheel's FFB button were pressed. The keyboard itself is never read, so typing in the CET console, Steam/Discord overlays or other apps can't be recorded; the game input is only captured while you're actively driving with the game window focused and all menus, VR menus and the CET overlay closed (plus a 500 ms delay after any of them closes).

# 5. Upload it to a GitHub bug report

1. **Compress the `.drvp` file into a `.zip`** (skip this if you used **Make bug report zip**):
   GitHub issue forms don't allow raw `.drvp` file attachments. In Windows Explorer, right-click your `telemetry-<unix>.drvp` file:
   - **Windows 11:** **Compress to... → ZIP file**
   - **Windows 10:** **Send to → Compressed (zipped) folder**
   This creates `telemetry-<unix>.zip` in the same folder. (You can also copy the newest `dryverpunk_plugin-*.log` into that `.zip` if you want to attach both together, in addition to pasting the log snippet.)
2. **Open the bug report form:**
   Go to Dryverpunk's [New issue → Bug report](https://github.com/adam-huganir/dryverpunk/issues/new?template=bug.yaml) page on GitHub (requires a free GitHub account).
3. **Fill out the fields:**
   - **What happened:** Describe what you did, what you expected, and what happened instead. For the reverse gear example: *"Shifted my G923 H-shifter into Reverse while stopped in a Quadra Turbo-R with Manual gearbox on (`both`) and pressed the throttle, but the car stayed in Neutral."* If the drive had several attempts, mention roughly how many seconds into the drive the bug happened.
   - **Dryverpunk version:** Copy the version at the top of the **Dryverpunk** window in the CET overlay (for example `0.10.0-alpha.0`).
   - **Game version**, **Wheel and pedals**, **VR**, and **Settings changed from the defaults.**
   - **Plugin log:** Paste the end of the newest `red4ext\logs\dryverpunk_plugin-*.log`.
4. **Attach the `.zip` file:**
   Drag `dryverpunk-report-<unix>.zip` (or your own `telemetry-<unix>.zip`) directly into the **What happened** text box (or click **"Paste, drop, or click to add files"** at the bottom of the box). Wait for GitHub to finish uploading and replace the upload indicator with a Markdown file link, then click **Create**.

# 6. Turn the dump off afterward

When you finish recording your bug report, open **Mod Settings → Dryverpunk: Advanced → Debug** and turn **Record telemetry binary per drive** (or **Debug tools**) back **off**. Otherwise Dryverpunk will keep writing a new `.drvp` file every time you drive a car. You can delete old `telemetry-*.drvp` and `dryverpunk-report-*.zip` files from `bin\x64\plugins\cyber_engine_tweaks\mods\dryverpunk\` whenever you no longer need them.
