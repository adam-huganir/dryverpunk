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
- **How a rule is ported:** the agent explains what the old code did, the owner makes the open decisions, then either of them writes it. The agent reviews what the owner writes, and writes the tests.
- **Equivalence:** features stay, but ports don't have to match bit for bit. Driving decides.

| Area | Who |
| --- | --- |
| `gearbox`, `clutch` and its hook | Owner designs |
| Rules in `tick/` (PRND, blinker, autodrive follow, gating) and `transmission.rs` | Owner designs the rules; agent separates them from the plumbing |
| `ffb/` | Owner designs the types; agent ports the formulas |
| `settings/schema.rs` | Owner decides the content and defaults |
| `steer_taper`, `resistance`, `rev_lights`, VR dash mounts | Agent ports; owner reviews |
| Hook statics, `drvp`, telemetry, `directinput`, `profile`, `memscan`, `env_scan`, offsets, natives, `crates/binds/`, `crates/overlay/` | Agent ports |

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

# Deliberate differences from the old gearbox

Besides the gameplay changes above. Don't "fix" these back:

- **Starting:** the throttle doesn't restart an engine the driver switched off. In a gear that never stalls with the throttle pressed, the throttle and a push start both start it. A refused gear can't push start. A start input held in a menu doesn't switch the engine off.
- **Stalling:** with the slipping clutch, only a fully open clutch saves a choked engine or lets the starter turn. A dead engine doesn't hold the car if its gear was refused: the car rolls.
- **Gears:** a gear that is in stays in with the clutch pressed, so letting the clutch up too fast for it over-revs. The first lever move without the clutch after a paddle restart is refused like any other. A gear that goes in under 3 m/s is never rev matched.
- **Paddles:** both pressed on the same tick shift up. A paddle gear also steps down for the speed while a menu is open. A press that doesn't change the gear leaves a lever gear the lever's. They work without the H-shifter connected.
- **PRND:** no creep with the handbrake on. It starts in R when rolling backward over 1 m/s. A lever move in a menu sets the position at once.
- **Buzz and sounds:** the refusal buzz stops as soon as no gear is refused. A gear put in with the engine off has no exhaust effect, and neutral at a standstill forgets the last gear for the shift sound.

# To decide later

These change behavior, so they are the owner's call: the throttle and brake count as released up to 0.1 (`Axis::pressed`), but the throttle only up to 0.05 in `stall.rs`, and the brake only up to 0.05 for the PRND creep.

# Progress

- **Done:** `dryverpunk-logic` (`time`, `car`, `steering`), `dryverpunk-record` (`.drvp` v3, `Recording`, per-owner metadata, report zip), `dryverpunk-input` (`gearbox/` including `HShifter`, `Paddles`, `PrndSelector`, `SlippingClutch`, `RevMatch`, UDP telemetry, `frame` stream), `dryverpunk-ffb` (`ffb_model` stream), `dryverpunk-plumbing` (paths, env scan, saved settings). Old `crates/core/src/gearbox.rs` deleted.
- **Next:** Remaining in-game checks for the new gearbox, then steps 2–8 above.
