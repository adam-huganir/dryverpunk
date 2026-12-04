---
type: Reference
diataxis: reference
title: Tools and SDKs
description: Plugin loaders, SDKs, bindings and integration targets used by the project.
tags: [references, sdk, tools]
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Tools and SDKs

- [RED4ext](https://github.com/WopsS/RED4ext) and [RED4ext.SDK](https://github.com/WopsS/RED4ext.SDK): native plugin loader and C++ SDK
- [red4ext-rs](https://github.com/jac3km4/red4ext-rs): Rust bindings the plugin is built on ([task 2](../tasks/02-plugin-language.md))
- [red4ext-rs-bindings](https://github.com/jac3km4/red4ext-rs-bindings): generated Rust types for every RTTI class and enum (fields only, no methods); used for the vehicle and bike class checks (`game/player_vehicle.rs`). Engine-internal fields (the [memory layout](../internals/memory-layout.md)) are padding there
- [RED modding wiki](https://wiki.redmodding.org/cyberpunk-2077-modding): game types, tweak database, input files
- [SDL3 haptic API](https://wiki.libsdl.org/SDL3/CategoryHaptic): cross-device FFB effects; considered, but [task 3](../tasks/03-device-ffb-in-game.md) chose raw DirectInput8
- [SimHub external sim integration](https://manual.simhubdash.com/external-sim-integration): [Phase 6](../design/overview.md#roadmap) target
- [TF4ALL](https://www.gtplanet.net/forum/downloads/trueforce-for-all-tf4all-g923-update.7614/): evidence that [G923](../using/hardware/g923.md) Trueforce can be driven without Logitech's partner SDK
- [Open Knowledge Format](https://github.com/open-knowledge-format/open-knowledge-format): the format this wiki follows ([Wiki conventions](../contributing/wiki-conventions.md))
