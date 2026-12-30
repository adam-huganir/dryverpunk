---
type: Reference
title: Wheel references
description: VID:PID and DirectInput notes for wheels across vendors.
tags: [hardware, reference, wheels, directinput]
status: draft
generated:
  by: omp/claude-opus-4.6
  at: 2026-12-05
---

VID:PIDs (hex) and DirectInput behavior for wheels. Built-in profiles cover Logitech G-series and Moza bases; other wheels use the generic profile until measured with `task probe` ([Adding hardware](../contributing/hardware.md)). DirectInput axis order: X, Y, Z, Rx, Ry, Rz, slider 0, slider 1.

# Logitech (`046D`)

| Wheel (mode) | PID | Rotation | Notes |
| --- | --- | --- | --- |
| G923 Xbox/PC | `C26E` (Xbox init: `C26D`) | 900° | Measured in-repo ([G923](../using/wheels.md#logitech-g923-notes)) |
| G923 PS/PC | `C266` | 900° | Same buttons as G29 |
| G29 | `C24F` (PS4: `C260`, compat: `C294`) | 900° | Verified |
| G920 | `C262` (Xbox init: `C261`) | 900° | Same layout as G923 Xbox without dial/+/- |
| G27 / G25 | `C29B` / `C299` | 900° | Clutch on slider 1; gear button indices vary |
| DFP / DFGT | `C298` / `C29A` | 900° | — |
| MOMO Racing / Force | `CA03` / `C295` | 240° / 270° | Needs old LGS 5.10.127 |

- **Axes:** X steer, Y throttle, Rz brake, slider 0 clutch (slider 1 on G25/G27); pedals rest at +max.
- **One device:** wheel, pedals, and Driving Force Shifter share one DirectInput device.
- **Driver:** G HUB (or LGS) required for mode-switching to native HID PID. Force sign `-1`. Rev LEDs use DirectInput `Escape` cmd 0 (no SDK required).
- **Buttons (0-based):** G29/G923-PS: b0–3 face, b4/5 paddles, b6/7 R2/L2, b8/9 Share/Options, b10/11 R3/L3, b12–17 gears 1–6, b18 R, b19/20 +/-, b21/22 dial, b23 enter, b24 PS. G920/G923-Xbox: b0–3 A/B/X/Y, b4/5 paddles, b6/7 Menu/View, b8/9 RSB/LSB, b10 Xbox, b11 R, b12–17 gears 1–6 (+ b18–22 on G923).

# Moza (`346E`)

| Base | PID (V1 / V2) | Notes |
| --- | --- | --- |
| R3 | `0005` / `0015` | — |
| R5 | `0004` / `0014` | R5 Pro PID unconfirmed |
| R9 | `0002` / `0012` | — |
| R12 | `0006` / `0016` | — |
| R16 / R21 / R25 Ultra | `0000` / `0010` | Shared PID |

- **Peripherals share VID `346E`** (pedals `0001`/`0003`/`0011`, shifters/handbrake `001E`–`0023`): match exact base PIDs, never `Products::Any`.
- **Quirks:** Bases may report DirectInput type `0x18` (`1STPERSON`) rather than `0x16` (`DRIVING`); `Wheel::open` accepts both. Pit House must be installed; set `wheel.rotation_deg` to match Pit House (profile assumes 900°). Standard DirectInput FFB works without SDK; check `force_sign`.
- **Axes/buttons:** X steer; base-attached pedals typically Z throttle / Rz brake (sometimes Y throttle). ES wheel: A–Y b0–3, D-pad b4–7, paddles b12/13.

# Other vendors (generic profile until measured)

- **Fanatec (`0EB7`):** CSL DD / GT DD Pro / ClubSport DD `0020`, CSL Elite `0E03`/`0005`, ClubSport V2/V2.5 `0001`/`0004`, DD1/DD2 `0006`/`0007`, DD+ `01E9`; USB pedals `6204`/`6205`/`6206`/`183B`. Power-button modes change PID (red=PC, yellow=compat `0004`, green=Xbox). Plain DirectInput works with Fanatec App; axis order and force sign unconfirmed.
- **Thrustmaster (`044F`):** T300 RS `B66E`/`B66D`/`B66F` (T-GT II reuses), TX `B669`, T248 `B696`/`B69A`, T500 `B65E`, TS-PC `B689`, TS-XW `B692`/`B691`, T598 unconfirmed. 900° (T248) or 1080° (most others). Plain DirectInput; no public SDK; axes/force sign unconfirmed.
- **Simagic:** Alpha/Mini/U/M10 `0483:0522` (STMicroelectronics VID — do not match vendor-wide), EVO `3670:0500`–`0502`. Needs SimPro Manager; 1080° default.
- **VNM:** DirectInput FFB with SimCenter; VID:PID unconfirmed.
