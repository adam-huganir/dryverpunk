---
type: Convention
title: Code style
description: Rust conventions for comments, naming, types, functions, constants, errors, and tests.
tags: [rust, style, conventions]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-20
---

Target style for the 1.0 rewrite ([Task 16](../tasks/16-core-rewrite.md)):

# Comments

- Offensively concise: one short `///` line on a public function, one short paragraph at most on a module.
- No history (dates, prior versions, test runs, decisions): put it in the commit and PR description. No wiki or measurement links except license credits.
- No "why", unless the code looks wrong deliberately or the names can't carry the idea. Then a few words at the end of the line: `// up wins`.
- Always: `// SAFETY:` on each `unsafe` block, and `# Safety`, `# Errors` and `# Panics` in public docs where they apply.

# Naming

- Self-explanatory where it's used: `game_brakes_on_throttle`, not `throttle_brakes`.
- Literal, not slang: `rev_up`, not `blip`. Standard terms stay (`throttle`, `stall`).
- Full words except `dt`, `rpm`, `ffb`, `deg`. No single letters outside tiny closures.
- A call may read as a clause (`gears.rpm_for(gear, speed_m_s)`), without repeating its arguments in the name. Don't force it.
- A `bool` reads as a statement and covers every case where it's true, the first tick included: `in_reverse`, `wait_restarted`.
- A constructor is `new` when its source is obvious. From one struct it's a `From` implementation (see [Types](#types)), else `from_x`: `from_speed(speed_m_s)`.
- Dryverpunk's own terms inside; game names only at the memory/API boundary.
- Units spelled out in the name (`speed_m_s`, `heading_rad`); a newtype or enum once the value crosses modules.

# Types

- Mirror the real thing (`car.drivetrain.gearbox.current_gear`), and keep simulated state (`car.engine.simulated`) apart from game reads. Read-only parent access via `InCar<T>`.
- Start from an enum of the states or cases and `match` on it. A state carries its own data (`Stalling { stall_cause, stalled_at }`), not `Option` fields beside it.
- Name every variant of our own enums in a `match` instead of `_`, so a new one is a compile error.
- An enum where a `bool` would need explaining: `StartedBy::{Button, Throttle}`.
- Something used in one place isn't its own type, unless it has its own state and rules; then it stays private to its file.
- Variants of one thing share a trait (H-shifter, paddles and PRND are each a `Shifter`).
- Use Rust's own traits where they fit (`From`, `TryFrom`, `Default`, `Display`, `FromStr`, `Iterator`) instead of a method that does the same.
- Built from one struct: `impl From<Pedals> for GamePedals`, or `TryFrom` if it can fail. From a bare number or several arguments: a named constructor.
- Import the enum, not its variants (`Step::Up`). Use `Self` inside its `impl`.
- Fields are private on types with behavior, pub on plain data and config.
- Per-subsystem owners instead of loose hook statics.

# Functions

- Behavior is a method on the type that owns the data; a stateless rule that belongs to a type is a private function in its `impl`.
- Short enough to see whole, one concept per file.
- A rule returns its decision and its owner applies it to the car.
- Pass the whole `&Car` or `&Controls`, not a list of their values.
- Time comes in as `now: Instant`; logic never reads the clock.
- Call a stateful `update` every tick, then decide whether to use the result. `a.update() || b.update()` skips the second: call both first.

# Constants & config

- No, or minimal, magic numbers in functions, `Default` included: each value is a verbosely named const at the top of the file.
- Measured facts are consts. Feel values are fields of a config struct, whose `Default` uses `DEFAULT_` consts.
- What differs per car, wheel or shifter is passed in, not a const.
- `Duration`, not a number of milliseconds. Floats are `0.0`, not `0f32`.

# Errors & dependencies

- Typed `Result` (`thiserror`) at boundaries (memory, device, files). A case that happens normally gets a value, not a `panic!`.
- Prefer a small established crate to hand-written code; nothing heavy (hand-written unit newtypes, not `uom`).

# Changes & tests

- Replaced behavior is deleted, not kept as a setting, mode or fallback.
- Moving code only moves it: no new behavior in the same step.
- Only tiny tests are inline. Larger ones go in `tests/`, or in their own file beside the code if they need private items; nothing is made public just for a test.
