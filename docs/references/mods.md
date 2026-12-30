---
type: Reference
title: Mods and tools
description: Related Cyberpunk 2077 mods, SDKs, and tools.
tags: [references, mods, tools]
status: stable
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Related mods

| Mod | Role / relationship |
| --- | --- |
| [CyberpunkVR Port](https://github.com/dariulone/cyberpunk-vr-port) | VR target ([VR compatibility](../using/vr-compatibility.md)). Shared-memory coordination, 3D dash HUD, ±162.5° cabin wheel archive. |
| [Direct Wheel (Moza)](https://github.com/natpoh/cp2077-wheel-mod-moza) & [upstream](https://github.com/clevergrant/cp2077-wheel-mod) | Existing MIT C++ wheel + FFB mod (game 2.31). Uses the same `UpdateVehicleCameraInput` hook and DirectInput8; Dryverpunk adds 2.50/VR, manual gearbox, soft lock, physics-based FFB, safety gate, and HUD. Ideas adopted: separate pedals, per-pedal invert, clutch-as-brake, back-pointer physics probe. |
| [Immersive Driving](https://github.com/ArthurHub/Cyberpunk2077-Immersive-Driving) | Reference for the `UpdateVehicleCameraInput` hook (`501486464`) and `vehicle::BaseObject` input offsets. |
| [Enhanced Vehicle System](https://github.com/hgyi56/enhanced-vehicle-system) | Reference for car control script calls and multi-tap timing. |
| [Authentic Shift](https://www.nexusmods.com/cyberpunk2077/mods/6823) | Recommended alongside Dryverpunk for realistic gear ratios/RPM curves. |
| [Cyber Vehicle Overhaul](https://www.nexusmods.com/cyberpunk2077/mods/3016) | Recommended handling base (pick one handling mod only). |
| [Slope Traction and Driving Friction Fix](https://www.nexusmods.com/cyberpunk2077/mods/17209) | Removes hidden traction assists that distort FFB. |
| [Manual Transmission V10](https://www.nexusmods.com/cyberpunk2077/mods/28342) / [khaganmv](https://www.nexusmods.com/cyberpunk2077/mods/15562) | Replaced by Dryverpunk's built-in manual gearbox; V10 showed `Vehicle/BlockChangeGear`. |
| [Limitless Bridge](https://www.nexusmods.com/site/mods/2151) | ViGEm rumble-to-FFB bridge; remove once using Dryverpunk. |

# Other driving mods in the log

Getting into another car logs `other mod: <mod> on <vehicle record>: <its records>, uphill assist <value>` when the car uses a known mod's TweakDB records. Mods are known by their record prefixes (`OTHER_MODS` in `crates/plugin/src/other_mods.rs`; so far Authentic Shift). Mods that change the game's own records in place, such as General Vehicle Fixes, can't be found this way.

# Tools and SDKs

- [RED4ext](https://github.com/WopsS/RED4ext) / [RED4ext.SDK](https://github.com/WopsS/RED4ext.SDK) & [red4ext-rs](https://github.com/jac3km4/red4ext-rs) / [red4ext-rs-bindings](https://github.com/jac3km4/red4ext-rs-bindings): Rust plugin loader and RTTI bindings.
- [RED modding wiki](https://wiki.redmodding.org/cyberpunk-2077-modding): game types, TweakDB, input files.
- [SimHub external sim integration](https://manual.simhubdash.com/external-sim-integration): UDP telemetry target (Forza Data Out).
- [Open Knowledge Format](https://github.com/open-knowledge-format/open-knowledge-format): wiki format.
