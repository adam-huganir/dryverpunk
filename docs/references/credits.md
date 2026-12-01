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
| [red4ext-rs-bindings](https://github.com/jac3km4/red4ext-rs-bindings) (jac3km4) | MIT | Generated RTTI types; used for the `GameObject` and `VehicleObject` handle types, and `BikeObject` (`vehicleBikeBaseObject`) for the motorcycle check | `plugin/` (git dependency, pinned to commit `2150067`, the patch 2.5 update) |
| [RED4ext.SDK](https://github.com/wopss/RED4ext.SDK) (WopsS) | MIT | C++ SDK that red4ext-rs builds and binds | Via red4ext-rs (submodule) |
| [windows-rs](https://github.com/microsoft/windows-rs) (Microsoft) | MIT or Apache-2.0 (dual; the repo reports Apache-2.0) | DirectInput8, Win32 windows and keyboard, module lookup | `src/wheel.rs`, `plugin/src/*.rs`, `examples/ffb_probe.rs` |
| [winresource](https://github.com/BenjaminRi/winresource) (BenjaminRi) | MIT | Build time only: compiles the Windows version resource (file properties) into the DLL; none of its code ships | `plugin/build.rs` (build dependency `0.1.34`) |
| Other crates | Various | Transitive dependencies | Generate the full list with `cargo tree` / `cargo about` before release |

# Runtime dependencies (installed by the user, not shipped)

| Project | License | Relationship |
| --- | --- | --- |
| [RED4ext](https://github.com/wopss/RED4ext) (WopsS) | MIT | Loads the plugin; provides hooking and the address library |
| [Cyber Engine Tweaks](https://github.com/maximegmd/CyberEngineTweaks) | GPL-3.0 | Runs our Lua mod (`cet/dryverpunk/`). The mod calls CET's API; no CET code is copied. |
| [TweakXL](https://github.com/psiberx/cp2077-tweak-xl) (psiberx) | MIT | Used on 2026-11-25 only, for task 4's drive-model tests (`.yaml` at game start). Not a dependency now: `cet/dryverpunk/startup_tweaks.lua` sets the flats instead. |
| [Codeware](https://github.com/psiberx/cp2077-codeware) (psiberx) | MIT | `Reflection` API used by the telemetry explorer's blackboard listing and class dump; the HUD layer (`GetInkSystem`, `inkWidget.Reparent`) for the HUD widgets, following its wiki's User Interface section ([task 11](../tasks/11-hud-widgets.md)) |
| [Mod Settings](https://github.com/jackhumbert/mod_settings) (jackhumbert) | MIT | The game-menu settings page: our generated `redscript/dryverpunk/settings.reds` declares its fields with Mod Settings' `@runtimeProperty("ModSettings.*")` annotations and calls its listener API (`RegisterListenerToClass`, `RegisterListenerToModifications`), following its readme and the annotations other installed mods use. Required for the settings; v0.2.32 checked |
| [redscript](https://github.com/jac3km4/redscript) (jac3km4) | MIT | Compiles our HUD script (`redscript/`) at game start; `task reds` runs its `scc` on a scratch copy |
| [CyberpunkVR Port](https://github.com/dariulone/cyberpunk-vr-port) (dariulone) | MIT | VR target (Phase 4); not integrated yet |

# Facts, data and techniques we learned from (no code copied)

| Source | License | What we took | Where it's used |
| --- | --- | --- | --- |
| [Immersive Driving](https://github.com/ArthurHub/Cyberpunk2077-Immersive-Driving) (ArthurHub) | **GPL-3.0** | The hook target `vehicle::BaseObject::UpdateVehicleCameraInput` (address hash `501486464`), the driving-input offsets on `vehicle::BaseObject` for game 2.5 (Accelerate `0x264`, Decelerate `0x268`, Handbrake `0x26C`, forward axis `0x270`, TurnX `0x278`, LeanFB `0x27C`), and the per-tick order (inputs written → hook → consumed). Read 2026-11-24 from `src/plugin/VehicleHook.cpp` and `src/plugin/DrivingRuntime.cpp`. | `plugin/src/vehicle_input.rs` (Option B, [task 4](../tasks/04-xinput-steering-linearity.md)) |
| [Direct wheel / Moza support](https://github.com/natpoh/cp2077-wheel-mod-moza) (natpoh, © 2026 Grant Perdue) | MIT | Lead only so far: physics pointers scanned around `vehicle::BaseObject + 0x2C8/0x2D0` (`direct_wheel/src/rtti_offsets.cpp`) | Not used yet |
| [NativeDB](https://nativedb.red4ext.com/) (`assets/reddump/classes.json` and `globals.json`, game 2.5 RTTI dump) | Not stated (site; the wiki repo has no license) | Class, property and function names: `VehicleDef` blackboard entries, `vehicleDriveModelData` steering flats, `vehicleWheelRuntimePSData`, `VehicleWheelPressureEvent`. Global function signatures `GetPlayerObject;GameInstance` and `GetMountedVehicle;GameObject`. System classes and methods `gameIPhotoModeSystem`/`gamePhotoModeSystem.IsPhotoModeActive` and `gameITimeSystem`/`gameTimeSystem.IsPausedState` and `GetActiveTimeDilation`, vehicle methods `GetCurrentSpeed;` (script, signature-suffixed name), `GetLinearVelocity` and `GetWorldForward` (aligning torque), and the `UI_SystemDef.IsInMenu` blackboard entry (FFB gate) | [NativeDB vehicle findings](nativedb.md), `cet/dryverpunk/telemetry.lua`, `plugin/src/vehicle_input.rs`. Since 2026-11-30 `classes.json` and `enums.json` are also rendered into [Vehicle API](vehicle-api.md) and [Vehicle TweakDB records](vehicle-tweakdb.md) by `scripts/nativedb_ref.py` |
| [cp2077-nativedb](https://github.com/rayshader/cp2077-nativedb) (rayshader), NativeDB's source | MIT | The meaning of the dump's short keys, type codes and flag bits (`src/shared/red-ast/*.ts`), re-implemented in Python; no code copied | `scripts/nativedb_ref.py` |
| [Authentic Shift](https://www.nexusmods.com/cyberpunk2077/mods/6823) (Nexus; installed CET mod) | Not checked (Nexus permissions apply) | Confirmed script calls by reading its installed Lua: `Game.GetMountedVehicle`, `vehicle:GetLinearVelocity()`, `GetWorldForward()`, blackboard `SpeedValue`/`RPMValue`/`GearValue`, and the `vehicle:GetRecord():GetID()` + `.vehEngineData` TweakDB pattern | [Task 5](../tasks/05-vehicle-telemetry.md), `cet/dryverpunk/telemetry.lua` |
| [Manual Transmission](https://www.nexusmods.com/cyberpunk2077/mods/15562) (khaganmv; installed CET mod) | Not checked (Nexus permissions apply) | Grepped alongside Authentic Shift for confirmed vehicle API calls | Task 5 |
| [RED modding wiki](https://wiki.redmodding.org/cyberpunk-2077-modding) | Not checked | Vehicle record and drive-model background; CET install layout | Background |
| [OpenFFBoard](https://github.com/Ultrawipf/OpenFFBoard) (Yannick Richter) | MIT (firmware; third-party files carry their own headers) | How a wheel firmware computes the endstop (soft lock), idle spring, damper, friction and inertia, their filtering, and how it evaluates DirectInput condition effects. Read 2026-11-25 from `Firmware/FFBoard/Src/Axis.cpp` and `EffectsCalculator.cpp`; no code copied. | [Task 8](../tasks/08-ffb.md) subtasks 08.2–08.4; the endstop pattern (linear wall to full force about 10° past the edge, added after the scaled effects, one clip at the end) is used in `plugin/src/ffb.rs` |
| [irFFB](https://github.com/nlp80/irFFB) (nlp80) | **No license** (all rights reserved), so only its wiki was read, never its code | FFB modes, upsampling of 60 Hz telemetry (linear interpolation, FIR), damping and "reduce force when parked" as described in the wiki | Task 8 subtasks 08.1–08.3 |
| Wikipedia: [Self-aligning torque](https://en.wikipedia.org/wiki/Self_aligning_torque), [Pneumatic trail](https://en.wikipedia.org/wiki/Pneumatic_trail), [Slip angle](https://en.wikipedia.org/wiki/Slip_angle), [Hans B. Pacejka](https://en.wikipedia.org/wiki/Hans_B._Pacejka), [Relaxation length](https://en.wikipedia.org/wiki/Relaxation_length) | CC BY-SA 4.0 (text; we use facts and formulas only) | Aligning torque = lateral force × trail, trail falling with slip, the Magic Formula form, slip angle definition, relaxation length values | Task 8 subtask 08.1 |
| Microsoft DirectInput docs ([`DICONDITION`](https://learn.microsoft.com/en-us/previous-versions/windows/desktop/ee416601(v=vs.85))) | Microsoft docs terms | Condition effect fields, ranges and formula (spring, damper, inertia) | Task 8 subtasks 08.2–08.4; spring, damper and friction effects in `src/wheel.rs`; `DIPERIODIC` sine effect for slip vibration |
| [BeamNG steering wheel setup](https://documentation.beamng.com/support/hardware/steering_wheel_setup) docs | Not checked (docs site) | "Reduce strength at low speeds" against parked oscillation; smoothing | Task 8 subtask 08.2 |
| [Logitech-G923-RPM-LED-controller](https://github.com/grzesiug/Logitech-G923-RPM-LED-controller) (grzesiug) | MIT (README; no LICENSE file in the repo) | The G923 (Xbox) rev-light byte layout: collections `0xFF43`/`0x0602` and `0x0604`, report `0x11`, device `0xFF`, getFeature(0x807A), the fn2 + fn6 `00 01 00 0A 00 LL` level pair, fn3 effect 2. Our code is written from those facts, not copied | `src/leds.rs`, [G923 rev lights](../hardware/g923.md#rev-lights) |
| [logitech-trueforce-linux-driver](https://github.com/mescon/logitech-trueforce-linux-driver) wiki (mescon) | **GPL-2.0** (driver; facts only, no code read into ours) | That the G923 Xbox's rev strip is feature 0x807A (index 0x12 on their unit), that fn2 reports the effect shown and 0 refuses levels until fn3 effect 2 starts the display, and that an unrefreshed level eventually reverts | `src/leds.rs`, [G923 rev lights](../hardware/g923.md#rev-lights) |
| [forza-wheel-leds](https://github.com/guivdh/forza-wheel-leds) (guivdh) | MIT | The G29/G920 LED command `F8 12 <mask>`, noted for the PlayStation G923; not implemented | [G923 rev lights](../hardware/g923.md#rev-lights) |
| LMUFFB / FFB-HUB | Proprietary freeware (closed source since 2026-04-11; forbids derivative works) | Nothing used; deliberately excluded | — |
| Gemini research write-up "Finding Cyberpunk 2077 Wheel Angles" (provided by the user, 2026-11-24) | n/a | Pointed to the Immersive Driving and Moza repos; its claims were checked against the source before use | Leads for task 4 |

# Tools and formats used to build the project (not shipped in the plugin)

| Project | License | Used for |
| --- | --- | --- |
| [Open Knowledge Format](https://github.com/open-knowledge-format/open-knowledge-format) spec | Apache-2.0 | Format of this wiki ([Wiki conventions](../wiki-conventions.md)) |
| [documentation-audit](https://github.com/2389-research/documentation-audit) (2389 Research) | MIT | The method of the [2026-11-30 docs audit](../audits/2026-11-30-docs-audit.md): claim types, two passes with pattern expansion, the report layout. Its rules that conflict with OKF were dropped; no code used |
| [Kiso](https://github.com/oak-invest/kiso) (oak-invest) | Apache-2.0 | Builds the docs site (`scripts/okf_site.py`, jar pinned by SHA-256) |
| [Mermaid](https://github.com/mermaid-js/mermaid) | MIT | Diagram rendering in the docs site (pinned 11.4.1), only when a page has a diagram |
| [Gäfvert & Svendenius 2003](https://lup.lub.lu.se/search/files/4729887/8627779.pdf), *Construction of Novel Semi-Empirical Tire Models for Combined Braking and Cornering* (Lund, TFRT-7606), section 2 | Copyrighted (Lund University; authors keep the rights) | Brush-model formulas, as facts: lateral force, pneumatic trail and aligning torque at pure and combined slip; no text copied | [Task 08.1](../tasks/08-ffb/08.1-aligning-torque.md#brush-model) |
| [Bhardwaj et al. 2020](https://arxiv.org/pdf/2006.16319), *Estimation and Decomposition of Rack Force for Driving on Uneven Roads* (arXiv 2006.16319), section 3.2 | arXiv preprint (authors' rights) | Brush-model lateral force and pneumatic trail in compact form, $`M_z = -(t_p + t_m) F_y`$, rack force from aligning moment; as facts | [Task 08.1](../tasks/08-ffb/08.1-aligning-torque.md#brush-model) |
| [Manual Transmission V10](https://www.nexusmods.com/cyberpunk2077/mods/28342) (Nexus 28342) | No license file; Nexus permissions: ask before modifying or using its assets | Its Lua read with the user's permission, facts only, no code copied: it blocks the automatic with the game option `Vehicle/BlockChangeGear`, reads pedals from the `Accelerate`/`Decelerate` input actions, and its clutch key needs "require clutch". Its native plugin wasn't examined | [Task 9](../tasks/09-manual-gearbox.md), [log 2026-11-25](../log.md) |
| [Let There Be Flight](https://github.com/jackhumbert/let_there_be_flight) and its [RED4ext SDK fork](https://github.com/jackhumbert/RED4ext.SDK) (jackhumbert) | MIT | Surveyed for vehicle internals: `vehicle::BaseObject`'s unmapped ranges, where the memory scan looks first. Offsets used (commit `21efd42`): `physics` `+0x2D0`, `physicsData` `+0x2D8`, `WheeledPhysics` `maxWheelTurnDeg` `+0xC10` and wheel runtime data `+0x5E0` (`0x188` each, field offsets from `physicsVehiclePhysicsInsert2`), `PhysicsData` velocity, back-pointer and masses. No code copied | [Memory scan](../memory-scan.md), [task 10](../tasks/10-wheel-physics.md), `plugin/src/wheel_phys.rs` |
| [Kineticle](https://github.com/m1nsook/CP2077/tree/main/Kineticle) (m1nsook) | MIT | Read for its vehicle physics access on game 2.5: which SDK fork commit matches 2.5, and its confirmation of `PhysicsData`'s back-pointer and mass fields. No code copied | [Task 10](../tasks/10-wheel-physics.md) |
| SimHub ShakeIt ([wiki](https://github.com/SHWotever/SimHub/wiki/ShakeIt-V3-Effects-configuration), [wheel slip forum thread](https://www.simhubdash.com/community-2/simhub-support/wheel-slip-shakeit-settings/)) | Wiki and forum posts | Slip effects use a threshold and pedal gating; facts only | [Task 08.7](../tasks/08-ffb/08.7-slip-effects.md) |
| SimHub community forum ([impacts](https://simhubdash.com/community-2/simhub-support/how2-sim-collisions-and-impacts-better), [collision profile](https://simhubdash.com/community-2/simhub/collision-based-bass-shaker-profile-for-iracing)) | Forum posts | How add-on tools approximate impact effects (acceleration spikes, filtering); facts only | [Task 08.6](../tasks/08-ffb/08.6-impacts.md) |
| [Moza: how wheelbase force feedback is tuned](https://mozaracing.com/blogs/blog/how-wheelbase-force-feedback-is-tuned-kerbs-road-feel-and-steering-weight), Fanatec FullForce pages, Automobilista 2 and iRacing forum threads | Vendor pages and forum posts | How sims treat road texture and curbs (a separate vibration layer, 25–30 Hz, per-surface scales); facts only, no formula or code | [Task 08.5](../tasks/08-ffb/08.5-road-suspension.md) |
| [KaTeX](https://github.com/KaTeX/KaTeX) | MIT | Math rendering in the docs site (pinned 0.16.11), only when a page has math |
| `scripts/okf_site.py` | The user's own, from another repo | Docs site build script, adapted here |
| [LLVM / libclang](https://llvm.org/) | Apache-2.0 with LLVM exception | Build-time bindgen for red4ext-rs |

# The game

Cyberpunk 2077 © CD PROJEKT S.A. The plugin reads and hooks the game at runtime and ships no game files.
