---
type: Guide
title: Memory scan
description: Recording vehicle memory, ranking offsets, and live poking.
tags: [tools, memory, reverse-engineering, red4ext]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-25
---

Finds vehicle state not exposed in scripts/RTTI (e.g. transmission gear, wheel physics) and records confirmed offsets in [Memory layout](memory-layout.md).

# Workflow

1. Enable `debug.enabled`, get in a car, and press **F6** (or **Dryverpunk debug → Memory scan → Start/stop alone**) to record `memscan-<time>.drvp` while varying the target value (e.g. shifting gears).
   - `crates/plugin/src/game/memscan.rs` snapshots `vehicle` (`0x1000` B) + pointer children 2 levels deep (up to 400 regions, `0x400` B each, `0x1000` B for `[+0x2D0]`) every 100 ms via `ReadProcessMemory` alongside reference values (`gear`, `rpm`, `speed`, `throttle`, `brake`, `steer`, `handbrake`, `shifter`).
2. Rank candidates with `task memscan -- --ref gear --top 25 --types i32,u8,f32` (`scripts/memscan.py`):
   - `code` / `changes` (F1) for discrete refs (`gear`, `shifter`, `handbrake`); `corr` (Pearson) for continuous refs (`rpm`, `speed`, pedals, `steer`).
   - Cross-check top candidates against a second recording.
3. Verify live with the **Poke** box in **Dryverpunk debug → Memory scan** (test in a throwaway save — bad writes can crash the game).

# Poke box syntax

Paste lines (`#` comments, `|` separator, `clear` resets) and click **Apply**:

- **Watch / hold write:** `path;kind[;value]` — `path` is hex offsets from `vehicle` (e.g. `0xbc8 0x1c4`), `kind` is `i32`/`u32`/`i8`/`u8`/`i16`/`f32`/`u64`; omitting `value` watches read-only. Example: `0xbc8 0x1c4;i32;1` or `0x2d0 0xc50;f32`.
- **Search value:** `find path;kind;value[;size]` — `path` may be `vehicle`, `*` (1 hop), or `**` (2 hops); default size `0x2000`.
- **Search struct:** `findset path;v1,v2,...[;size[;window[;min]]]` — finds clusters of ≥`min` (3) f32 values within `window` (`0x140`) bytes (used by **Find this car's TweakDB tire values**).

# Limits

Regions are discovered once at scan start (reallocations go stale), search depth is 2 pointer hops (`MAX_DEPTH`), and scans run ~100–400 KB/frame at 10 Hz.
