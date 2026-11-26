---
type: Task
title: "Task 9: Manual gearbox"
description: "Can Dryverpunk own the gearbox, with the H-shifter and clutch pedal choosing the gear through the transmission state found in memory?"
tags: [task, gearbox, transmission, memory, shifter]
status: draft
task_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-25
---

# Question

Can the G923's H-shifter and clutch pedal drive a real manual gearbox in game, without another mod?

# Background

- The script API can't change gear: the blackboard `GearValue` is a display copy, and `Vehicle/BlockChangeGear` only freezes the game's automatic ([log, 2026-11-25](../log.md)).
- MANUAL TRANSMISSION V10 (Nexus 28342) does it with a closed native plugin; working around its keyboard-oriented design was dropped in favor of owning the gearbox.
- The [memory scan](../memory-scan.md#transmission-state-2026-11-25) found the transmission state at `[vehicle+0x5f8]` (offsets in [Memory layout](../memory-layout.md#transmission)): target gear `+0x3a4`, engaged gear `+0x3a8`, previous gear `+0x3ac`, post-shift RPM `+0x3b0`, shift timer `+0x38c`.
- Write tests 1–3 and the `BlockChangeGear` run ([memory scan findings](../memory-scan.md#transmission-state-2026-11-25)):
  - Target and engaged gear written together engage the gear; the engaged gear decides the drive.
  - Neutral as engaged −1 with a real target gear is safe; **target −1 while moving crashes** (gear table index).
  - With the automatic on, its shift attempts set the post-shift RPM and surge the car; `BlockChangeGear` stops them (timer idle, the HUD gear follows the target gear).
  - Each gear holds a minimum speed: about 1.4 m/s in 1st and 7.8 m/s in 2nd with no throttle; RPM read 800 throughout.

# Implementation (first version, 2026-11-25)

- **Plugin** `plugin/src/gearbox.rs`, each tick while enabled, focused and driving:
  - H-shifter: 1–6 → that gear (clamped to the car's forward gears), R → 0, neutral → engaged −1.
  - Target gear = the last real gear selected (never −1); engaged gear = that gear, or −1 in neutral or with the clutch in.
  - Clutch: the clutch pedal past half, or automatic while braking over 0.6 or braking below 4 m/s (each gear holds a minimum speed, so a stop needs it).
  - Safety: reads both fields first and writes only if they hold gear values (−1 to the forward gear count) and the pointer looks valid; otherwise the overlay's `gearbox` line says why.
- **CET** `cet/dryverpunk/gearbox.lua`: the **Manual gearbox** checkbox in the Dryverpunk window turns on `Vehicle/BlockChangeGear` (restored on uncheck or unload) and the plugin side, which stays off if the option can't be set; pushes the car's forward gear count (TweakDB gear table entries minus the first, reverse). The gear table is cleared on every car change, and the count is 0 when there's no table or the telemetry update fails, so the plugin never writes with the previous car's count.
- **Gear table readout** (`telemetry.lua`): the Drive model section and the methods dump list each gear's record, minSpeed, maxSpeed, min/max engine RPM and torque multiplier.

# Test in game

Direct input mode, a throwaway save, F6 recording on.

1. Drive model section: check the gear table, and whether 1st and 2nd's minSpeed match the 1.4 and 7.8 m/s measured.
2. Tick **Manual gearbox**. The overlay's `gearbox` line should read `on, gear N (engaged N)`.
3. 1st from a stop, then 2nd, 3rd while accelerating: does each engage and pull? Does the HUD gear follow?
4. Neutral (shifter in neutral) while moving: coasting, free revs.
5. Clutch pedal while moving: same as neutral; release: the gear re-engages.
6. Brake to a stop in 2nd or higher without the clutch: the automatic clutch should let the car stop instead of the gear's minimum speed pushing it.
7. Reverse: select R at a stop and try **both** pedals: which one drives backward? (Not handled yet; the game may drive reverse on its Decelerate input.)
8. Untick: the automatic should take over again.

# Open questions

- Reverse: which pedal drives in gear 0, and should the pedals swap?
- Each gear's minimum speed: lower it in TweakDB (startup tweaks) so a high gear at low speed lugs instead of launching the car?
- RPM: does the game compute RPM from the speed's place in the gear band? Then RPM below a gear's band may be wrong.
- Stalling, engine braking, the post-shift RPM and shift timer (`+0x3b0`, `+0x38c`) for a realistic shift.
- The paddles as a sequential alternative.

# Result

Pending: built, not yet checked in game.
