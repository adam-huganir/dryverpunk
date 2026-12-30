---
type: Convention
title: Code style
description: Rust conventions for comments, naming, units, types, constants, errors, and tests.
tags: [rust, style, conventions]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-20
---

Target style for the 1.0 rewrite ([Task 16](../tasks/16-core-rewrite.md)):

- **Comments:** Offensively concise. No history (dates, prior versions, test runs, decisions — put those in the commit and PR description). No "why" unless code looks wrong deliberately or names can't carry the concept. Public fns: one short `///` line. Module header: at most one short paragraph. No wiki/measurement links except license credits.
- **Naming:** Self-explanatory at call site (`game_brakes_on_throttle`, not `throttle_brakes`); booleans name every true case; literal words (no slang); full words except `dt`, `rpm`, `ffb`, `deg`; Dryverpunk's own terms inside, game names only at the memory/API boundary.
- **Units:** Suffix in variable name (`speed_m_s`, `heading_rad`) locally; newtype or enum across modules.
- **Types & functions:** Mirror real-world structure (`car.drivetrain.gearbox.current_gear`), separating simulated state (`car.engine.simulated`) from game reads. Read-only parent access via `InCar<T>`. Put behavior as methods on data owners, and a stateless rule that belongs to a type as a private function in its `impl`; use traits for variants (H-shifter/paddles/PRND); keep fields private on behavior types and pub on plain data/config. Replace loose hook statics with per-subsystem owners.
- **Constants & config:** Measured facts are `const` (unless per-car/device); feel values live in config structs with `Default` referencing named top-of-file constants.
- **Errors, size, tests, deps:** Typed `Result` (`thiserror`) at boundaries (memory, device, files). Split aggressively (one concept per file, short functions). Inline only tiny tests; put larger tests in `tests/`. Keep dependencies light (hand-written unit newtypes, not `uom`).
