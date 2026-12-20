---
type: Project Plan
title: Overview
description: Goal, v1/v2 scope, target setup and the phase roadmap for the Cyberpunk 2077 G923 wheel and FFB plugin.
tags: [plan, scope, roadmap]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Goal

Build one RED4ext plugin that makes a Logitech G923 drive Cyberpunk 2077 like a sim: a 1:1 steering angle, analog pedals, a working H-shifter and clutch, and force feedback computed from vehicle state. It must run beside the CyberpunkVR Port. See [Architecture](architecture.md).

# Scope

**v1 (must have)**

- Wheel steering with a real, linear angle, not stick emulation with the game's smoothing
- Throttle and brake on separate analog axes
- Telemetry-driven force feedback: centering, [aligning torque](../tasks/08-ffb/08.1-aligning-torque.md), damping, collision jolts ([FFB model](ffb/model.md))
- Safety: zero force outside active driving, plus a watchdog ([Safety rules](ffb/safety.md))

**v2 (after v1 is solid)**

- H-shifter gear selection and a clutch axis (built, [task 9](../tasks/09-manual-gearbox.md))
- Rumble and Trueforce texture layer (open)
- Turning the VR Port's in-game wheel to match the physical wheel angle (built, [VR compatibility](../using/vr-compatibility.md))
- UDP telemetry out to SIM Dashboard / SimHub (Forza Data Out and `dryverpunk-debug` v1 built)

# Target setup

| Item | Detail |
| --- | --- |
| Wheel base | Logitech G923 (gear-driven, 900° range) |
| Pedals | G923 3-pedal set: throttle, brake, clutch |
| Shifter | Logitech Driving Force Shifter, 6 speeds + reverse |
| Game | Cyberpunk 2077 PC, 2.50 (the VR Port works on it; see [task 1](../tasks/01-vr-port-baseline.md)) and 2.51, whose offsets aren't checked in game yet ([Game builds](../internals/memory-layout.md#game-builds)) |
| VR | CyberpunkVR Port (OpenXR or SteamVR) |

Hardware details: [G923](../using/hardware/g923.md).

# Roadmap

Phase 0 is a set of [tasks](../tasks/index.md). [Task 4](../tasks/04-xinput-steering-linearity.md) decided the input design: Option B, direct injection, plus drive-model steering changes set at CET startup. After that, the phases run in order, and each ends with a "done when" check that can be tested in the game.

| Phase | Status | Work | Done when |
| --- | --- | --- | --- |
| 1. Input MVP (flat screen) | Done | The wheel steers; separate throttle and brake axes; steering range, curve, axis mapping and invert on the Mod Settings page ([Settings](../using/settings.md)). Uses Option B (direct injection) and the startup drive-model changes (`startup_tweaks.lua`), per task 4. | A lap around a fixed route steers and brakes predictably, with no stick emulation artifacts. |
| 2. FFB v1 | Mostly done; some effects partial ([task 8](../tasks/08-ffb.md#result)) | [Task 8](../tasks/08-ffb.md) and its subtasks: per-tick telemetry, the [FFB model](ffb/model.md), the [safety system](ffb/safety.md), hot-reloaded tuning. | The wheel self-centers with speed, goes light when the front tires slide, jolts on impact, and goes to zero force in menus, on pause and on alt-tab. |
| 3. Texture layer | Not started; the game's rumble is captured but dropped | Capture `XInputSetState` rumble and mix it in as periodic effects; map collision vs road vs weapon if [task 6](../tasks/06-rumble-source.md) found the event names. | Rumble adds feel without hiding the constant force. |
| 4. VR integration | Done; passed in headset 2026-12-02 | Runtime compatibility with CyberpunkVR Port ([VR compatibility](../using/vr-compatibility.md)): VR-aware focus, VR menu safety gate, live steering-curve suppression, Direct-mode center hold, optional 325° cabin-wheel lock match ([task 7](../tasks/07-ingame-wheel-lock-to-lock.md)) and VR HUD toggle. | Driving in the headset works with unfocused desktop mirror, VR menus drop FFB, VR steering overrides don't fight the wheel, and full lock can match the 325° cabin wheel. |
| 5. H-shifter and clutch | Done | Gear buttons select the gear directly; neutral when no gear button is held; the clutch gates gear changes; optional stall and grind. Decided (2026-11-25): Dryverpunk drives the transmission itself through the state found in memory, not through a gearbox mod; started early as [task 9](../tasks/09-manual-gearbox.md). | A route can be driven in 1st–6th and reverse using only the shifter and clutch. |
| 6. Telemetry out | In progress | Non-blocking UDP telemetry exporter (`crates/core/src/telemetry_export/`): Forza Data Out (`forza_dash` 311 B and `forza_horizon` 324 B) for Stryder-IT SIM Dashboard and SimHub, plus per-drive [`.drvp` debug recordings](drvp-format.md). | SIM Dashboard or SimHub shows a live dash (and optionally drives a shaker effect) from Cyberpunk data. |
| 8. Split and restyle (1.0) | Design in review | Separate mods (input with force feedback, and feel) on shared crates ([Split into mods](mod-split.md)), and the code brought to [Code style](../contributing/code-style.md) ([task 16](../tasks/16-core-rewrite.md)). | Each mod installs alone, and every feature works as before. |
| 7. Other wheels | In progress | Per-model wheel profiles (`crates/core/src/profile/`) built from [Wheel references](../references/wheels.md) and marked unverified until someone measures them: Logitech G29 / G923 PlayStation, G920, G25 / G27, Moza bases. An unknown wheel opens with the generic profile, also when DirectInput types it "first person" as Moza bases are. Started 2026-12-05 from player reports ([Wheels](../using/hardware/wheels.md)). Since 2026-12-11 every override is a bind set by pressing the input, on the wheel or any other controller, so separate pedals, levers and shifters need no profile ([task 12](../tasks/12-device-binds.md)). | A reporter's wheel opens with its profile, centers with the right force sign, and drives with its pedals and shifter without overrides; the profile is then marked verified. |
