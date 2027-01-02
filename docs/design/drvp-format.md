---
type: Reference
title: .drvp recording format
description: Binary v3 per-drive recording layout, streams, and decoder.
tags: [telemetry, debug, format, drvp]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-10
---

Per-drive compressed binary recording (`telemetry-<unix>.drvp` in the CET mod folder) written by a background thread (`crates/record/src/drvp/`). Typical size: ~30 KB/s across all streams (~50 B/frame for `frame` alone).

# File layout

Little-endian; varints are unsigned LEB128. Header: `"DRVP"` + `u16` version (`3`), followed by `{ u8 kind, varint length, payload[length] }` chunks (unknown kinds skipped; truncated files decode up to the last complete chunk):

| Kind | Chunk | Payload |
| --- | --- | --- |
| 1 | `Meta` | JSON object with sections `recording`, `environment`, `hardware`, `settings` (sanitized), and `car` (`spec`). Written once (at spec read or 500 ms). |
| 2 | `Schema` | JSON stream definition (`id`, `name`, `kind`, `channels` with `name`, `type`, `unit`, `scale`/`offset`/`labels`). |
| 3 | `Block` | Varint `stream_id`, varint `row_count`, zlib-deflated (`miniz_oxide` lvl 3) byte-plane delta-coded columns (implicit first `u64` column `t_us`). Flushed every 1 s or 4096 rows. |
| 4 | `Event` | Varint `stream_id`, varint `t_us`, fields in schema order. |
| 5 | `End` | JSON totals (rows/events written and dropped past 16 MiB queue). Absence indicates crash/truncation. |

**Channel types:** `bool` (1 bit XOR), `u8`/`i8`/`u16`/`i16`/`u32`/`i32`/`u64` (wrapping delta), `f32` (bit XOR), `q8`/`q16`/`qs16` (quantized; max / `-32768` = NaN), `enum` (`u8`), `bits16`/`bits32`, `str` (`u16` interned via stream 0 `strings` in rows; inline in events), `bytes` (events).

# Streams

| Stream | Kind | Rate | Contents |
| --- | --- | --- | --- |
| `strings` | events | on demand | Interned string table (`id`, `text`). |
| `frame` | rows | `telemetry.rate_hz` | Car telemetry, wheel/pedals, steering, gearbox/clutch decisions, `drive_*`, `dash_speed`, `cruise_*` (NaN while off), FFB requested/raw/played cues & outputs, XInput/game actions, tick timing. |
| `ffb_model` | rows | with `frame` | FFB frame-stage inputs (`Conditions`), `target_*`, and extra outputs for offline replay. |
| `phys` | rows | with `frame` | Native car + 25 per-wheel physics channels and surface names. |
| `device` | rows | 250–1000 Hz | Rim angle/speed, per-tick shaped forces, cues, gate, and write latency. |
| `cet` | rows | CET tick | Blackboard values, script getters, and CET-derived motion. |
| `log`, `setting`, `marker` | events | on event | Plugin logs, mid-drive setting changes, hotkey/mark sync events. |

# Extending & decoding

- **Add a channel:** Add a field to a `drvp_stream!` struct (e.g. `crates/input/src/telemetry/frame.rs`); arrays auto-expand per element. Dynamic streams use `Schema` + `FieldWriter`.
- **Decode:** `task telemetry:decode -- [file]` prints a Markdown summary; `--format json|jsonl|csv --stream <name>` exports rows (`--every`, `--limit`). `task check` runs `scripts/drvp_decode.py --self-test`.
- **Shared time:** `task telemetry:shared -- [files]` prints how long each pair of force feedback tracks played together.
