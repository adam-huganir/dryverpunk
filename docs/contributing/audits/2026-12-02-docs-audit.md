---
type: Audit Report
diataxis: record
title: Docs audit 2026-12-02
description: Wiki claims checked against the code changes since the 2026-11-30 audit (VR compatibility, Pause kill switch, linear steering, removed test push and HID++ lights), with the stale ones and their fixes.
tags: [audit, docs, meta]
status: stable
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-02
---

# Method

A follow-up to the [2026-11-30 audit](2026-11-30-docs-audit.md), scoped to what changed since it (`acacd5f..a112753`). First, the facts that changed in the code and the [log](../../log.md) were listed. Then every page was searched for the old value or name (that audit's Pass 2A), and each page was checked for three things: plans described as still open that are now built, "not yet tried" claims that no longer hold, and task frontmatter that disagrees with its result. Task pages keep their test history. Only their current-state claims were changed, and where old procedures name old keys, a note was added.

Changed facts searched for: kill switch F8 → Pause, the F10/F11 test push removed, `steer.curve` default 1.9 → 1.0 (`useAlternativeTurnUpdate` off), HID++ rev lights removed, CET plots and the old HUD widgets removed, the flat tire pull removed, `follow_position` no longer applying the steering curve, the `XInputSetState` detour added, and VR compatibility.

# Fixes

| Page | Was | Now |
| --- | --- | --- |
| [08.10 Safety gate](../../tasks/08-ffb/08.10-safety-gate.md) | The test steps used the F10/F11 test push and F8; the gate table had no VR rows | The steps turn the wheel instead and use Pause; the gate table covers VR focus and the VR menu slot; the old check tables are labeled as run with F8 |
| [08.2 Centering](../../tasks/08-ffb/08.2-centering.md), [08.9 Output shaping](../../tasks/08-ffb/08.9-output-shaping.md) | F8, "only input so far: the test push", "update rate: the game tick" | Pause, the effects feed it, the device thread's rate |
| [Safety rules](../../design/ffb/safety.md) | One paragraph mixing current gate logic with history | A list of what closes the gate, with the history in two sentences after it |
| [FFB model v1](../../design/ffb/model.md) | The original plan under an "as built, this changed" banner; "only the master gain is a setting"; autodrive "back through the steering curve" | An as-built summary with a per-effect table at the top, with the plan sections labeled; Mod Settings; mapped linearly |
| [Overview](../../design/overview.md) | The v2 list and the roadmap gave no status (VR wheel matching and the gearbox were listed as future work) | Status per v2 item and per phase |
| [Architecture](../../design/architecture.md) | Rumble capture "planned, not built" | `XInputSetState` is detoured and logged; mixing in is Phase 3 |
| [Task 4](../../tasks/04-xinput-steering-linearity.md), [Direct Wheel comparison](../../references/direct-wheel-comparison.md) | `steer.curve` 1.9 as the default | 1.0, with the game's squared turn branch turned off |
| [Task 5](../../tasks/05-vehicle-telemetry.md) | Reads feed "a few plots" | Plots removed 2026-12-01 |
| [Task 10](../../tasks/10-wheel-physics.md) | `task_result: pending`, "In progress" | Pass: the layout holds with 2.5 corrections and the FFB uses it; tire friction still open |
| [Task 11](../../tasks/11-hud-widgets.md) | `pending`, "Not yet seen in game" | Partial: runs in game (owner, 2026-12-01); later layout changes unseen |
| [Tasks index](../../tasks/index.md) | No result text for tasks 6, 8, 10, 11 | A short result for each |

# Not changed

- Test narratives and log entries that name F8, F10/F11 or curve 1.9 as they were at the time.
- "Not yet checked in game" claims that no log entry contradicts (for example 08.8 engine and drivetrain, the strict clutch in task 9).
