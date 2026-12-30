---
type: Guide
title: FFB video overlay
description: What the force feedback overlay for gameplay videos shows, how its tool renders it from a recording, and what it still assumes about the data.
tags: [ffb, overlay, video, telemetry]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-10
---

# In short

- A panel for gameplay videos that shows what the force feedback is doing: a wheel dial, the vibrations under it and an 8-second strip chart.
- `task overlay` renders it from a recording, after the drive, with nothing running in game. It writes a ProRes 4444 `.mov` with alpha or PNGs for a video editor such as DaVinci Resolve, or burns the overlay onto footage through ffmpeg.
- The design came from a canvas mock-up (the "Compact overlay" artboard). The tool draws the same panel.

# What it shows

The panel is 958 × 300 px at 1080p and scales with the footage. Its two widgets can also be drawn alone, each on its own panel: the dial with the vibration cells (`--widget dial`, 280 × 300) or the strip chart with its key (`--widget chart`, 698 × 300). `--split` writes both, as two files, in one pass.

**Dial**

- The rim turns with the steering angle; its top marker is yellow. The rim gets thicker as the wheel's spring, damper and friction get stronger.
- Outside the rim, the force by group, stacked left and right of 12 o'clock. Full force (±1) is a quarter turn.
- The delivered force is a white arc and pointer. Clipping turns the pointer red and rings the dial in red.
- Red ticks mark the soft lock, where the rim's top marker sits at half the steering range. They light while the wall pushes.
- An impact flashes orange on the side it pushes toward and fades over 0.9 s.
- In the centre, the rim angle and the gear; the gear turns yellow for half a second after a change.
- Around the centre, the vibration ring: an arc per playing group, its length the group's share, its thickness the total played strength, and its wobble the groups' frequencies added together, as the wheel sums stacked sines. A faint, wider ring under it is the strength asked for but not played.

**Vibration cells**, under the dial: the five groups in fixed places, with the frequency while playing and dimmed while idle.

**Strip chart**, the last 8 seconds:

- The delivered force (white, filled to zero), the four force groups (each drawn only while active), red over the delivered line where it clipped, and impacts as labelled dashed lines.
- The vibrations under it, stacked outward from a centre line, one layer per group as played, over a faint band of the total asked for.
- A key in fixed rows: the force groups, then the vibration groups; a row dims while idle. The vibration heading shows how much of the asked-for strength isn't playing, for example `−58%`.

## Groups

The model has more parts than viewers can learn colours for, so the overlay groups them (`crates/overlay/src/draw/groups.rs`):

| Group | Colour | Parts |
| --- | --- | --- |
| Tires | `#4cc3ff` | Aligning torque, counter-steer, pull, flat tire wobble, heave, torque steer |
| Centering | `#c9d1e0` | High-speed centering, speed damper |
| Soft lock | `#ff4d5e` | Soft lock |
| Impact | `#ff9f1c` | Impact jolt |
| Road | `#3ddc97` | Road |
| Slip | `#ff5ccd` | Front slip, rear slide, wheelspin, brake buzz, lock-up pulse |
| Thump | `#ffb86b` | Thump, wall grind |
| Engine | `#a48bff` | Engine, rev limiter, stall |
| Shift | `#ffe14d` | Shift kick |

Vibration strengths are drawn on a square-root scale so weak ones still show; the ring's thickness is linear, so a squeezed share looks its size.

# The tool

`crates/overlay/` (`dryverpunk-overlay`), run through `task overlay`. It needs `ffmpeg` and `ffprobe` on the PATH.

```
task overlay -- drive.drvp --still 53.7 -o look.png
task overlay -- drive.drvp -o overlay.mov
task overlay -- drive.drvp -o overlay.mov --split
task overlay -- drive.drvp -o frames/%05d.png --from 40 --to 70
task overlay -- drive.drvp --burn gameplay.mp4 --sync 3.2 -o with-overlay.mp4
task overlay -- drive.drvp --burn gameplay.mp4 --offset 12.5 -o with-overlay.mp4
```

- **For a video editor:** a `.mov` is ProRes 4444 with alpha at the panel's size; place it on a track above the footage. With `--split`, `-o overlay.mov` writes `overlay-dial.mov` and `overlay-chart.mov` (a PNG pattern `frames/%05d.png` gives `frames/%05d-dial.png` and `frames/%05d-chart.png`, and `--still` two PNGs), the same length and frames, so both line up once one is placed. `--burn` draws one widget, the panel unless `--widget` says otherwise. `--fps` sets its frame rate (60 by default); `--from` and `--to` pick part of the recording.
- **Burned in:** `--burn` takes the footage's frame rate, length and height (the panel scales to height / 1080 unless `--scale` is given), draws the panel `--margin` px (40 at 1080p) from the bottom-left corner, copies the audio and encodes with x264 at `--crf` 18.
- **Sync:** video frame *n* shows recording time `offset + n / fps`; outside the recording the overlay is transparent. Either give `--offset`, the recording time at the footage's first frame in seconds (negative when the recording starts later), or press the mark key while recording and give `--sync`, the footage time at which the press shows (a sound or a visible action), so the tool works out the offset. `--mark N` picks the Nth press; the tool lists the marks' times when it starts.
- **Timing:** recordings have one row per game frame at uneven intervals. Each video frame blends the two rows around it, holds the gear, the flags and the vibrations (one cue switches to another between rows, so a blend would show two playing), and keeps the strongest impact since the previous video frame so a one-frame jolt isn't lost.
- **Fonts:** the text asks for Chakra Petch, then Inter, then Segoe UI or Arial. `--fonts DIR` adds a folder of font files.

## Input

The tool draws from its own recording model (`crates/overlay/src/recording.rs`): one frame per recorded game frame with every value it draws, each defaulting to zero when a source doesn't have it. One module per format in `crates/overlay/src/input/` converts into it, picked by file extension:

- **`.drvp`:** the plugin's recording ([`.drvp` v3](../drvp-format.md)), read with the core crate's own chunk and block decoding (`crates/overlay/src/input/drvp.rs`). The values come from the `frame` stream, found by channel name in the file's schema, so a channel the file lacks reads as zero, and so does NaN. Times are seconds since the file opened. The mark key's `marker` events (`mark_key`) are the sync marks. Recordings from before v3 don't load.
- **`.json`:** the model itself, for any converter to write.

The `frame` channels the overlay reads:

| Overlay value | Channel |
| --- | --- |
| Speed, RPM, gear | `speed` (absolute), `rpm`, `gear` |
| Rim angle | `steer_deg` |
| Steering range | `steer_range_deg` (first row above zero) |
| FFB gate open | `ffb_gate` reads `open` |
| Delivered, clipped | `ffb_force`, `ffb_clipped` |
| Requested total | `ffb_unclipped`, the final force before its clamps to full scale |
| Force parts | `ffb_aligning`, `ffb_counter_steer`, `ffb_pull`, `ffb_wobble`, `ffb_heave`, `ffb_torque_steer`, `ffb_centering`, `ffb_speed_damper`, `ffb_soft_lock`, `ffb_impact` |
| Wheel conditions | `ffb_spring`, `ffb_damper`, `ffb_friction` |
| A cue's requested strength | `ffb_<cue>`, with `<cue>` the cue's name (`front_buzz`, `rear_rumble`, `wheelspin`, `thump`, `road`, `stall`, `engine`, `shift`, `limiter`, `crank`, `brake`, `lockup`, `grind`) |
| A cue's played strength and frequency | `ffb_played_<cue>` and `ffb_hz_<cue>`; a frequency of zero keeps the cue's last one |

`ffb_counter_steer`, `ffb_pull`, `ffb_wobble`, `ffb_heave` and `ffb_torque_steer` read as zero in recordings made before 0.6.1-alpha.0, which didn't have them. The `device` stream (the force at the device rate) isn't read yet.

# Vibration mixing

Today one cue plays at a time, so `ffb_played_<cue>` is the playing cue's strength and zero for the others. Once vibrations mix, the same channels carry each cue's share after headroom, and the overlay shows the real squeeze with no change.
