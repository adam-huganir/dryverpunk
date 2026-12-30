---
type: Project Plan
title: Overview
description: Goal, scope, target setup, and phase roadmap.
tags: [plan, scope, roadmap]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Goal & target setup

One RED4ext plugin making a steering wheel drive Cyberpunk 2077 like a sim: linear 1:1 steering, separate analog pedals, H-shifter/paddles/clutch, physics-driven force feedback, and full coexistence with [CyberpunkVR Port](../using/vr-compatibility.md).

- **Reference hardware:** Logitech G923 (900°, 3 pedals, Driving Force Shifter), plus G29/Moza/generic wheel profiles and any USB pedals/handbrake/shifter via binds.
- **Game builds:** Cyberpunk 2077 PC 2.50 and 2.51.

# Roadmap

| Phase | Status | Summary |
| --- | --- | --- |
| 1. Input MVP | Done | Direct vehicle input hook (`UpdateVehicleCameraInput`) + CET drive-model pass-through (`startup_tweaks.lua`) + Mod Settings. |
| 2. FFB v1 | Mostly done | Two-stage FFB model ([FFB model](ffb/model.md)), [safety gate](ffb/safety.md), per-effect switches; damage feel (08.11) open. |
| 3. Texture layer | Not started | Mix captured `XInputSetState` rumble into periodic effects. |
| 4. VR integration | Done | CyberpunkVR Port detection, unfocused OpenXR heartbeat, VR menu gate, road-curve suppression, 325° cabin match, 3D dash HUD. |
| 5. H-shifter & clutch | Done | Native manual gearbox, paddles, PRND, real stall, slipping clutch, rev matching ([Gearbox rules](gearbox-rules.md)). |
| 6. Telemetry out | In progress | Forza Data Out UDP (`forza_dash` / `forza_horizon`) for SIM Dashboard/SimHub + `.drvp` v3 recordings. |
| 7. Other wheels | In progress | Vendor profiles (`crates/core/src/profile/`) + universal press-to-bind across devices. |
| 8. Split & restyle (1.0) | In progress | Modular crates ([Split into mods](mod-split.md)) and code style rewrite ([Task 16](../tasks/16-core-rewrite.md)). |
