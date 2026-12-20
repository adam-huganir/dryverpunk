---
type: Task
title: "Task 16: Hand rewrite of the core crate"
description: "Can the core crate (src/), written by AI, be rewritten by hand in a more object-oriented style, module by module, while an equivalence harness proves it behaves exactly the same?"
tags: [task, refactor, core, testing]
status: draft
task_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-19
---

# Question

The core crate `dryverpunk` (`src/`, about 15k lines and 208 unit tests) was written by AI. The owner is rewriting it by hand in their own style. Can the rewrite replace it with no change in behavior? Plugin code that doesn't need the game can move into the core along the way. The plugin's 114 `static`s, its hooks and its tick loop are phase 2, with their own plan once the core is done.

# Roles

- **The owner writes all of `core/`**, its unit tests included. Agents never edit files there ([`AGENTS.md`](https://github.com/adam-huganir/dryverpunk/blob/main/AGENTS.md)).
- **Agents write** a brief before each module (under `16-core-rewrite/`, no code), the equivalence harness in `equiv/`, and review comments on the owner's code.

# Rules

- **`src/` is frozen as the oracle**, the reference the harness compares against. A behavior fix during the rewrite goes into both crates, or waits until the switch. If the old behavior looks wrong, the new code still copies it: note it in the module's brief, and fix it in both crates after the switch.
- **Every piece gets its own branch** (`v1/core-<module>`), cut from and merged back into `v1/core-rewrite-setup` until the switch merges it into `main`. The PR title is `refactor(core): rewrite <module>`.
- **The `.drvp` format is free to change.** Recordings are our own debug format, so the rewrite may reshape them (streams, columns, encoding) rather than copy them byte for byte. What has to hold is that a recording still carries what the old one did. The checks are: the new writer's files read back through the new reader with the same values that were written, `scripts/drvp_decode.py` and the overlay (`overlay/src/input/`) read them, and the file `VERSION` goes up when the layout changes. The decoder and the overlay change in the same PR as the format. The `frame` stream (`telemetry_export`) follows the same rule.
- **Version `1.0.0-beta.0`.** The rewrite ships as 1.0. The version is already bumped on the setup branch (`v1/core-rewrite-setup`), so CI's version check fails there until the switch is ready to merge.
- **The pre-commit hooks skip `core/` until the switch.** rustfmt skips it, and clippy skips it and `equiv/`, because `equiv/` builds `core/` and clippy would lint it there (`.pre-commit-config.yaml`, marked temporary). `task check` and CI still check both. Remove the excludes at the switch.
- **`core/` doesn't ship until the switch.** It isn't in `RELEASE_PATHS` (`scripts/release.py`), so module PRs that touch only `core/`, `equiv/` and `docs/` need no version bump.

# Style targets

These are what reviews check against.

- **Constants become config fields.** Tuning constants such as `WRONG_WAY_SPEED`, `SHIFT_LIFT` and `REV_MATCH_MARGIN` become fields of config structs owned by the object that uses them. `impl Default` holds today's values, and the harness checks them against the old constants.
- **Free functions become methods.** `gearbox::decide`, `stall_speeds`, `route_pedals`, `matched_rpm` and similar move onto the types that own their data.
- **Time is passed in** as `now: Instant` or through a clock, never read inside the type.
- **The owner decides, module by module,** on a trait for the FFB effects, builders for the long input structs, and newtypes for units.

# Equivalence harness

`equiv/` depends on both crates: `old` (`src/`) and `new` (`core/`). `task equiv` runs it with 1,024 cases per property test, as CI does (`CASES=N` sets another count). `task check` runs it as part of the workspace tests.

- `equiv/src/compare.rs`: `assert_same` compares two values bit for bit through their `Debug` text, which needs no `PartialEq` on the old types. `close` allows an ulps tolerance, only where reordered float arithmetic justifies it, with the reason written at the call. `assert_same_bytes` is for encoders.
- `equiv/src/recordings.rs`: every `.drvp` in `equiv/recordings/` (git-ignored), parsed by the old reader, for the replay tests.
- `equiv/tests/oracle.rs`: with the clock passed in, the old FFB model and shaper give the same output for the same frames from any start time. Every old-versus-new comparison depends on this.
- One file per module, `equiv/tests/<module>.rs`. Each starts with an adapter, a small function that turns the new API's inputs and outputs into the old one's, so the new API can be designed freely. Each module gets three kinds of check:
  - the old module's own test scenarios, run against both crates;
  - property tests on random inputs, and, for stateful types, random tick sequences compared at every step;
  - byte goldens for the encoders that talk to other programs: the `forza` packets and `zip`.
- `equiv/tests/replay.rs`: real drives fed through old and new, tick by tick. For now it only checks that each recording in the folder parses.

**The one change to the oracle** is a time seam, which keeps behavior the same: `Ffb::new_at`, `Ffb::effects_at` and `Shaper::new_at` take the time, and the old methods call them with `Instant::now()`. The safety gate already takes `now`.

# Order

Leaves first, from the crate's own dependencies:

| # | Module(s) | Checked by |
| --- | --- | --- |
| 1 | `signal`, `steering`, `drag`, `car` ([brief](16-core-rewrite/01-signal-steering-drag-car.md)) | property tests |
| 2 | `pad`, `input` | property tests |
| 3 | `clutch` | stateful sequences, its 19 scenarios |
| 4 | `zip`, `drvp` | `zip` byte goldens; `drvp` round trips through the new reader, `drvp_decode.py --self-test`, the overlay reading it |
| 5 | `ffb` (types, base, the effects, shaper, safety, `Ffb`) | per-effect properties, sequences, replay |
| 6 | `gearbox`, in 4–5 steps | its 74 scenarios, long sequences, replay |
| 7 | `telemetry_export` | byte goldens on the Forza packets; the `frame` stream carries the same values |
| 8 | `profile`, `directinput` | exact table comparisons; the probes on the bench |

**Plugin code that moves into the core** (candidates: `tick/mapping.rs`, `tick/prnd.rs`, `input/latch.rs`, the pure math in `game/wheel_phys.rs` and `game/transmission.rs`, `settings/value.rs`) goes through the same loop, with the plugin's version as the oracle. `plugin/Cargo.toml` gets `rlib` next to `cdylib` so `equiv` can call it. The plugin copy stays until the switch.

# Each module

1. Brief (agent): `16-core-rewrite/<nn>-<module>.md`. It covers what the module does, its public API and its callers in `plugin/`, every constant, the edge cases, and the old tests in plain words.
2. Design (owner): a sketch of the types, which an agent can check against the brief.
3. Write (owner): the module and its unit tests.
4. Harness (agent): the adapter and the checks in `equiv/tests/<module>.rs`.
5. `task equiv`: for each difference, an agent explains where and why the two diverge, and the owner fixes it.
6. Review (agent, comments only): what the harness can't see (threads, `Drop`, panics, `unsafe`) and how well the code meets the style targets.
7. PR, plus an entry in the [log](../log.md).

# The switch

1. Point `plugin/` and `examples/` at `core/` (the owner writes it; an agent reviews it).
2. Record the replay outputs from the old crate as golden files, then delete `src/`. Make the root `Cargo.toml` a workspace only, add `core/` to `RELEASE_PATHS`, remove the temporary `core/` excludes from `.pre-commit-config.yaml`, and update [Development](../contributing/development.md#layout) and [Architecture](../design/architecture.md).
3. Make a version bump PR, run `task check`, try the probes on the bench, and drive in game. Each area goes on the [In-game checks](../contributing/in-game-checks.md) list until it passes.

# Result

Pending. Step 0 (the harness, the time seam, the empty `core/` crate) is done; no module has been rewritten yet.
