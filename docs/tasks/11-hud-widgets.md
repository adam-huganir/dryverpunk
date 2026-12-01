---
type: Task
title: "Task 11: HUD widgets"
description: "Can Dryverpunk draw its own in-game HUD widgets (FFB meter, steering wheel, drivetrain) with the game's UI system while driving?"
tags: [task, hud, ui, redscript, codeware]
status: draft
task_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-29
---

# Question

Can Dryverpunk show what the wheel and car are doing while you play, as HUD widgets drawn with the game's own UI system (ink widgets) and not a CET window? The first set:

- **FFB meter:** the left/right push and its parts, the vibration and which cue plays, the spring, damper and friction levels, and the safety gate.
- **Steering wheel:** a wheel in the bottom center that turns with the rim, with the car's front wheel angle.
- **Drivetrain:** gear, manual or automatic, stall, RPM, and the three pedals.

CET stays for the debug tools for now (the settings moved to the Mod Settings page on 2026-11-30).

# Pass

While driving, the three widgets show at the bottom center and follow the plugin's values every frame, without a hitch. They hide out of the car and in menus, each can be switched on and off in the settings (`hud.ffb`, `hud.drivetrain`, `hud.wheel`; off by default since 2026-11-30), and `hud.scale` resizes them.

# Approach

- **redscript** (`redscript/dryverpunk/hud.reds`, deployed to `r6/scripts/dryverpunk/`) builds the widgets in code: `inkCanvas`, `inkRectangle` and `inkText`, no `.inkwidget` assets.
- **[Codeware](../references/credits.md)** gives the HUD layer: `GameInstance.GetInkSystem().GetLayer(n"inkHUDLayer").GetVirtualWindow()`, with each widget attached by `Reparent` (from the Codeware wiki's User Interface section).
- **Updates:** a `ScriptableSystem` starts when the player attaches and reschedules itself every frame through the delay system (`DelaySystem.DelayCallback`, delay 0). The panel is built on the first frame the HUD layer exists and the player drives.
- **Data:** the plugin's global natives. `Dryverpunk_Ffb(i)` already had the FFB values; it gained the cue playing (index 28, `ffb::Cue`). New `Dryverpunk_Hud(i)` (`lib.rs` `Hud`): driving, gear, manual, stalled, RPM fraction, rim angle, wheel rotation, steering range, front wheel angle, full lock, the pedals, the widget switches, the scale and the bike flag. Since 2026-11-30 it also has the pad handbrake, the lever's axis and the two paddles (16–19), for the telemetry CSV only.
- **Wheel graphic:** a ring of 36 squares, three spokes and a red top mark in one canvas, turned with `SetRotation` by the rim angle (±half the wheel's rotation, so ±450° on the G923).
- **Check:** `task reds` compiles the script against the game's scripts and Codeware in `target/reds-check` (`scripts/reds_check.ps1`), without touching the game's cache. On an error `scc` opens a modal dialog, so the script watches the log, stops `scc` and prints the error.

# Result

In progress (2026-11-29). Built; compiles against game 2.5's scripts and Codeware 1.21 (`task reds`). Not yet seen in game. To check:

- That the HUD layer's virtual window is the right parent: the panel at the bottom center, in 3840 × 2160 units.
- That turning a canvas turns its children (the wheel's ring and spokes).
- The update cost of rescheduling every frame, and whether the delay system pauses with the game.
- The vibration bar's full scale: 0.4, the thump's cap (`THUMP_GAIN`), which a Dogtown drive hit in six crashes (`telemetry-20261129-205829.csv`); the other cues are 0.05–0.2.
- Placement against the game's own vehicle HUD (speedometer bottom right) and the motorcycle HUD.
