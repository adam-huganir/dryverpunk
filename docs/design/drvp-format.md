---
type: Reference
title: .drvp recording format
description: The .drvp v3 debug recording, one file per drive with self-describing row and event streams in compressed column blocks, and how to add a channel or a stream.
tags: [telemetry, debug, format, drvp]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-10
---

# What it is

A `.drvp` file records one drive for debugging: the plugin's view of the car, the wheel and the force feedback, the physics read from memory, each device tick, the CET mod's readings, and the plugin's log lines, setting changes and hotkeys. With the debug tools on, the plugin writes one per drive (`debug.telemetry_dump`), or from the record key (`keys.record`, F6) to the next press or the end of the drive ([Settings](../using/settings.md)). Files go to the CET mod's folder as `telemetry-<unix>.drvp`; [Reporting a bug](../using/reporting-a-bug.md) has the player's steps.

The format aims for three things:

- **Small.** Channels are stored column by column, each row coded against the row before it, then deflated, with floats quantized where the full precision isn't needed.
- **Easy to extend.** The file carries each stream's schema, so the decoder reads any channel without changes. Adding a channel is one line in the stream's declaration.
- **Mixed content.** Any number of streams at their own rates, and events with variable-size fields (text, bytes) between them.

Code: `crates/record/src/drvp/` (the format, writer and a minimal reader), `crates/record/src/recording.rs` (when a file opens and closes), `crates/input/src/telemetry/frame.rs` (the `frame` stream), `crates/ffb/src/model.rs` (the `ffb_model` stream), `crates/plugin/src/tick/recording.rs`, `crates/plugin/src/device/record.rs` and `crates/plugin/src/natives/recording.rs` (the plugin's streams). Decoder: `scripts/drvp_decode.py` (`task telemetry:decode`), Python standard library only.

# File layout

All numbers are little-endian; a varint is unsigned LEB128.

```
header: "DRVP", u16 version (3)
chunks: { u8 kind, varint length, payload[length] } ...
```

| Kind | Chunk | Payload |
| --- | --- | --- |
| 1 | Meta | One JSON object with a section per owner: `recording` (mod version, start time, frame rate), `environment` (game version, generic PC specs, mods), `hardware` (controllers, wheel mapping, VR, XInput), `settings` (sanitized), and `car` (name, TweakDB record, `layout`, axles, and its `spec`: masses, engine, gears, each wheel's preset). Written once, when the car's spec is read or 500 ms after the file opens; `spec` is `null` if it wasn't read by then. |
| 2 | Schema | One stream's schema (JSON, below). Comes before the stream's first block or event, at any point in the file. |
| 3 | Block | Varint stream id, varint row count, then the zlib-compressed columns (below). |
| 4 | Event | Varint stream id, varint time (µs), then the fields in schema order. |
| 5 | End | JSON totals: rows per stream, events, and rows and events dropped. Written at close, so a file without it was cut short. |

A reader skips a chunk kind it doesn't know. A file that ends inside a chunk (the game was killed) reads up to its last whole chunk; the writer flushes each second.

Time is microseconds since the file opened. Every row carries it as an implicit first `u64` column, `t_us`.

# Schemas

```json
{"id": 2, "name": "frame", "kind": "rows", "desc": "...",
 "channels": [{"name": "speed", "type": "f32", "unit": "m/s", "desc": "..."},
              {"name": "throttle", "type": "q16", "scale": 65534, "offset": 0},
              {"name": "ffb_gate", "type": "enum", "labels": ["open", "no_wheel", ...]}]}
```

| Type | Bytes | Decodes as |
| --- | --- | --- |
| `bool` | 1 bit | 0 or 1 |
| `u8` `i8` `u16` `i16` `u32` `i32` `u64` `f32` | 1–8 | the value |
| `q8`, `q16` | 1, 2 | `raw / scale + offset`; the type's largest value is NaN (an unreadable value, not 0) |
| `qs16` | 2 | `raw / scale`; −32768 is NaN |
| `enum` | 1 | an index into `labels` |
| `bits16`, `bits32` | 2, 4 | a bitmask; bit `i` is `labels[i]` |
| `str` | 2 in rows, any in events | rows: an id into the strings table; events: inline varint length and UTF-8 |
| `bytes` | events only | varint length and bytes |

A quantized value outside its range saturates. Stream 0, `strings`, is an event stream (`id: u16`, `text`) that defines each row string id before the first block that uses it; id 0 is the empty string, and 65535 means the table was full.

# Row blocks

A row stream's rows are buffered and written as a block each second or every 4096 rows, whichever comes first. Each block decodes on its own:

1. The rows are split into columns, `t_us` first.
2. Each column is coded against the row before it (the first row against zero): `bool` by XOR, packed 8 to a byte; `f32` by XOR of its bit pattern; every other type by wrapping subtraction.
3. Multi-byte columns are split into byte planes (all the low bytes, then the next...), so slowly changing values leave long runs of zeros.
4. The block is deflated (zlib, `miniz_oxide` level 3).

# Streams

| Stream | Kind | Rate | What |
| --- | --- | --- | --- |
| `strings` | events | as needed | Row string table (above) |
| `frame` | rows | the game tick, paced by `telemetry.rate_hz` | The car (speed, RPM, gear, g, velocity, suspension, contact), the wheel and pedals, the steering and gearbox state, the game's own engine (`drive_`: the throttle it gets, its torque and the factors on it, the driven wheels' speed, and the engaged gear in the game's table), the speed on the game's dash (`dash_speed`, mph), cruise control's set speed and throttle (`cruise_set_speed`, `cruise_throttle`; NaN while off), every FFB output and effect, raw DirectInput and XInput, the injected pad, the game's own driving input and actions. For each vibration cue, whether it plays or not: the level it asks for (`ffb_front_buzz`...; 0 when its `ffb.fx.*` switch is off), the same before the switch (`ffb_raw_front_buzz`...), what it played (`ffb_played_front_buzz`...: the playing cue's strength after the fade, zero for the others, since one plays at a time) its frequency (`ffb_hz_front_buzz`...) and its wave (`ffb_wave_front_buzz`..., and `ffb_waveform` for the one playing). The manual gearbox's decision each tick (`gearbox_*`: the shifter's gear, the selected, target and engaged gears, the transmission's gears as read before the write, clutch, holding, a refused gear and why, the rev-match throttle cut, lift and pre-seat, the matched and free-rev engine speeds, its status line; the selected gear's stall speed and what stalled the engine, hill start assist holding, the blip, the clutch pull, the game's neutral brake while it is off, and whether the throttle would only brake with what revs the engine instead). The slipping clutch (`clutch_*`, setting `gearbox.clutch_slip`): what it does (off, slipping, locked, choked, dead), the pedal's engagement given to it, the torque through it, the engine speed on the game's gear line at the wheels' speed, the speed it pulls the engine toward and the idle control's push. Gears (`gear`, `shifter_gear`, the `gearbox_*` gears and `ffb_model`'s `gear`) are labels: `none`, `N`, `R`, `1`…; files before 2026-12-17 have numbers (−2 none, −1 N, 0 R). The game tick's timing (`tick_gap_ms`, `tick_cost_ms`, the previous tick's plugin time) and the device thread's rate, load and slowest write over its last second. The force as sent (`ffb_force`) and without its clamps to full scale (`ffb_unclipped`). `ffb_clipped` means the effects passed full scale before the gain, so with a gain below 1 a clipped force reads under full scale. The vibration (`ffb_cue`, `ffb_vibration`, `ffb_vibration_hz`, `ffb_waveform`, `ffb_played_*`) is this frame's, at the device stage's fade, so it lines up with the cue levels. The other device-stage values (`ffb_force`, `ffb_unclipped`, `ffb_clipped`, the soft lock, impact, centering, speed damper, spring, damper, friction, fade and gate) are the device thread's latest result, shaped from the previous frame's target against the rim's position then; the `device` stream has them each tick |
| `ffb_model` | rows | with each `frame` row | What the FFB model's frame stage worked from (its `Conditions`: settings it uses, speed, the car's motion and the engine's chassis state, surfaces, gear, RPM), the target it handed the device thread (`target_*`), and the outputs `frame` doesn't carry (`out_*`). With the metadata's settings and the `setting` events, enough to run a recording back through the model |
| `phys` | rows | with each `frame` row | The car physics read from memory ([task 10](../tasks/10-wheel-physics.md)): car values and 25 per wheel, and each wheel's surface (`str`) |
| `device` | rows | each device tick, 250–1000/s (`ffb.device_rate`) | The rim angle and speed, the force sent, requested, unclipped and clipped, each force part, the vibration cue, its wave and the gate, every cue's level with and without its switch (`level_*`, `raw_*`: each game frame's, even when the `frame` stream skips frames because the game runs faster than `telemetry.rate_hz`), and the tick's timing: the gap since the last tick, how long reading the wheel and sending the effects took, and whether either failed |
| `cet` | rows | each CET update | What only the CET mod reads ([task 5](../tasks/05-vehicle-telemetry.md)): the vehicle blackboard, script getters, motion it derives. Its columns are fixed when the file opens (numbers as `f32`, text as `str`). |
| `log` | events | | Every plugin log line while the file is open: `level` (info, warn, error), `msg` |
| `setting` | events | | A setting changed during the drive: `key`, `value` (sanitized like the metadata) |
| `marker` | events | | A Dryverpunk action acted (`record_key`: the Record bind, `ffb_kill_key`: Pause, `ffb_button`: the FFB on/off bind, `gearbox_key`: the gearbox on/off bind, `hud_key`: the HUD on/off bind, `strict_clutch_key`: the strict clutch on/off bind, `vehicle_<action>`: a Vehicle bind pressed, such as `vehicle_horn`) or the Mark bind (`debug.mark`) was pressed, to line the recording up with a video |

The plugin's game thread and device thread hand rows to a writer thread, which does the coding, compression and disk writes. Past 16 MiB waiting, new rows and events are dropped and counted (the End chunk and `log_dump`'s line in the plugin log).

# Adding a channel or a stream

A fixed stream is a struct declared with `drvp_stream!`; each field's doc comment becomes the channel's description:

```rust
drvp_stream! {
    /// What the stream holds.
    pub struct Frame: "frame" {
        /// Signed forward speed.
        speed: f32 = Ty::F32, "m/s";
        /// Spring compression per wheel.
        suspension: [f32; 4] = q16_step(0.0001), "m", WHEELS;
    }
}
```

Add a line, fill the field where the row is built, and the decoder shows it. Arrays become one channel per element (`suspension_fl`...). A stream whose channels are known only at run time builds a `Schema` and writes rows with a `FieldWriter` (`phys`, `cet`). Register a new stream on the open file's `Sink`, as `crates/plugin/src/tick/recording.rs` does.

# Decoding

`task telemetry:decode -- [file]` gives a Markdown summary of the newest recording; `--format json|jsonl|csv` with `--stream <name>` (default `frame`) exports one stream's rows, and `--every`, `--limit` thin them. The summary lists the streams, the events and the device ticks. `uv run scripts/drvp_decode.py --self-test <file>` checks a file written by the Rust tests (`task check` runs it on `target/drvp-fixture.drvp`).

# Size

Measured with the telemetry probe (`task probe:telemetry`, a synthetic drive, frame stream only, 124 channels at 60/s): 566 frames in 27,494 bytes, about 49 B a frame with the metadata. The fixed 240 B rows of the earlier format would have taken 135,840 bytes for fewer channels. A real drive changes more from frame to frame and adds the `device` stream at the device rate. In game (G923, 2.51, debug build, 2026-12-17; `frame` 187 channels, `phys` 123, `ffb_model` 113, `device` 44 at 500/s, `cet` 52): 17.3 MB for 9 min (23,522 frames at about 44/s), about 32 KB/s; 22.2 MB for 14 min, about 27 KB/s; 5.0 MB for 2 min 16 s, about 37 KB/s.
