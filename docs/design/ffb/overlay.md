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

The panel is 958 × 300 px at 1080p (280 × 300 for the dial alone, `--no-strip`) and scales with the footage.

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

The model has more parts than viewers can learn colours for, so the overlay groups them (`overlay/src/draw/groups.rs`):

| Group | Colour | Parts |
| --- | --- | --- |
| Tires | `#4cc3ff` | Aligning torque, counter-steer, pull, heave, torque steer |
| Centering | `#c9d1e0` | High-speed centering, speed damper |
| Soft lock | `#ff4d5e` | Soft lock |
| Impact | `#ff9f1c` | Impact jolt |
| Road | `#3ddc97` | Road |
| Slip | `#ff5ccd` | Front slip, rear slide, wheelspin |
| Thump | `#ffb86b` | Thump |
| Engine | `#a48bff` | Engine, rev limiter, stall |
| Shift | `#ffe14d` | Shift kick |

Vibration strengths are drawn on a square-root scale so weak ones still show; the ring's thickness is linear, so a squeezed share looks its size.

# The tool

`overlay/` (`dryverpunk-overlay`), run through `task overlay`. It needs `ffmpeg` and `ffprobe` on the PATH.

```
task overlay -- drive.csv --still 53.7 -o look.png
task overlay -- drive.csv -o overlay.mov
task overlay -- drive.csv -o frames/%05d.png --from 40 --to 70
task overlay -- drive.csv --burn gameplay.mp4 --offset 12.5 -o with-overlay.mp4
```

- **For a video editor:** a `.mov` is ProRes 4444 with alpha at the panel's size; place it on a track above the footage. `--fps` sets its frame rate (60 by default); `--from` and `--to` pick part of the recording.
- **Burned in:** `--burn` takes the footage's frame rate, length and height (the panel scales to height / 1080 unless `--scale` is given), draws the panel `--margin` px (40 at 1080p) from the bottom-left corner, copies the audio and encodes with x264 at `--crf` 18.
- **Sync:** `--offset` is the recording time at the footage's first frame, in seconds; negative when the recording starts later. Video frame *n* shows recording time `offset + n / fps`; outside the recording the overlay is transparent.
- **Timing:** recordings have one row per game frame at uneven intervals. Each video frame blends the two rows around it, holds the gear and flags, and keeps the strongest impact since the previous video frame so a one-frame jolt isn't lost.
- **Fonts:** the text asks for Chakra Petch, then Inter, then Segoe UI or Arial. `--fonts DIR` adds a folder of font files.

## Input

The tool draws from its own recording model (`overlay/src/recording.rs`): one frame per recorded game frame with every value it draws, each defaulting to zero when a source doesn't have it. One module per format in `overlay/src/input/` converts into it, picked by file extension:

- **`.json`:** the model itself, for any converter to write.
- **`.csv`:** the CET mod's telemetry CSV, columns by name. It records only the vibration cue that played, so a cue's `played` is its strength while it was the one playing, and its frequency is the last it played at.
- **`.drvp`:** not yet. The v3 format is being rebuilt as named channels with a schema, plus events; its reader maps channel names onto the model, a `marker` event can set `sync`, and the `device` stream can supply the delivered force at the device rate.

# Assumptions to replace with data

- **Played vibration strength.** Once vibrations mix, the recording should carry each cue's strength as played after headroom; the overlay then shows the real squeeze. From the CSV, `played` means "the one cue playing".
- **Total requested force.** From the CSV it's `ffb requested` plus the device-stage parts, an approximation of the force asked for before clipping.
- **Sync.** Only `--offset` for now.
