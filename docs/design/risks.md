---
type: Risk Register
title: Risks
description: Known project risks, their effects and mitigations.
tags: [risks]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Top risk

The game's own steering filter was the biggest risk, and [task 4](../tasks/04-xinput-steering-linearity.md) got around it (2026-11-25). The biggest open risk is now the game version: Option B writes raw field offsets, and a patch can move them. The plugin knows each game build by its exe version, keeps what differs between builds in one table and leaves the car alone on an exe it doesn't know ([Game builds](../internals/memory-layout.md#game-builds)). The offsets still have to be checked again for each patch.

# Register

| Risk | Effect | Mitigation |
| --- | --- | --- |
| Game smooths or limits stick steering | Vague, laggy wheel | Done ([task 4](../tasks/04-xinput-steering-linearity.md)): Option B writes the vehicle's inputs directly, and `startup_tweaks.lua` removes the drive model's smoothing and speed limit for every car at CET startup. |
| Game patch moves offsets | Plugin breaks, or closes the game at load (RED4ext terminates on a missing address hash) | Known builds only (2.50, 2.51): on any other exe the hook isn't installed and no car memory is touched. Option B depends on raw `vehicle::BaseObject` offsets (`0x264`–`0x278`) and a sanity check that can't catch every move; keep every offset in `game/offsets/`. Prefer RTTI lookups where they exist. |
| Tire data unreadable (a game patch moves the wheel layout, or a read is rejected) | The steering keeps its full weight and never goes light at the limit; no front buzz | Accepted. The front tires' slip angle is read from the wheel data and sets the weight ([task 08.1, version 4](../tasks/08-ffb/08.1-aligning-torque.md#version-4-grip-from-the-tires)); without it the lateral force is still felt, at full weight. The fixed-limit estimate from body motion (version 3) was removed so there is one path. |
| VR Port is experimental and changes often | Exported symbol or shared-memory ABI changes | Tier 1 compatibility lives 100% in Dryverpunk with no VR Port patch, resolving `CyberpunkVR_StereoModuleLoaded`, `CyberpunkVR_WheelRoadCurve` and frozen `CyberpunkVR_Hands_Shared` slots lazily and degrading cleanly if absent ([VR compatibility](../using/vr-compatibility.md)). |
| Two mods hooking the same input path | Double or fighting input | Our plugin is the only XInput or steering hook; remove Limitless Bridge, x360ce and similar tools ([Mods](../references/mods.md)) |
| FFB stuck on after a crash | Wheel pulls hard with no game | Watchdog, plus releasing effects on exit; G HUB resets the device on reconnect ([Safety rules](ffb/safety.md)) |
| Writing game memory found by scanning (gearbox, memory-scan poke) | A wrong offset or value crashes the game (target gear −1 while moving did) | The gearbox reads both fields back and writes only if they hold gear values; offsets are for the known game builds only; the poke is a testing tool with a warning ([Memory scan](../internals/memory-scan.md), [task 9](../tasks/09-manual-gearbox.md)). |
| Manual gearbox blocks the game's automatic | A hook on `Transmission::ChangeGear` (hash `2988707990`) could break on a future patch | Installed only on known game builds (2.50, 2.51, verified in both address libraries). Scoped strictly to the player's driven vehicle (`PLAYER_TRANSMISSION`), so NPC cars and passenger scenes are unaffected and crashes leave no persistent game option behind (replaced global `Vehicle/BlockChangeGear` on 2026-12-15). |
| Device enumeration order changes | Wrong device or axis | Match the [G923](../using/hardware/g923.md) by VID and PID, not by index |
| Direct writes bypass the game's input contexts | Pedals move the car in scenes with locked driving or autodrive | Gated on window focus only. Scene and autodrive gating is a [Phase 1](overview.md#roadmap) item ([task 4](../tasks/04-xinput-steering-linearity.md)). |
| Steering pass-through applies to every car | Some cars may handle badly without the game's smoothing | Checked on three cars so far (2026-11-25). Per-car values are possible, since `startup_tweaks.lua` computes them from each original. |
