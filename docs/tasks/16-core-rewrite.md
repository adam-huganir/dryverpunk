---
type: Task
title: "Task 16: Restyle and split for 1.0"
description: "Can the code be split into separate mods and brought to the owner's style, with the owner designing the subjective parts and an agent porting the rest, while every feature keeps working as it does now?"
tags: [task, refactor, style, architecture]
status: draft
task_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-20
---

# Question

The code was written by AI and isn't in the owner's style ([Code style](../contributing/code-style.md)). Can it be split into separate mods ([Split into mods](../design/mod-split.md)) and restyled for 1.0, keeping every feature as it is now?

# Who does what

- **The owner designs the subjective areas,** meaning gameplay rules, feel tuning, and UX and defaults. He designs their types, and writes any part he wants.
- **An agent ports the objective areas** to the style guide: formats, protocols, device and memory plumbing, and formulas. For each area it sketches the shape first, and ports only after the owner approves the sketch. It also adapts callers, and never rewrites the owner's code without asking.

# Behavior

Features stay as they are now, but ports don't have to be bit-for-bit equivalent. The equivalence harness on the `v1/core-rewrite-setup` branch (`equiv/`, comparing old and new code on random inputs) is a tool where a comparison is cheap, not a gate. The in-game checks decide. The `.drvp` format is free to change.

# How much is subjective

Measured over every `.rs` file on 2026-12-20:

| Crate | Lines | Tests | Code | Comment share of text | Consts | Statics | Free fns | Fns over 60 lines |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| core `crates/core/src/` | 15.1k | 4.6k | 7.5k | 36% | 287 | 0 | 154 | 11 |
| `crates/plugin/` | 17.4k | 2.3k | 11.9k | 27% | 246 | 114 | 375 | 27 |
| `crates/binds/` | 1.7k | 0.6k | 0.9k | ~17% | 26 | 0 | 7 | 1 |
| `crates/overlay/` | 2.3k | 0.3k | 1.7k | ~8% | 29 | 0 | 28 | 6 |

About half of the core (~7.7k lines) and a third of the plugin (~5.5k lines) are subjective. Every file breaks the comment rules, with about 130 lines of history in comments. The biggest offenders: `crates/core/src/gearbox.rs` (4.1k lines; an 80-line header, 65 consts, 34 free fns, one `decide()` with a 20-field input), `crates/plugin/src/tick/mod.rs` (2.5k lines, a 473-line function) and `crates/plugin/src/game/transmission.rs` (1.6k lines, a 303-line function).

| Area | Subjective | Who |
| --- | --- | --- |
| `gearbox` | Gameplay rules and feel throughout | Owner designs |
| Rules in `tick/` (PRND, blinker, autodrive follow, gating) and `transmission.rs` (rev matching) | Gameplay and feel, mixed with orchestration and memory writes | Owner designs the rules; agent separates them |
| `ffb/` | Feel tuning: gains, frequencies, fades, curves | Owner designs the types; agent ports the formulas |
| `clutch` and its hook | Feel and gameplay | Owner designs |
| `settings/schema.rs` | UX and defaults | Owner decides the content |
| `steer_taper`, `resistance`, `rev_lights`, VR dash mounts | Small choices | Owner reviews; agent ports |
| Hook statics, `drvp`, `telemetry_export`, `directinput`, `profile`, `memscan`, `env_scan`, offsets, natives, `crates/binds/`, `crates/overlay/` | Objective | Agent ports |

# Priority

0. Settle [Split into mods](../design/mod-split.md), then make the empty crates.
1. `gearbox`: traits per shifter, the rules as owned components, feel values as config. One rule at a time, from [Gearbox rules](../design/gearbox-rules.md), so the owner can settle the style on real code. This comes before more objective ports (6).
2. The rules hidden in the plugin (`transmission.rs`, and PRND, blinker and autodrive in `tick/`) move into types the owner designs.
3. `ffb`: an effect trait and config structs.
4. `clutch` with its hook.
5. Settings content review.
6. The objective core, one sketch-approved area at a time.
7. Plugin plumbing: statics into per-subsystem owners, splitting `tick/mod.rs`, typed errors on memory reads.
8. `crates/binds/` and `crates/overlay/`.

# Decisions

- **One DLL for 1.0** (2026-12-21): the crates stay, the second DLL waits ([Split into mods](../design/mod-split.md#decisions)).
- **The open PR stack (#101 to #104)** (2026-12-21): the owner reviews it and ports the features he wants by hand, instead of merging it first.

# Result

Pending.

- **Shared logic** (2026-12-20): `signal`, `car` and `steering` moved into `dryverpunk-logic` from an approved sketch. `time.rs` is the owner's hand-written `signal`, with clippy's fixes. `steering` is `CabinWheel` (measured consts) and `DirectSteering` (config); `car` gives `Chassis` one `WheelState` per `Wheel`, and units in every field's name. Compared with the old functions in a scratch crate, bit for bit: the cabin inverse over every float within ±400° plus NaN and infinity (2.29 billion inputs), 40M random `steer_input` and `rim_for` calls, and 4M random `Rate` and `Since` steps, with no differences. The `.drvp` columns are unchanged.
- **Recordings, step 1** (2026-12-20): the `.drvp` format and the zip writer moved into `dryverpunk-record` from an approved sketch ([Split into mods](../design/mod-split.md#what-moves-where)), with typed errors at the file edge (`drvp::Error`, `read::Error`, `zip::Error`), the chunk kinds as an enum and varints in their own module. The file format is unchanged; the decoder's self-test passes on the new fixture. Next: a generic `Recording`, then the metadata sections with the `Spec`, then the streams to their owners.
- **Recordings, step 2** (2026-12-21): `Recording` (`crates/record/src/recording.rs`) opens and closes each drive's file without knowing the car, moved from core's `Recorder` from an approved sketch. Each tick returns a `Step` (closed, opened, row due, metadata due) that the plugin's `tick::recording::Recorder` acts on: it registers `frame`, `phys` and `ffb_model` and points the device thread and the CET natives at the file. `Pacer` moved to `logic::time`. Same files, streams and timing; the recorder's tests moved to `crates/record/tests/recording.rs`. Next: the metadata sections with the `Spec`.
- **Recordings, step 3** (2026-12-21): the meta chunk has a section per owner (`recording`, `environment`, `hardware`, `settings`, `car`), from an approved sketch; `car` carries the whole `Spec`. `CarMetadata` and its car fields, which repeated `Spec` from other reads, are gone. `Recording` writes the `recording` section, the plugin adds the rest through `drvp::Meta`. `drvp_decode.py` reads the new layout only (owner: no compatibility with older files). Next: the telemetry and report code to their owners.
- **Recordings, step 4** (2026-12-21): the telemetry and report code moved to their owners, from an approved sketch. `input` (now also an `rlib`, which the plugin links until input is the DLL) has the UDP telemetry, the `frame` stream, the `hardware` section and `telemetry_probe`; `ffb` has the `ffb_model` stream; `plumbing` has `paths`, the `environment` section, its scan and `reveal`; `record` has the report's file search and zip, which now take folders. `input` and `ffb` depend on core for the gearbox, clutch and FFB types until those are ported. The gear coding both streams use is in `logic::car::gear`. The DirectInput controller list stays in the plugin (`input/attached.rs`) until `directinput` moves. Core's `telemetry_export/` is gone.
