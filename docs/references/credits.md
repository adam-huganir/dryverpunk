---
type: Reference
title: Credits and attribution
description: Outside projects, libraries, and facts used, with licenses.
tags: [references, credits, licenses]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

Dryverpunk is MIT-licensed. Facts/API usage from GPL sources is permitted; never copy GPL code without explicitly relicensing.

# Linked crates (plugin DLL)

| Project | License | Used for |
| --- | --- | --- |
| [red4ext-rs](https://github.com/jac3km4/red4ext-rs) / [RED4ext.SDK](https://github.com/wopss/RED4ext.SDK) | MIT | Plugin lifecycle, hooks, address hashes |
| [red4ext-rs-bindings](https://github.com/jac3km4/red4ext-rs-bindings) | MIT | RTTI types (`GameObject`, `VehicleObject`, `BikeObject`) |
| [windows-rs](https://github.com/microsoft/windows-rs) | MIT / Apache-2.0 | DirectInput8, Win32, module lookup |
| [miniz_oxide](https://github.com/Frommi/miniz_oxide), [zip](https://github.com/zip-rs/zip2) | MIT / Zlib / Apache-2.0 | `.drvp` deflation and bug report zips |
| [serde](https://github.com/serde-rs/serde) / `serde_json` | MIT / Apache-2.0 | `.drvp` metadata, env scan |
| [thiserror](https://github.com/dtolnay/thiserror), [atomic_float](https://github.com/thomcc/atomic_float), [bytemuck](https://github.com/Lokathor/bytemuck), [semver](https://github.com/dtolnay/semver), [winresource](https://github.com/BenjaminRi/winresource) | MIT / Apache-2.0 / Zlib | Errors, lock-free floats, Forza UDP packets, version resources |

# Runtime dependencies (user-installed)

| Project | License | Role |
| --- | --- | --- |
| [RED4ext](https://github.com/wopss/RED4ext) | MIT | Plugin loader and address library |
| [Cyber Engine Tweaks](https://github.com/maximegmd/CyberEngineTweaks) | GPL-3.0 | Runs `cet/dryverpunk/` Lua mod (API calls only) |
| [Codeware](https://github.com/psiberx/cp2077-codeware) | MIT | HUD `inkWidget` reparenting, debug reflection |
| [Mod Settings](https://github.com/jackhumbert/mod_settings) | MIT | In-game settings UI (`redscript/dryverpunk/settings.reds`) |
| [redscript](https://github.com/jac3km4/redscript) | MIT | Compiles `redscript/dryverpunk/` |
| [CyberpunkVR Port](https://github.com/dariulone/cyberpunk-vr-port) | MIT | VR target, shared memory (`CyberpunkVR_Hands_Shared`), 3D dash mount |

# Contributed code

| Contributor | License | What |
| --- | --- | --- |
| [javah88-dev](https://github.com/javah88-dev) ([#102](https://github.com/adam-huganir/dryverpunk/pull/102), [#103](https://github.com/adam-huganir/dryverpunk/pull/103), [#104](https://github.com/adam-huganir/dryverpunk/pull/104), [#110](https://github.com/adam-huganir/dryverpunk/pull/110)) | MIT | Adapted: the kill switch's messages and clearing it from the settings (`ffb_switch.rs`), Delete to unset a bind, cruise control (`crates/input/src/cruise.rs`), switching off the game's uphill assist (`startup_tweaks.lua`), finding other driving mods by their record names (`other_mods.rs`), and in `crates/core/src/ffb/` the brake buzz, wheelspin from the wheels' own speed, flat tires, bumps, the road texture's pitch by speed and harder thumps for harder hits |

# Facts, offsets, and ideas (no code copied)

| Source | License | What we learned |
| --- | --- | --- |
| Hardwired ([javah88-dev](https://github.com/javah88-dev)) | Contributed | Wheel `+0xF8` lateral contact speed and 12°/22° front slip grip window |
| [Immersive Driving](https://github.com/ArthurHub/Cyberpunk2077-Immersive-Driving) | GPL-3.0 | `UpdateVehicleCameraInput` hook (`501486464`) and `vehicle::BaseObject` input offsets |
| [CyberpunkVR Port](https://github.com/dariulone/cyberpunk-vr-port) | MIT | Shared memory slots, cabin wheel range (±65° / ±162.5°), `useAlternativeTurnUpdate`, VR dash natives |
| [Direct Wheel](https://github.com/natpoh/cp2077-wheel-mod-moza) / [upstream](https://github.com/clevergrant/cp2077-wheel-mod) | MIT | Separate USB pedals, per-pedal inversion, clutch-as-brake, physics back-pointer probe |
| [NativeDB](https://nativedb.red4ext.com/) & [cp2077-nativedb](https://github.com/rayshader/cp2077-nativedb) | MIT (source) | RTTI vehicle classes, blackboards, TweakDB flats, dump schema |
| [Decompiled game scripts](https://codeberg.org/adamsmasher/cyberpunk) | CDPR | Vehicle lights, blinkers, doors, windows, spoiler, radio, Crystal Coat calls |
| [Enhanced Vehicle System](https://github.com/hgyi56/enhanced-vehicle-system) | MIT | Car control script calls, 0.25 s multi-tap window, replaced methods |
| [Let There Be Flight](https://github.com/jackhumbert/let_there_be_flight) / [SDK fork](https://github.com/jackhumbert/RED4ext.SDK) & [Kineticle](https://github.com/m1nsook/CP2077/tree/main/Kineticle) | MIT | `vehicle::BaseObject` physics pointers (`+0x2D0`/`+0x2D8`), `WheeledPhysics` wheel runtime offsets (`+0x5E0`, stride `0x188`) |
| [GTAVManualTransmission](https://github.com/ikt32/GTAVManualTransmission) | Unstated | Logitech DirectInput `Escape` cmd 0 for rev LEDs |
| [Manual Transmission V10](https://www.nexusmods.com/cyberpunk2077/mods/28342) | Nexus perms | `Vehicle/BlockChangeGear` option to block automatic shifting |
| [Authentic Shift](https://www.nexusmods.com/cyberpunk2077/mods/6823) & [Manual Transmission](https://www.nexusmods.com/cyberpunk2077/mods/15562) | Nexus perms | Confirmed Lua vehicle API and TweakDB calls |
| [OpenFFBoard](https://github.com/Ultrawipf/OpenFFBoard) | MIT | Endstop wall pattern, idle spring/damper/friction filtering |
| [irFFB wiki](https://github.com/nlp80/irFFB), [BeamNG docs](https://documentation.beamng.com/support/hardware/steering_wheel_setup), SimHub forums, Moza blog | Various (docs only) | Telemetry upsampling, low-speed force reduction, slip/impact/road vibration heuristics |
| Gäfvert & Svendenius 2003; Bhardwaj et al. 2020; Wikipedia | Academic / CC BY-SA | Tire brush model, pneumatic trail, slip angle, aligning torque formulas |
| Forza Data Out UDP spec | Public spec | 232 / 311 / 324-byte UDP telemetry packet layouts |
| Wheel ID tables ([librecorsa](https://docs.librecorsa.org/porting/wheel-hardware/), Linux `hid-ids.h`, PCGamingWiki, `usb.ids`, [MOZA directInput_demo](https://github.com/MOZA-Racing/directInput_demo)) | Various (facts only) | Vendor VID:PIDs, DirectInput axis/button layouts, Moza `1STPERSON` device type |
| DirectInput [`DICONDITION`](https://learn.microsoft.com/en-us/previous-versions/windows/desktop/ee416601(v=vs.85)) docs | Microsoft | Condition/periodic effect field ranges and formulas |

# Build, docs, and overlay tools (not shipped in plugin)

- **Overlay (`crates/overlay/`):** `resvg` (MIT/Apache-2.0), `clap` (MIT/Apache-2.0), `serde`/`serde_json`, external `ffmpeg`/`ffprobe`, Chakra Petch & Inter fonts (OFL 1.1).
- **Bench (`crates/bench/`):** [egui/eframe](https://github.com/emilk/egui) (MIT/Apache-2.0), `raw-window-handle` (MIT/Apache-2.0/Zlib), `serde`/`serde_json`.
- **Docs & build:** [OKF](https://github.com/open-knowledge-format/open-knowledge-format) (Apache-2.0), [Kiso](https://github.com/oak-invest/kiso) (Apache-2.0), Lucide (ISC), Mermaid (MIT), KaTeX (MIT), LLVM/libclang (Apache-2.0).

Cyberpunk 2077 © CD PROJEKT S.A. No game files are shipped.
