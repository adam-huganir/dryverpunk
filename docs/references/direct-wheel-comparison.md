---
type: Reference
title: Direct Wheel comparison
description: "Dryverpunk compared with Direct Wheel, the existing MIT wheel and FFB mod for Cyberpunk 2077 (natpoh's Moza fork of clevergrant's Logitech mod): features, design, FFB model, safety, and what to take from it."
tags: [references, mods, prior-art, ffb, comparison]
status: draft
resource: https://github.com/natpoh/cp2077-wheel-mod-moza
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-01
sources:
  - resource: https://github.com/natpoh/cp2077-wheel-mod-moza
    title: cp2077-wheel-mod-moza (natpoh), v3.3.1, commit c2fdd86 (2026-06-01)
  - resource: https://github.com/clevergrant/cp2077-wheel-mod
    title: cp2077-wheel-mod (clevergrant), the upstream, v2.31.0
---

# Summary

**Direct Wheel** (`direct_wheel.dll`) is a C++ RED4ext plugin with redscript and a Mod Settings page. It does what Dryverpunk's Phase 1 and much of Phase 2 do: wheel steering and pedals through the same hook, plus physics-driven force feedback. It has two repos:

- **[clevergrant/cp2077-wheel-mod](https://github.com/clevergrant/cp2077-wheel-mod)** (Grant Perdue, MIT). Its description is "Adds support for Logitech G923". It uses the Logitech Steering Wheel SDK, and it was first released on 2026-04-25 (v2.31.0, game 2.31).
- **[natpoh/cp2077-wheel-mod-moza](https://github.com/natpoh/cp2077-wheel-mod-moza)** (fork, MIT). It replaced the Logitech SDK with raw DirectInput8 so that Moza and other wheels work. It's published on Nexus as "Moza & Direct Drive Wheel Support". The latest version is v3.3.1 (2026-06-01), which also targets game 2.31.

This page compares Dryverpunk with the fork at commit `c2fdd86`, and it's based on the fork's **code**. Its README and `ARCHITECTURE.md` still partly describe the upstream: they mention the Logitech SDK, rev-strip LEDs, the greeting and a 200 ms watchdog. In the fork's code, `PlayLeds`, `ClearLeds` and the handshake are empty stubs (`wheel.cpp:1074`), and no watchdog was found.

# How it was missed

It wasn't missed entirely, but it was never assessed as a competing mod.

- **2026-11-24**, the project's first day: the Gemini write-up pointed to it. [Mods](mods.md) and [Credits](credits.md) list it, but only as a "lead" for physics pointers, and the entry says "Not used yet". That same day [task 2](../tasks/02-plugin-language.md) chose Rust, and [task 3](../tasks/03-device-ffb-in-game.md) started the device layer. Nobody read past `rtti_offsets.cpp` to see that it was a finished wheel and FFB mod.
- **The name hid what it does.** The repo says "Adds support for Moza", and the plugin is called `direct_wheel`. Neither says "G923" or "force feedback", which were the words this project searched for.
- **The game version made it look irrelevant.** It targets 2.31, but this project was pinned to 2.50 for the VR Port ([task 1](../tasks/01-vr-port-baseline.md)).
- **The upstream was never recorded.** clevergrant's repo literally says "Adds support for Logitech G923". It's the closest match to this project, and it appears nowhere in the wiki until this page.
- **There was no prior-art check.** No task asked whether an existing mod already does this. Immersive Driving was studied in depth for Option B ([task 4](../tasks/04-xinput-steering-linearity.md)), but it isn't a wheel mod.

Lesson: before starting a phase, search GitHub and Nexus for the feature itself (for example "cyberpunk wheel force feedback"), not just for techniques, and read the top hits' feature lists.

# Feature table

| Area | Dryverpunk | Direct Wheel (natpoh 3.3.1) |
| --- | --- | --- |
| Language and SDK | Rust, red4ext-rs | C++, RED4ext.SDK |
| Game version | 2.50 (pinned for the VR Port) | 2.31 (build 5294808). Not tried on 2.50. The hook hash and input offsets are the same on 2.50. Its fallback physics pointers (`+0x2C8`/`+0x2D0`) are each 8 bytes low for 2.50 (`+0x2D0`/`+0x2D8`, [Memory layout](../internals/memory-layout.md)), but a back-pointer probe scans `0x200`–`0x400` at runtime and may correct this. |
| Requires | RED4ext, redscript, CET, Mod Settings, Codeware | RED4ext, redscript, ArchiveXL, Mod Settings. No CET. Earlier versions shipped a patched `mod_settings.dll`. |
| VR ([CyberpunkVR Port](../using/vr-compatibility.md)) | The design target ([Phase 4](../design/overview.md#roadmap)) | Not considered |
| Distribution | Not released yet (GitHub release workflow, Nexus page drafted) | Nexus, with a FOMOD (Vortex) installer and a zip |
| License | MIT | MIT (© 2026 Grant Perdue) |
| **Device** | | |
| Device API | DirectInput8, exclusive and background with the game window | DirectInput8, exclusive and background (the upstream used the Logitech SDK) |
| Device loop | A [device thread](../design/ffb/model.md#update-rate) at 250/500/1000 per second (`ffb.device_rate`). The force is computed on the game tick and sent from the thread. | A pump thread reads input at 250/s. FFB is computed and sent from the vehicle detour (on the game thread). |
| Wheels | G923 profile, a Logitech vendor profile, a generic "driving" device, and per-setting overrides ([Wheels](../using/hardware/wheels.md)) | Any DirectInput wheel. Tested on Moza R5 and R3 and on Logitech wheels. |
| Pedals on a separate USB device | No | **Yes**: the wheel and pedal devices are chosen by index |
| Axis mapping | Steering, throttle, brake and clutch (eight choices each) | Throttle and brake (dropdown). Steering is fixed to X. |
| Pedal inversion | One switch for all pedals | Separate throttle, brake and clutch switches |
| Clutch as brake | No | Yes (`max(brake, clutch)`) |
| External handbrake lever | Yes ([External handbrake](../using/hardware/handbrake.md)) | No (the handbrake axis isn't injected) |
| **Steering** | | |
| Injection | Detours `UpdateVehicleCameraInput` (hash `501486464`) and writes TurnX `+0x278`, throttle `+0x264` and brake `+0x268` | Same hook, same offsets |
| Mixing with keyboard or pad | Steering: the wheel wins when it's off center. Pedals: the larger value wins. | Steering and pedals: the larger value wins |
| Curve | `wheel^(1/curve)`, curve 1.0 (linear) by default, configurable; the game's own squared turn branch (about TurnX^1.86, [task 4](../tasks/04-xinput-steering-linearity.md)) is turned off at startup (`useAlternativeTurnUpdate`) | Fixed `sqrt` (assumes the game squares the input) |
| Wheel range to full lock | `steer.range_deg` (540° default) | The operating range set in G HUB or Pit House (720° recommended) |
| Speed compensation | The drive model's smoothing and speed limit are removed at CET startup (`startup_tweaks.lua`) | A "speed steering boost" multiplier: up to 2× at 100 mph. Turn and return speed come from a separate TweakXL mod (Steering Speed Configurator). |
| Center deadzone | None (the FFB's minimum force ramps through center) | 0–5° |
| **Gearbox** | | |
| Manual gearbox | **Yes**: H-shifter and clutch, paddles, stalling, strict clutch ([task 9](../tasks/09-manual-gearbox.md)) | No |
| **Buttons** | | |
| Wheel buttons | Sent as Xbox pad buttons, so the game's own pad bindings apply ([Input mappings](../using/input-mappings.md)) | Each button maps to one of 48 actions in Mod Settings, sent as keyboard and mouse input (`SendInput`). A low-level keyboard hook drops G HUB's synthetic keys. Moza's extra buttons are supported. |
| Let There Be Flight | No | **Yes** (a bridge): yaw, surge, lift, pitch, roll and flight-mode buttons |
| **Force feedback** | | |
| Model | Built from vehicle state and memory reads ([task 8](../tasks/08-ffb.md)) | A heuristic from speed, yaw rate and steering position (`UpdateCenteringSpring`) |
| Aligning torque | Lateral acceleration × trail at the grip in use; goes light at the limit ([08.1](../tasks/08-ffb/08.1-aligning-torque.md)) | "Active torque": steering shape × yaw load × a grip factor that falls off once the yaw rate passes the car's `turnRate` |
| Centering | Device spring by speed, then a high-speed centering pull plus a damper ([08.2](../tasks/08-ffb/08.2-centering.md)) | Device spring by speed², wheelbase and yaw, with an optional non-linear boost near center |
| Damper and friction | Device damper and friction by speed | Device damper (0.3–0.7) and friction by speed |
| Soft lock | Yes ([08.4](../tasks/08-ffb/08.4-soft-lock.md)) | No |
| Road texture | Texture by surface material, its frequency from the speed; bumps are a separate thump ([08.5](../tasks/08-ffb/08.5-road-suspension.md)) | 25 Hz sine from a "suspension activity" signal (change in roll and pitch rate, plus vertical speed); material lookup unused |
| Impacts | Jolts toward the side that was hit, thumps and landings ([08.6](../tasks/08-ffb/08.6-impacts.md)) | A speed drop of more than 5 m/s in one tick, with the direction guessed from the steering side, plus bump jolts from suspension spikes. Its code says `OnVehicleBumpEvent` is broken on 2.31. |
| Slip | Understeer buzz, rear-slide rumble and wheelspin ([08.7](../tasks/08-ffb/08.7-slip-effects.md)) | A countersteer push from lateral velocity, gated by the grip factor |
| Engine and gears | Engine buzz, shift kick and rev-limiter shudder ([08.8](../tasks/08-ffb/08.8-engine-drivetrain.md)) | No |
| Per-car feel | Mass^0.5 steering weight ([task 8](../tasks/08-ffb.md#per-car-steering-weight)), and full lock and wheelbase from memory | Wheelbase sets cruise speed and centering, and `turnRate` sets the yaw reference (memory reads) |
| In the air | Light wheel, landing thump | Every effect stops |
| Tuning on the page | Master gain, minimum force, a few strengths, and an on/off switch per effect | A strength slider (0–100%) per effect |
| **Safety** | | |
| Force gate | Zero force in menus, on pause, in photo mode, while loading, on alt-tab and as a passenger. A watchdog, a fade, Pause to kill and a toggle button ([08.10](../tasks/08-ffb/08.10-safety-gate.md)). | Force goes only to the player's car and stops below a speed threshold. Force is updated only from the detour, so it isn't cleared when the detour stops (no watchdog in the code). |
| **Extras** | | |
| Rev LEDs | Through the Logitech driver, off by default; passed the FFB bench test and a drive (the earlier HID++ way broke FFB and was removed) ([G923](../using/hardware/g923.md#rev-lights)) | Stubs in the fork. The upstream drove them, plus a music visualizer, through the Logitech SDK. |
| HUD widgets | a stack with the steering wheel, tachometer, pedals and force feedback cue ([task 11](../tasks/11-hud-widgets.md)) | No |
| Telemetry out | Planned (Phase 6) | Recommends a separate SimHub telemetry mod (Nexus 29767) |
| Developer tools | `task probe`, a [memory scan](../internals/memory-scan.md), CSV recording, a poke box, triage | `input_probe`, `ffb_probe`, `wheel_reset` |
| Offsets | Fixed offsets, checked on 2.50 ([Memory layout](../internals/memory-layout.md)). Since 2026-12-01 the physics pointers are found by back-pointer when the fixed ones are wrong | Read from RTTI properties (`CClass::GetProperty`) where the class exposes them, else fixed fallbacks; on 2.50 none of its fields are RTTI properties, so it always falls back. A runtime back-pointer probe finds the physics pointers. |

# Where each is ahead

**Dryverpunk**: game 2.50 and VR, the manual gearbox, soft lock, a fuller [safety gate](../design/ffb/safety.md), FFB from measured physics (aligning torque from lateral acceleration and grip, and the engine and drivetrain cues), a faster device thread, HUD widgets, and a measured steering curve instead of an assumed square.

**Direct Wheel**: it's released and used by players, with an installer. It has been tested on more hardware (Moza direct drive), and it supports pedals on a separate device, separate pedal inversion, clutch as brake, the Let There Be Flight bridge, per-button action binding, and a strength slider per effect.

# Worth taking (MIT, credit in [Credits](credits.md))

| Idea | Why | State (2026-12-01) |
| --- | --- | --- |
| Pedals on a separate device | Common in sim rigs (for example Moza pedals with a Logitech wheel) | **Built:** `pedals.*` settings, `crates/plugin/src/input/pedals.rs` ([Separate pedals](../using/hardware/wheels.md#separate-pedals)). Not checked with real pedals |
| Separate pedal inversion, clutch as brake | Cheap. Inverted pedals are common on Moza and Fanatec. | **Built:** each pedal's bind keeps its direction (`wheel.throttle`/`brake`/`clutch`; per-pedal invert switches until 2026-12-11), `wheel.clutch_as_brake` |
| Logitech SDK for the rev LEDs | The upstream lit the G923's LEDs with `LogiPlayLeds` alongside FFB. Ours, written over HID++, broke FFB. | **Built without the SDK:** the SDK's `LogiPlayLedsDInput` is a driver escape on the DirectInput device, so the plugin sends that escape itself (`Wheel::play_leds`). It passed the FFB bench test and a drive, and HID++ was removed. The driver doesn't flash them over the red line, so the plugin blinks them ([G923 rev lights](../using/hardware/g923.md#rev-lights)) |
| Reading offsets from RTTI | Survives game patches for properties the RTTI exposes | **Not possible on 2.50:** none of our offsets are RTTI properties, and the physics classes aren't RTTI classes, so the fork's lookups always fall back. **Built instead:** its back-pointer search for the physics pointers (`wheel_phys::locate`, [Memory layout](../internals/memory-layout.md)) |
| Let There Be Flight bridge | A popular mod. Its inputs are known. | Skipped (owner's decision, 2026-12-01) |
| A speed-drop collision fallback | A backup in case the bump event fails on some cars | Not needed so far ([08.6](../tasks/08-ffb/08.6-impacts.md)) |

Before reusing any of its code, read the file and add a row to [Credits](credits.md). The license is MIT, so this is allowed with the copyright notice.
