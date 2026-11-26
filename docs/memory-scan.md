---
type: Guide
title: Memory scan
description: How to find game state that scripts can't see (such as the transmission's gear) by recording memory around the player's car and ranking offsets against known values, then testing a candidate with a held write.
tags: [tools, memory, reverse-engineering, red4ext]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-25
---

Some game state isn't reachable from scripts. The transmission's live gear is the first case: the blackboard `GearValue` is a display copy, and writing it doesn't shift ([log, 2026-11-25](log.md)); NativeDB lists no transmission fields. This framework finds such values in memory. Everything found is specific to game 2.5 (exe 3.0.88.46235), like the [input offsets](tasks/04-xinput-steering-linearity.md).

# Pieces

| Piece | Where | Does |
| --- | --- | --- |
| Recorder | `plugin/src/memscan.rs` | Copies memory around the player's car every 100 ms, with reference values, to `memscan-<time>.json` + `.bin` in the CET mod folder |
| Analysis | `scripts/memscan.py` (`task memscan -- --ref gear`) | Ranks every offset against one reference value and prints a poke path for each candidate |
| Poke | Dryverpunk window → **Memory scan** | Holds a value at a path every tick, to test whether a candidate actually controls something |

## Recorder

- **Regions:** at the start of a recording, the vehicle object (`0x1000` bytes) is scanned for pointers; each pointer's target (`0x400` bytes) becomes a region, and so on down 2 levels, up to 400 regions. Each region is named by its path, for example `vehicle -> +0x2a0 -> +0x58`. The addresses found at the start are re-read every frame.
- **Safe reads:** `ReadProcessMemory` on the game's own process, so a stale pointer fails the read (stored as zeros, valid byte 0) instead of crashing.
- **Reference values per frame:** `gear` and `rpm` (vehicle blackboard, pushed by CET with `Dryverpunk_SetRefs`), `speed`, `throttle`, `brake` (pedals), `steer` (wheel), `handbrake` (button held), `shifter` (H-shifter position in the game's numbering: 0 reverse, −1 neutral, 1–6).
- **Frame layout** (in the JSON header): f64 seconds, the reference values as f32, then per region a valid byte and its bytes.

## Analysis

`uv run scripts/memscan.py [memscan-<time>.json] --ref gear --top 25 --types i32,u8,f32` (newest recording by default). Per offset and type:

| Test | For | Scores |
| --- | --- | --- |
| `code` | Discrete references (gear, shifter, handbrake) | Within each reference value the offset holds one value, and different reference values give different offset values; catches encodings like 0-based gears or reverse as 7. Halved if two levels share a value |
| `changes` | Discrete | F1 of "offset changed" against "reference changed" in the same frame ±1 |
| `corr` | Continuous (rpm, speed, pedals, steer) | Pearson correlation |

Each line shows the score, the type, the region path and offset, the poke path, and the offset's typical value per reference level. Floats that are non-finite or denormal (usually an int read as a float) are skipped, and each offset shows only its best type. Tested on a synthetic recording: a gear stored as gear+1 two pointers deep and a scaled RPM float both ranked first with score 1.00.

## Poke

Type the path the analysis printed (for example `0x2a0, 0x58`), a kind (`i32`, `u32`, `i8`, `u8`, `f32`) and a value, then **Hold value**: the plugin resolves the path from the current car and writes the value every tick until **Clear**. The status line counts writes and failed resolves. **Writes can crash the game** if a candidate is wrong; test in a throwaway save.

# Workflow

1. Plan the drive so the reference changes often and independently of the others. For the gear: the automatic, shifting through several gears, some coasting in each, reverse, neutral at a stop.
2. Press **F7** (or Dryverpunk window → Memory scan → **Start / stop memory scan**), drive, press F7 again. (CSV recording with F6 alongside is useful context.)
3. `task memscan -- --ref gear`, then confirm the top candidates against a second recording (offsets that survive both are real; pointer layouts can differ per car).
4. Poke the best candidate while driving and watch whether the car's behavior follows.
5. Record what was found, the car it was found on, and the drive, in the relevant task page and the log.

# Findings

## Transmission state (2026-11-25)

First recording, `memscan-1795666375` (97.5 s, 901 frames, 400 regions; the user's car on the automatic, gears N, R, 1–6, 18 gear changes). Struct reached through the vehicle pointer at `+0x5f8` (also through `+0xbc8`, whose target is the same object `+0x1e0`). Game 2.5 only.

| Offset (from `[vehicle+0x5f8]`) | Type | What it does in the recording | Reading |
| --- | --- | --- | --- |
| `+0x3a4` | i32 | Gear, game numbering (−1 N, 0 R, 1–6); changes at the start of a shift, one frame before the blackboard `GearValue`. Score 1.00 (code 1.00, changes 1.00) | Current (target) gear |
| `+0x3a8` | i32 | −1 for about 0.1–0.2 s at each shift, then the new gear | Engaged gear: neutral while the shift runs |
| `+0x3ac` | i32 | The gear before the last shift | Previous gear |
| `+0x3b0` | f32 | Set at each shift: 3,300–3,900 on upshifts (rising per gear), 7,262–7,506 on downshifts | RPM after the shift, likely |
| `+0x38c` | f32 | −inf (`0xFF800000`) except during a shift, then a small positive value for about two frames | Shift timer |

Not yet tested by writing. Next: hold `+0x3a4` (poke `0x5f8, 0x3a4`) at a fixed gear and see whether the car shifts and stays there.

# Limits

- Regions are fixed at the start; if the game reallocates an object mid-recording, its region reads stale or invalid data for the rest of it.
- Only memory reachable within 2 pointer levels of the vehicle object is searched. If nothing scores, deepen (`MAX_DEPTH`), widen (`CHILD_SIZE`), or start from another root.
- About 100–400 KB per frame at 10 frames a second: a minute is tens of MB.
- Prior work: no public map of the vehicle's transmission state was found (2026-11-25). The [RED4ext SDK fork](https://github.com/jackhumbert/RED4ext.SDK) used by Let There Be Flight (MIT) leaves `vehicle::BaseObject`'s ranges `0x240–0x3B0`, `0x3C8–0x6F2` and `0x6F3–0xBC0` unmapped, which is where the recorder's root block looks first.
