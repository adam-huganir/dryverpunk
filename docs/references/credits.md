---
type: Reference
title: Credits and attribution
description: Every outside project, dataset and write-up this project uses or learned from, with what was used, where, and under which license, for attribution at release.
tags: [references, credits, licenses, attribution]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# How to use this page

Add an entry in the same change whenever outside code, data, facts or ideas go into the project ([Development](../development.md#conventions)). Say **what** was taken and **where** it's used. Licenses are from each project's repository as of the date given. Re-check them before a release.

This project is **MIT-licensed** (`LICENSE`; `license = "MIT"` in both crates), chosen on 2026-11-24. Using MIT and permissive sources, and facts or API calls from GPL ones, is compatible with that. If the project ever needs more than API use or facts from a GPL source (real code), the owner is willing to relicense under the GPL. These are non-commercial mods, so the GPL isn't a problem. That switch is the owner's decision, made deliberately, not a side effect of copying code.

# Code we link against (ships in the DLL)

| Project | License | Used for | Where |
| --- | --- | --- | --- |
| [red4ext-rs](https://github.com/jac3km4/red4ext-rs) (jac3km4) | MIT | Plugin shell: lifecycle, state listeners, logging, global exports, `hooks!` / `attach_hook`, `addr_hashes::resolve` | `plugin/` (git dependency, tag `v0.11.2`) |
| [RED4ext.SDK](https://github.com/wopss/RED4ext.SDK) (WopsS) | MIT | C++ SDK that red4ext-rs builds and binds | Via red4ext-rs (submodule) |
| [windows-rs](https://github.com/microsoft/windows-rs) (Microsoft) | MIT or Apache-2.0 (dual; the repo reports Apache-2.0) | DirectInput8, Win32 windows and keyboard, module lookup | `src/wheel.rs`, `plugin/src/*.rs`, `examples/ffb_probe.rs` |
| Other crates | Various | Transitive dependencies | Generate the full list with `cargo tree` / `cargo about` before release |

# Runtime dependencies (installed by the user, not shipped)

| Project | License | Relationship |
| --- | --- | --- |
| [RED4ext](https://github.com/wopss/RED4ext) (WopsS) | MIT | Loads the plugin; provides hooking and the address library |
| [Cyber Engine Tweaks](https://github.com/maximegmd/CyberEngineTweaks) | GPL-3.0 | Runs our Lua mod (`cet/cyber-dryver/`). The mod calls CET's API; no CET code is copied. |
| [TweakXL](https://github.com/psiberx/cp2077-tweak-xl) (psiberx) | MIT | Used on 2026-11-25 only, for task 4's drive-model tests (`.yaml` at game start). Not a dependency now: `cet/cyber-dryver/startup_tweaks.lua` sets the flats instead. |
| [Codeware](https://github.com/psiberx/cp2077-codeware) (psiberx) | MIT | `Reflection` API used by the telemetry explorer's blackboard listing and class dump |
| [CyberpunkVR Port](https://github.com/dariulone/cyberpunk-vr-port) (dariulone) | MIT | VR target (Phase 4); not integrated yet |

# Facts, data and techniques we learned from (no code copied)

| Source | License | What we took | Where it's used |
| --- | --- | --- | --- |
| [Immersive Driving](https://github.com/ArthurHub/Cyberpunk2077-Immersive-Driving) (ArthurHub) | **GPL-3.0** | The hook target `vehicle::BaseObject::UpdateVehicleCameraInput` (address hash `501486464`), the driving-input offsets on `vehicle::BaseObject` for game 2.5 (Accelerate `0x264`, Decelerate `0x268`, Handbrake `0x26C`, forward axis `0x270`, TurnX `0x278`, LeanFB `0x27C`), and the per-tick order (inputs written → hook → consumed). Read 2026-11-24 from `src/plugin/VehicleHook.cpp` and `src/plugin/DrivingRuntime.cpp`. | `plugin/src/vehicle_input.rs` (Option B, [task 4](../tasks/04-xinput-steering-linearity.md)) |
| [Direct wheel / Moza support](https://github.com/natpoh/cp2077-wheel-mod-moza) (natpoh, © 2026 Grant Perdue) | MIT | Lead only so far: physics pointers scanned around `vehicle::BaseObject + 0x2C8/0x2D0` (`direct_wheel/src/rtti_offsets.cpp`) | Not used yet |
| [NativeDB](https://nativedb.red4ext.com/) (`assets/reddump/classes.json` and `globals.json`, game 2.5 RTTI dump) | Not stated (site; the wiki repo has no license) | Class, property and function names: `VehicleDef` blackboard entries, `vehicleDriveModelData` steering flats, `vehicleWheelRuntimePSData`, `VehicleWheelPressureEvent`. Global function signatures `GetPlayerObject;GameInstance` and `GetMountedVehicle;GameObject` | [NativeDB vehicle findings](nativedb.md), `cet/cyber-dryver/telemetry.lua`, `plugin/src/vehicle_input.rs` |
| [Authentic Shift](https://www.nexusmods.com/cyberpunk2077/mods/6823) (Nexus; installed CET mod) | Not checked (Nexus permissions apply) | Confirmed script calls by reading its installed Lua: `Game.GetMountedVehicle`, `vehicle:GetLinearVelocity()`, `GetWorldForward()`, blackboard `SpeedValue`/`RPMValue`/`GearValue`, and the `vehicle:GetRecord():GetID()` + `.vehEngineData` TweakDB pattern | [Task 5](../tasks/05-vehicle-telemetry.md), `cet/cyber-dryver/telemetry.lua` |
| [Manual Transmission](https://www.nexusmods.com/cyberpunk2077/mods/15562) (khaganmv; installed CET mod) | Not checked (Nexus permissions apply) | Grepped alongside Authentic Shift for confirmed vehicle API calls | Task 5 |
| [RED modding wiki](https://wiki.redmodding.org/cyberpunk-2077-modding) | Not checked | Vehicle record and drive-model background; CET install layout | Background |
| Gemini research write-up "Finding Cyberpunk 2077 Wheel Angles" (provided by the user, 2026-11-24) | n/a | Pointed to the Immersive Driving and Moza repos; its claims were checked against the source before use | Leads for task 4 |

# Tools and formats used to build the project (not shipped in the plugin)

| Project | License | Used for |
| --- | --- | --- |
| [Open Knowledge Format](https://github.com/open-knowledge-format/open-knowledge-format) spec | Apache-2.0 | Format of this wiki ([Wiki conventions](../wiki-conventions.md)) |
| [Kiso](https://github.com/oak-invest/kiso) (oak-invest) | Apache-2.0 | Builds the docs site (`scripts/okf_site.py`, jar pinned by SHA-256) |
| [Mermaid](https://github.com/mermaid-js/mermaid) | MIT | Diagram rendering in the docs site (pinned 11.4.1), only when a page has a diagram |
| `scripts/okf_site.py` | The user's own, from another repo | Docs site build script, adapted here |
| [LLVM / libclang](https://llvm.org/) | Apache-2.0 with LLVM exception | Build-time bindgen for red4ext-rs |

# The game

Cyberpunk 2077 © CD PROJEKT S.A. The plugin reads and hooks the game at runtime and ships no game files.
