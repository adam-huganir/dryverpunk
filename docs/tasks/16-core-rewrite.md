---
type: Task
title: "Task 16: Restyle and split for 1.0"
description: "Scope, priorities, design decisions, and progress for the 1.0 rewrite and crate split."
tags: [task, refactor, style, architecture]
status: draft
task_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-20
---

# Goal & ownership

Split the workspace into modular crates ([Split into mods](../design/mod-split.md)) and restyle all code to [Code style](../contributing/code-style.md) without losing features.

- **Owner** designs subjective areas (gameplay rules, feel tuning, UX/defaults) and may write any part directly.
- **Agent** ports objective areas (formats, protocols, device/memory plumbing, formulas) after getting a shape sketch approved, adapts callers, and never rewrites owner-written code without asking.

# Priority order

0. Settle [Split into mods](../design/mod-split.md) and create crates *(done)*.
1. `gearbox` (`crates/input/src/gearbox/`) from [Gearbox rules](../design/gearbox-rules.md) *(done, merged)*.
2. Plugin-side rules (`transmission.rs`, PRND, blinker, autodrive) into clean types *(in progress)*.
3. `ffb`: effect trait + config structs.
4. `clutch` + hook.
5. Settings content/defaults review.
6. Objective core areas (one approved sketch at a time).
7. Plugin plumbing (subsystem owners instead of statics, split `tick/mod.rs`, typed memory errors).
8. `crates/binds/` and `crates/overlay/`.

# Key decisions

- **One DLL for 1.0:** Separate crates stay; splitting into multiple DLLs waits.
- **Real-car gearbox model:** `Car` → `Drivetrain` → `Gearbox`/`Clutch`; `InCar<T>` gives parts read-only car context; `Decision::game_gear` is separate from `current_gear`.
- **Tracked controls:** `Controls::update(&raw, now)` tracks press/change state once per tick via `Axis`/`AxisGroup` (integer DirectInput readings) so rules never store previous input values.
- **Gameplay changes in new gearbox:**
  - Paddles act like a real dual clutch (strict clutch only affects H-shifter; over-revving paddle downshifts are refused rather than queued).
  - Handbrake opens auto-clutch at any speed with throttle released.
  - Real gear ratios are standard; every gear stalls at its idle speed (`gearbox.stall_share` and `gearbox.game_shift` removed); 2nd pulls away with throttle above idle margin.
  - Throttle start keeps current gear; strict clutch keeps 0.5 s stall recovery.
  - 7-gear H-shifters supported (`wheel.shifter_gears`).

# Progress

- **Done:** `dryverpunk-logic` (`time`, `car`, `steering`), `dryverpunk-record` (`.drvp` v3, `Recording`, per-owner metadata, report zip), `dryverpunk-input` (`gearbox/` including `HShifter`, `Paddles`, `PrndSelector`, `SlippingClutch`, `RevMatch`, UDP telemetry, `frame` stream), `dryverpunk-ffb` (`ffb_model` stream), `dryverpunk-plumbing` (paths, env scan, saved settings). Old `crates/core/src/gearbox.rs` deleted.
- **Next:** Remaining in-game checks for the new gearbox, then steps 2–8 above.
