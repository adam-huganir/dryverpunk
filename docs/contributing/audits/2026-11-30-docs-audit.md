---
type: Audit Report
diataxis: record
title: Docs audit 2026-11-30
description: Claims in the wiki and README checked against the code at c86d81a, with the false or stale ones, their fixes, and the wiki-convention problems found.
tags: [audit, docs, meta]
status: draft
resource: https://github.com/2389-research/documentation-audit
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-30
---

# Method

This audit follows the [documentation-audit](https://github.com/2389-research/documentation-audit) skill (2389 Research): pull checkable claims out of each page, check each one against the code, then search every page for more instances of each false pattern (Pass 2A) and compare what the repo holds with what the docs list (Pass 2B). Two of its rules were dropped because they conflict with [OKF](../wiki-conventions.md):

- **Report location and form.** The skill writes `docs/audits/AUDIT_REPORT_YYYY-MM-DD.md` with no frontmatter. Here the report is an OKF concept page: kebab-case name, frontmatter, listed in [audits/](index.md), and logged.
- **Skipping plans and design docs.** The skill skips them as historical. In this wiki every page is current knowledge with a `status`, so all pages were audited. Test narratives in task pages and `log.md` entries were read as history: only their current-state claims (constants tables, result lines, "how it works" text) were checked.

Commit `c86d81a` (main). Scope: `README.md` and all 46 pages under `docs/`.

# Summary

| Check | Count | Result |
| --- | --- | --- |
| Backticked file paths (`file_ref`) | 346 | Every repo path exists. The misses are game-side or runtime files (`telemetry-*.csv`, `user.ini`, `inputUserMappings.xml`) or historical log entries. |
| Backticked code constants (`symbol_ref`) | 30 | 4 current-state misses (08.1, 08.9); the rest are in "Replaces" columns or historical narrative. |
| Settings keys and defaults (`config_default`) | 57 keys | All keys documented, every default matches `plugin/src/settings.rs`. 1 false count (shifted ints). |
| CLI flags and task commands (`cli_command`) | 7 flags, 14 tasks | All exist; 1 incomplete description (`task deploy`). |
| Memory offsets (Pass 2B) | All offsets in `gearbox.rs`, `wheel_phys.rs`, `vehicle_input.rs` | All on [Memory layout](../../internals/memory-layout.md) except one wheel field. |
| FFB constants and frequencies in task 8 pages | about 40 | All match `plugin/src/ffb.rs` except the 08.1 table. |
| Page frontmatter and indexes (OKF) | 46 pages | 2 undeclared types, 7 result lines that contradict `task_result`, 1 status mismatch, 11 index descriptions out of step. |
| **False or stale claims** | **23 in the docs**, plus 3 code comments | Below, grouped by pattern. About 1 in 20 of the checked claims. |

# False claims requiring fixes

## Settings moved to Mod Settings; pages still say CET window or checkbox

Root cause: the 2026-11-30 move ([Settings](../../using/settings.md#how-it-works)) updated the settings page but not every mention.

| Page | Line | Claim | Reality | Fix |
| --- | --- | --- | --- | --- |
| [overview.md](../../design/overview.md) | 50 | Phase 1 settings "in the CET settings window" | Mod Settings page in the game menu | "on the Mod Settings page" |
| [architecture.md](../../design/architecture.md) | 44 | CET Lua reads values "for the CSV and the export window" | The export window is now a section of the Dryverpunk window, debug only | "the export telemetry section" |
| [architecture.md](../../design/architecture.md) | 50 | Settings "cover the wheel mapping, input mode, steering, the FFB master gain and the gearbox" | Also the FFB effect switches, engine buzz and shift kick, minimum force, rev lights, pad buttons, external handbrake, HUD and debug (`settings.rs`) | List the groups or link the table |
| [hardware/wheels.md](../../using/hardware/wheels.md) | 39 | "The settings window shows that mapping at the top" | Shown by the CET Dryverpunk window (`Dryverpunk_Wheel()`) | "The CET Dryverpunk window shows that mapping" |
| [risks.md](../../design/risks.md) | 27 | "Restored when the box is unticked" | It's the `gearbox.manual` setting (or the − button) | "when `gearbox.manual` is turned off" |
| [tasks/09-manual-gearbox.md](../../tasks/09-manual-gearbox.md) | 41 | "the **Manual gearbox** checkbox in the settings window" | `gearbox.lua` follows the `gearbox.manual` setting (`Dryverpunk_Setting`) | Describe the setting |
| [tasks/09-manual-gearbox.md](../../tasks/09-manual-gearbox.md) | 56 | Test step "Untick" | Turn `gearbox.manual` off | Reword |
| [tasks/11-hud-widgets.md](../../tasks/11-hud-widgets.md) | 21 | "CET stays for the settings and the debug tools for now" | Settings left CET on 2026-11-30 | "CET stays for the debug tools" |
| [tasks/08-ffb/08.9-output-shaping.md](../../tasks/08-ffb/08.9-output-shaping.md) | 60 | `GAIN` 0.8 listed as a code constant | Now the setting `ffb.gain` (default 0.8) | Replace with `ffb.gain` |

## + and − buttons: "FFB on / off"

Root cause: an earlier 2026-11-30 change made + and − FFB on and off; a later one the same day made − toggle the manual gearbox (`src/profile.rs`: `ffb_toggle_button: 18`, `gearbox_toggle_button: 19`). [Input mappings](../../using/input-mappings.md) and [Settings](../../using/settings.md) are right.

| Page | Line | Claim | Fix |
| --- | --- | --- | --- |
| [hardware/wheels.md](../../using/hardware/wheels.md) | 30 | Row "FFB on, off: 18 (+), 19 (−)" | "FFB toggle, gearbox toggle: 18 (+), 19 (−)" |
| [hardware/g923.md](../../using/hardware/g923.md) | 64 | "+ and − turn force feedback on and off" | "+ toggles force feedback, − the manual gearbox" |
| `src/profile.rs` (code comment) | 100 | "+ 18 and − 19 are FFB on/off instead" | Same fix in the comment |

## Wheel capability statements that predate paddles and the handbrake lever

| Page | Line | Claim | Reality | Fix |
| --- | --- | --- | --- | --- |
| [README.md](https://github.com/adam-huganir/dryverpunk/blob/main/README.md) | 14 | "the plugin opens the first Logitech force-feedback device" | `Wheel::open` (`src/wheel.rs:386`) opens a force-feedback device with a known profile, else any DirectInput "driving" device with the generic profile, so non-Logitech wheels open too ([Wheels](../../using/hardware/wheels.md) has it right) | "opens a known wheel, else the first force-feedback wheel, with a generic mapping" |
| [hardware/wheels.md](../../using/hardware/wheels.md) | 54 | "The manual gearbox needs the H-shifter" | `gearbox.shift_mode` paddles works without one ([task 9](../../tasks/09-manual-gearbox.md#paddle-shifting)) | "needs the H-shifter or two paddle buttons" |
| [hardware/wheels.md](../../using/hardware/wheels.md) | 55 | "the plugin reads one device" | The external handbrake is a second device (`plugin/src/handbrake.rs`) | "reads pedals only from the wheel device" |

## Settings mechanics

| Page | Line | Claim | Reality | Fix |
| --- | --- | --- | --- | --- |
| [settings.md](../../using/settings.md) | 18 | "the six '-1 = profile' settings (four axes, the reverse and handbrake buttons)" are shifted | `int_offset` shifts every int whose minimum is below 0: eleven settings (four axes, reverse, handbrake, both paddles, both toggles, `handbrake.axis`) | List all eleven, or say "every int setting that can be -1" |
| [input-mappings.md](../../using/input-mappings.md) | 24 | "Setting `input.pad_buttons` (on) turns the pass-through off" | Turning it **off** turns the pass-through off | "Turning `input.pad_buttons` off (it's on by default) turns the pass-through off" |

## Planned features described as built

| Page | Line | Claim | Reality | Fix |
| --- | --- | --- | --- | --- |
| [architecture.md](../../design/architecture.md) | 32, 47 | The diagram and the Components table list an `XInputSetState` hook and "Rumble capture" | No `XInputSetState` hook exists (only `XInputGetState`, `plugin/src/xinput.rs`); it's Phase 3 and [task 6](../../tasks/06-rumble-source.md) is pending | Mark the row "(planned, Phase 3)" |

## Stale constants and build facts

| Page | Line | Claim | Reality | Fix |
| --- | --- | --- | --- | --- |
| [tasks/08-ffb/08.1-aligning-torque.md](../../tasks/08-ffb/08.1-aligning-torque.md) | 105–109 | Constants table: `ALPHA_SLIDE_DEG` 40°, `MECH_TRAIL` 0.25, `ALIGN_GAIN` 0.35 | Version 3b in `ffb.rs`: no `ALPHA_SLIDE_DEG` (the trail comes from grip in use, `GRIP_LIMIT` 1.2 g), `MECH_TRAIL` 0.1, `ALIGN_GAIN` 0.5 | Label the table "version 2" or update it to the current constants |
| [development.md](../development.md) | 60 | `task deploy` copies "the DLL and PDB … and the CET mod" | It also copies `redscript/dryverpunk/*.reds` to `r6/scripts/dryverpunk/` (`Taskfile.yaml`; the Layout row on the same page says so) | Add the redscript |
| [development.md](../development.md) | 77 | The CI fmt step is advisory because "the code has never been run through rustfmt" and formatting "would conflict with the open FFB branch" | The FFB branch merged in PR #1 (2026-11-26), `cargo fmt --all --check` passes on `main`, and the pre-commit hook runs rustfmt | Drop `continue-on-error` in `ci.yaml` and update the text |
| [references/tools.md](../../references/tools.md) | 15 | red4ext-rs-bindings is "for the planned in-game UI" | Already used for `VehicleObject`, `BikeObject`, `GameObject` (`vehicle_input.rs:33`) | "used for the vehicle and bike class checks" |
| [ffb/safety.md](../../design/ffb/safety.md) | 21 | The gate "asks the game's time system (paused) and photo mode system each tick" | Since 2026-11-30 the time system's paused state no longer closes the gate (`lib.rs:1082`; [08.10](../../tasks/08-ffb/08.10-safety-gate.md) is current). The doc comments at `ffb.rs:386` and `ffb.rs:463` say the same stale thing | "asks the photo mode system and the time dilation each tick"; fix the two comments |
| [memory-scan.md](../../internals/memory-scan.md) | 24 | "each pointer's target (`0x400` bytes) becomes a region" | `[vehicle+0x2D0]` (wheeled physics) is copied at `0x1000` (`LARGE_CHILDREN` in `memscan.rs`) | Mention the exception |

## Gap (Pass 2B)

| Item | In code | In docs | Fix |
| --- | --- | --- | --- |
| Wheel block field `+0x18C` | `WHEEL_FIELDS` in `wheel_phys.rs` (CSV column `u18C`) | Not in [Memory layout](../../internals/memory-layout.md#wheel-runtime-data) | Add a row (unknown) |
| `plugin/src/lib.rs`, `ffb.rs`, `vehicle_input.rs`, `xinput.rs`, `src/lib.rs` | Source files | Not in the [Development](../development.md#layout) layout table (`ffb.rs`, `vehicle_input.rs` and `xinput.rs` are in [Architecture](../../design/architecture.md)) | Add rows or point the table to Architecture |

# Wiki-convention problems (OKF)

| Page | Problem | Fix |
| --- | --- | --- |
| [development.md](../development.md), [memory-scan.md](../../internals/memory-scan.md) | `type: Guide`, which isn't in the conventions' type list | Add `Guide` to the list in [Wiki conventions](../wiki-conventions.md#format) (done with this report, along with `Audit Report`) |
| [08.1](../../tasks/08-ffb/08.1-aligning-torque.md) (line 166), [08.2](../../tasks/08-ffb/08.2-centering.md) (68), [08.3](../../tasks/08-ffb/08.3-damping-friction.md) (65), [08.6](../../tasks/08-ffb/08.6-impacts.md) (64) | `# Result` opens with "Pending." while `task_result: pass` | Lead with the verdict ("**Pass** (2026-11-25) …"), keep the run history after it |
| [08.10](../../tasks/08-ffb/08.10-safety-gate.md) (72) | Result opens "Partial" while `task_result: pass` | Same |
| [08.7](../../tasks/08-ffb/08.7-slip-effects.md) (80) | Result is only "Pending." while `task_result: partial`; the page itself records wheelspin and slip cues felt in game | Write the partial result |
| [tasks/09-manual-gearbox.md](../../tasks/09-manual-gearbox.md) | `task_result: pass` with `status: draft`; the conventions say a finished task is `stable` | Set `status: stable`, or `task_result: partial` while the strict clutch is unchecked in game |
| [index.md](../../index.md) (6 entries), [tasks/index.md](../../tasks/index.md) (5 entries) | Index descriptions differ from the pages' `description` (overview, architecture, risks, memory layout, memory scan, wiki conventions; tasks 3, 4, 5, 9, 10), which the conventions say is reused | Copy the frontmatter text, or allow the task index to append the result and say so in the conventions |
| [log.md](../../log.md) | Title "cyber-dryver wiki log", the old project name | "Dryverpunk wiki log" |

# Fixes applied

2026-11-30, the same day: every false claim, gap and convention problem above is fixed as suggested, including the three code comments, and the CI fmt step now blocks (`continue-on-error` removed from `ci.yaml`). Choices made along the way:

- **Task 08.1:** the constants table now lists the current values, with the version 2 values in a sentence above it.
- **Task 9:** `status: stable`, keeping `task_result: pass`; the open in-game checks stay listed on the page.
- **Index descriptions:** the root index copies the frontmatter descriptions. The task index keeps its short results after the description, and the [conventions](../wiki-conventions.md#indexes-and-log) now allow that.

# Human review queue

- [ ] [settings.md](../../using/settings.md) line 19: whether Mod Settings fills in saved values before or after the service registers ("isn't confirmed either way").
- [ ] [Task 11](../../tasks/11-hud-widgets.md): the HUD widgets haven't been seen in game.
- [ ] [External handbrake](../../using/hardware/handbrake.md): untested with a real lever.
- [ ] [G923 rev lights](../../using/hardware/g923.md#rev-lights): not yet checked in game with the RPM driving them.
- [ ] `plugin/build.rs`: `redscript/` isn't in `SOURCE_PATHS`, so a build with edited `.reds` files isn't marked `.dirty`, though the release ships them. Decide whether it should be.
- [ ] [tasks/index.md](../../tasks/index.md) line 11: task 5's "no steering angle or tire data" is true for scripts but [task 10](../../tasks/10-wheel-physics.md) reads both from memory; consider "no script-visible …".
- [ ] Only tasks 1 and 2 carry `verified`. Hardware facts marked "Confirmed" (memory layout, G923 device map) have no `verified` entry; add one where the owner has checked them.

# Verified true (selected)

Every settings key and default; every Taskfile command; CI and release workflow behavior (tag check, prerelease on a hyphen, zip layout); `build.rs` version rules; safety constants (100 ms watchdog, 0.5 s fade, 0.95 time dilation, `SLOWED_TIME` in `lib.rs`); the rev-light protocol and pacing (0x807A, `0xFF43`/`0x0602`/`0x0604`, software ID `0xD`, 50 ms, 1 s, 60%/93%); handbrake hysteresis 0.1 and 5 s retry; the input offsets `0x264`–`0x278`; the G923 profile values; the road-surface table; and the frequencies and strengths in tasks 08.5–08.8.
