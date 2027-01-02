---
type: Guide
title: FFB video overlay
description: Post-drive .drvp telemetry video overlay (task overlay).
tags: [ffb, overlay, video, telemetry]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-10
---

Standalone CLI (`crates/overlay/`, `task overlay`; requires `ffmpeg` and `ffprobe` on PATH) that renders a gameplay FFB HUD (958 × 300 px at 1080p) offline from a `.drvp` v3 (or `.json`) recording.

# Visual elements

- **Dial (`--widget dial`):** Rotating rim with soft-lock ticks, thickness for spring/damper/friction, stacked force-group arcs, delivered-force pointer (red on clip), impact flash, angle/gear readout, and vibration ring + 5 vibration cells underneath.
- **Strip chart (`--widget chart`):** Rolling 8-second trace of delivered force, force groups, clipping, impact markers, stacked vibrations, and legend.
- **Groups:** Tires (`#4cc3ff`), Centering (`#c9d1e0`), Soft lock (`#ff4d5e`), Impact (`#ff9f1c`), Road (`#3ddc97`), Slip (`#ff5ccd`), Thump (`#ffb86b`), Engine (`#a48bff`), Shift (`#ffe14d`).

# Usage

```
task overlay -- drive.drvp --still 53.7 -o look.png
task overlay -- drive.drvp -o overlay.mov [--split] [--from 40 --to 70]
task overlay -- drive.drvp --burn gameplay.mp4 --sync 3.2 -o with-overlay.mp4
task overlay -- drive.drvp --burn gameplay.mp4 --offset 12.5 -o with-overlay.mp4
```

- Outputs ProRes 4444 `.mov` with alpha, PNG sequence, or x264 burned video (`--crf 18`, `--margin 40`).
- Sync via `--offset <s>` or `--sync <s>` against a `mark_key` marker: the footage time where the white `MARK N` block first shows, and `--mark N`. Uses Chakra Petch / Inter if installed (`--fonts DIR`), else Segoe UI / Arial.
- Reads the `.drvp` `frame` stream by channel name (`speed`, `rpm`, `gear`, `steer_deg`, `steer_range_deg`, `ffb_*`).
