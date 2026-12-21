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

# In short

- Finds game state that scripts can't see (the first case was the transmission's live gear). Record memory around the player's car while driving, rank every offset against a known value, then hold a write on the best candidate to see whether it controls anything.
- Three pieces: the recorder in the plugin (F6, with the debug tools on), `task memscan -- --ref <value>` to rank, and the poke box in the CET **Dryverpunk debug** window.
- What it finds goes on [Memory layout](memory-layout.md).

# Why

Some game state isn't reachable from scripts. The transmission's live gear is the first case: the blackboard `GearValue` is a display copy, and writing it doesn't shift ([log, 2026-11-25](../log.md)); [NativeDB](../references/game-api/nativedb.md) lists no transmission fields. This framework finds such values in memory. Everything found is specific to game 2.50 (exe 3.0.88.46235), like the [input offsets](../tasks/04-xinput-steering-linearity.md).

# Pieces

| Piece | Where | Does |
| --- | --- | --- |
| Recorder | `crates/plugin/src/game/memscan.rs` | Copies memory around the player's car every 100 ms, with reference values, to `memscan-<time>.drvp` in the CET mod folder ([.drvp format](../design/drvp-format.md)) |
| Analysis | `scripts/memscan.py` (`task memscan -- --ref gear`) | Ranks every offset against one reference value and prints a poke line (`path;kind`) for each candidate |
| Poke | Dryverpunk debug window → **Memory scan** | Holds a value at a path every tick, to test whether a candidate actually controls something |

## Recorder

- **Regions:** at the start of a recording, the vehicle object (`0x1000` bytes) is scanned for pointers; each pointer's target (`0x400` bytes; `0x1000` for the wheeled physics at `[vehicle+0x2D0]`, `LARGE_CHILDREN` in `memscan.rs`) becomes a region, and so on down 2 levels, up to 400 regions. Each region is named by its path, for example `vehicle -> +0x2a0 -> +0x58`. The addresses found at the start are re-read every frame.
- **Safe reads:** `ReadProcessMemory` on the game's own process, so a stale pointer fails the read (stored as zeros, valid byte 0) instead of crashing.
- **Reference values per frame:** `gear` and `rpm` (vehicle blackboard, pushed by CET with `Dryverpunk_SetRefs`), `speed`, `throttle`, `brake` (pedals), `steer` (wheel), `handbrake` (button held), `shifter` (H-shifter position in the game's numbering: 0 reverse, −1 neutral, 1–6).
- **File:** a [`.drvp`](../design/drvp-format.md) recording. Its meta chunk's `memscan` object lists `interval_ms`, `refs` and the regions (path, name, address at the start, size). Each `memscan` event is a frame: the reference values as `f32`, then `regions`, bytes holding per region a valid byte and its bytes. Recordings from before 2026-12-21 are a `.json` header plus a `.bin` of frames, which the current script doesn't read.

## Analysis

`uv run scripts/memscan.py [memscan-<time>.drvp] --ref gear --top 25 --types i32,u8,f32` (newest recording in `--dir` by default; `task memscan` passes the CET mod's folder, found through Steam). Per offset and type:

| Test | For | Scores |
| --- | --- | --- |
| `code` | Discrete references (gear, shifter, handbrake) | Within each reference value the offset holds one value, and different reference values give different offset values; catches encodings like 0-based gears or reverse as 7. Halved if two levels share a value |
| `changes` | Discrete | F1 of "offset changed" against "reference changed" in the same frame ±1 |
| `corr` | Continuous (rpm, speed, pedals, steer) | Pearson correlation |

Each line shows the score, the type, the region path and offset, the poke path, and the offset's typical value per reference level. Floats that are non-finite or denormal (usually an int read as a float) are skipped, and each offset shows only its best type. Tested on a synthetic recording: a gear stored as gear+1 two pointers deep and a scaled RPM float both ranked first with score 1.00.

## Poke

Paste lines into the poke box and press **Apply**. Each line is `path;kind[;value]`:

- **path**: hex offsets from the vehicle object, each but the last read as a pointer. `0xbc8 0x1c4`, `0xbc8, 0x1c4` and the analysis's `vehicle -> +0xbc8 -> +0x1c4` all work; `0x` is optional.
- **kind**: `i32`, `u32`, `i8`, `u8`, `i16`, `f32` or `u64` (`ptr`).
- **value** (decimal, or `0x` hex for integers): held, written every tick. Without a value, the line is a **watch**: the status line shows the current value and nothing is written.
- `find path;kind;value[;size]` searches once for a value, in the block `path` points to (every offset followed as a pointer), `vehicle` for the vehicle object, `*` for every block the vehicle object points to, or `**` for those and the blocks they point to (from their first 0x400 bytes); size in hex, default `0x2000`. Hits are listed in the status box as watch lines, each with the next two floats for context.
- `findset path;v1,v2,...[;size[;window[;min]]]` searches once for several f32 values together: places where at least `min` (default 3) different values fall within `window` bytes (hex, default `0x140`). That's how a struct holding known numbers, such as a TweakDB preset the engine copied, shows up among stray single matches. Results list each group's offsets and values, most values first. Several `find`/`findset` lines in one apply now all report (before, only the last did).
- `clear` drops everything (and the find results), `#` starts a comment, and `|` can separate lines on one line. If any line is wrong, nothing is applied and the error names the line.

Example: `0xbc8 0x1c4;i32;1` holds target gear 1; `0x2d0 0xc50;f32` watches `maxWheelTurnDeg`. A new path adds a poke and the same path replaces it; they're applied in order, since some state needs fields set together. The status box (selectable, to copy from) shows each one's current value, write count and failed resolves. **Copy current to box** prints the active set back as lines, ready to save or paste again. The analysis prints a ready watch line for each candidate.

**Find this car's TweakDB tire values** is built from the current car: the CET mod reads the car's wheel presets from TweakDB (listed in the Drive model section) and makes `findset` lines from their distinctive values, one search of the physics object and one sweep with `**`. Park before pressing it: the sweep reads a few thousand blocks once.

**Planned sets:** when a test's pokes are known beforehand, keep them as lines on the test's task page and paste them into the box in game. **Copy current to box** prints a working set back for saving.

**Writes can crash the game** if a candidate is wrong; test in a throwaway save.

# Workflow

1. Plan the drive so the reference changes often and independently of the others. For the gear: the automatic, shifting through several gears, some coasting in each, reverse, neutral at a stop.
2. Turn on the debug tools (Mod Settings → Dryverpunk → Debug), then press **F6**, drive, press F6 again. F6 records a [`.drvp`](../design/drvp-format.md) of the drive and the memory scan together, the recording being useful context; to scan alone use Dryverpunk debug window → Memory scan → **Start / stop memory scan alone**. (Before 2026-11-29 the scan had its own key, F7.)
3. `task memscan -- --ref gear`, then confirm the top candidates against a second recording (offsets that survive both are real; pointer layouts can differ per car).
4. Poke the best candidate while driving and watch whether the car's behavior follows.
5. Record what was found, the car it was found on, and the drive, in the relevant task page and the log.

# Findings

## Transmission state (2026-11-25)

The offsets are kept in [Memory layout](memory-layout.md#transmission); this section is how they were found.

First recording, `memscan-1795666375` (97.5 s, 901 frames, 400 regions; the user's car on the automatic, gears N, R, 1–6, 18 gear changes). Struct reached through the vehicle pointer at `+0x5f8` (also through `+0xbc8`, whose target is the same object `+0x1e0`). Game 2.50 only. **2026-11-26:** `+0x5f8` turned out unreliable (after a reload it pointed at static data, `memscan-1795743211`), while `[vehicle+0xbc8]` held the gear in every scan; the gearbox now uses `+0xbc8`, where the offsets below are `0x1e0` lower (`+0x3a4` → `+0x1c4`).

| Offset (from `[vehicle+0x5f8]`) | Type | What it does in the recording | Reading |
| --- | --- | --- | --- |
| `+0x3a4` | i32 | Gear, game numbering (−1 N, 0 R, 1–6); changes at the start of a shift, one frame before the blackboard `GearValue`. Score 1.00 (code 1.00, changes 1.00) | Current (target) gear |
| `+0x3a8` | i32 | −1 for about 0.1–0.2 s at each shift, then the new gear | Engaged gear: neutral while the shift runs |
| `+0x3ac` | i32 | The gear before the last shift | Previous gear |
| `+0x3b0` | f32 | Set at each shift: 3,300–3,900 on upshifts (rising per gear), 7,262–7,506 on downshifts | RPM after the shift, likely |
| `+0x38c` | f32 | −inf (`0xFF800000`) except during a shift, then a small positive value for about two frames | Shift timer |

**Write test 1** (2026-11-25, `telemetry-20261125-232038.csv`): holding `+0x3a4` at 1 from a stop made the blackboard gear read 1, but nothing drove the car: throttle revved the engine to 9,000 rpm at 0.1 m/s. So `+0x3a4` is the target gear; the drive follows the engaged gear (`+0x3a8`), which the shift sequence sets after its delay and our write never triggered. Then **holding `+0x3a4` at −1 while moving crashed the game** (access violation in the game, `Cyberpunk2077.exe+0x6e038c`, `rax = 0xffffffff` with the bad address far past a table): the game indexes a gear table with `+0x3a4`, so −1 there is out of bounds. In normal neutral it reads −1 too, so the game must not use the table in that state; don't write −1 to `+0x3a4`.

**Write test 2** (2026-11-25, `telemetry-20261125-232608.csv`): holding `+0x3a4` and `+0x3a8` together at a gear **engages it** (user: "it worked well"). In 1st from a stop the car crawled at 1.4 m/s off the throttle, then pulled to 15.1 m/s at 8,600 rpm and stayed in 1st at the limiter (the automatic shifts near 14 m/s). Switched to 2nd while moving, the revs dropped to about 5,100 at 13–14 m/s, matching 2nd in the scan. Open: at full throttle in 2nd the car lost speed (14.7 → 12.8 m/s over 4.6 s), either a slope or state a real shift also sets (`+0x3b0`, the `+0x38c` timer); and the blackboard `GearValue` (HUD) stayed at 1, since only the game's own shifts update it.

**Write test 3** (2026-11-25, `telemetry-20261125-233013.csv` with memory scan `memscan-1795667413`; no pedals, flat ground):

- **Neutral works:** `+0x3a8` = −1 with `+0x3a4` = 2 while moving at 14.4 m/s: the car coasted to a stop at 800 rpm, no crash.
- **The engaged gear drives:** with `+0x3a4` = 2 and `+0x3a8` still 1, the car stayed in 1st (crawl, 1.4–2.4 m/s) until `+0x3a8` was set to 2.
- **The automatic keeps fighting:** its shift timer `+0x38c` restarted every 1–2.5 s (the blackboard gear flickered to −1 with each), and in forced 2nd at 2–3 m/s its downshift attempts set the post-shift RPM `+0x3b0` (7,279, then 8,150). The engine took that RPM in 2nd and the car **surged with no throttle**: 2.9 → 7.6 → 11.4 m/s, then to 13.3 and 14.8 m/s. That also explains test 2's lost speed in 2nd. Fix to test: the `Vehicle/BlockChangeGear` option (stops the automatic's decisions) together with the writes.

**Write test 4** (2026-11-25, `memscan-1795667675`, `BlockChangeGear` on): the automatic stopped attempting shifts (timer `+0x38c` idle the whole run) and the blackboard gear followed `+0x3a4`. The car still moved on its own, for a different reason: each gear holds a minimum speed. In 1st it crawled at 1.3–1.5 m/s; switched to 2nd it went from 1.4 to 7.7 m/s in 0.5 s and held 7.8 m/s, all with no throttle and RPM at 800. Neutral coasted to a stop. Continued in [task 9](../tasks/09-manual-gearbox.md).

# Limits

- Regions are fixed at the start; if the game reallocates an object mid-recording, its region reads stale or invalid data for the rest of it.
- Only memory reachable within 2 pointer levels of the vehicle object is searched. If nothing scores, deepen (`MAX_DEPTH`), widen (`CHILD_SIZE`), or start from another root.
- About 100–400 KB per frame at 10 frames a second: a minute is tens of MB.
- Prior work: no public map of the vehicle's transmission state was found (2026-11-25). The [RED4ext SDK fork](https://github.com/jackhumbert/RED4ext.SDK) used by Let There Be Flight (MIT) leaves `vehicle::BaseObject`'s ranges `0x240–0x3B0`, `0x3C8–0x6F2` and `0x6F3–0xBC0` unmapped, which is where the recorder's root block looks first. Its physics structs (`vehicle::WheeledPhysics` at `+0x2D0`, `vehicle::PhysicsData` at `+0x2D8`) map the wheels, outside the recorder's 0x400-byte child blocks; see [task 10](../tasks/10-wheel-physics.md).
