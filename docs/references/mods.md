---
type: Reference
title: Mods
description: Cyberpunk 2077 mods to study, work alongside, or replace.
tags: [references, mods]
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
sources:
  - resource: https://github.com/dariulone/cyberpunk-vr-port
    title: CyberpunkVR Port
  - resource: https://www.nexusmods.com/cyberpunk2077/mods/15562
    title: Manual Transmission (khaganmv)
  - resource: https://www.nexusmods.com/cyberpunk2077/mods/28342
    title: Manual Transmission V10
  - resource: https://nexusmods.com/cyberpunk2077/mods/4886
    title: Joystick and gamepad config (jackhumbert)
  - resource: https://www.nexusmods.com/site/mods/2151
    title: Limitless Bridge
  - resource: https://www.nexusmods.com/cyberpunk2077/mods/6823
    title: Authentic Shift
  - resource: https://www.nexusmods.com/cyberpunk2077/mods/3016
    title: Cyber Vehicle Overhaul
  - resource: https://www.nexusmods.com/cyberpunk2077/mods/17209
    title: Slope Traction and Driving Friction Fix
  - resource: https://github.com/ArthurHub/Cyberpunk2077-Immersive-Driving
    title: Immersive Driving (ArthurHub)
  - resource: https://github.com/natpoh/cp2077-wheel-mod-moza
    title: Direct wheel / Moza support (natpoh)
  - resource: https://github.com/clevergrant/cp2077-wheel-mod
    title: Logitech G-series wheel mod (clevergrant)
---

# Mods

| Name | Why it matters |
| --- | --- |
| [CyberpunkVR Port](https://github.com/dariulone/cyberpunk-vr-port) | VR target; its RED4ext plugin and vehicle steering code are where [Phase 4](../design/overview.md#roadmap) hooks in. Works on game 2.50 (task 1); needs RED4ext, CET, redscript, ArchiveXL, TweakXL, Codeware 1.20+, Input Loader and others. Conflicts with other dxgi-proxy mods. See [task 1](../tasks/01-vr-port-baseline.md). |
| [Manual Transmission (khaganmv)](https://www.nexusmods.com/cyberpunk2077/mods/15562) | A small Lua gearbox built from TweakDB engine data (v1.1.7). Not used: Dryverpunk drives the transmission itself ([task 9](../tasks/09-manual-gearbox.md)) |
| [Manual Transmission V10](https://www.nexusmods.com/cyberpunk2077/mods/28342) | Lua plus a closed native plugin (`ManualClutch.dll`) with clutch, engine braking and stalling. Tried with Dryverpunk on 2026-11-25 and dropped: it reads pedals from the game's input actions, which direct mode bypasses, and its clutch key only works with "require clutch" on. Its approach of blocking the automatic (`Vehicle/BlockChangeGear`) is reused in task 9. Permissions require asking the author before modifying or reusing its files |
| [Joystick and gamepad config (jackhumbert)](https://nexusmods.com/cyberpunk2077/mods/4886) | Custom controller mapping in redscript by VID/PID |
| [Limitless Bridge](https://www.nexusmods.com/site/mods/2151) | The ViGEm rumble-to-FFB approach to beat; remove it once this plugin works |
| [Authentic Shift](https://www.nexusmods.com/cyberpunk2077/mods/6823) | Gear ratios and RPM curves; keep it installed for realism |
| [Cyber Vehicle Overhaul](https://www.nexusmods.com/cyberpunk2077/mods/3016) | Handling base; pick it or CYBERDRIVE, not both |
| [Slope Traction and Driving Friction Fix](https://www.nexusmods.com/cyberpunk2077/mods/17209) | Removes hidden traction assists that would make the FFB misleading |
| [Immersive Driving (ArthurHub)](https://github.com/ArthurHub/Cyberpunk2077-Immersive-Driving) | C++ RED4ext plugin, actively maintained (pushed 2026-11-18). It's the reference for **Option B**: it detours `vehicle::BaseObject::UpdateVehicleCameraInput` (address hash `501486464`; present in `bin/x64/cyberpunk2077_addresses.json` on this install) and rewrites the per-tick driving inputs there. Its documented `vehicle::BaseObject` offsets for game 2.50 (exe 3.0.88.46235, unchanged since 2.31): Accelerate `0x264`, Decelerate `0x268`, Handbrake `0x26C`, forward axis `0x270`, **TurnX `0x278`** (-1..1, right positive), LeanFB `0x27C`. Order per tick: the input update zeroes these and writes them from the input actions, then calls the hooked function, then the vehicle consumes them. See [task 4](../tasks/04-xinput-steering-linearity.md). |
| [Direct wheel / Moza support (natpoh)](https://github.com/natpoh/cp2077-wheel-mod-moza) | **An existing wheel and FFB mod that covers much of Phases 1–2**: a C++ RED4ext plugin with redscript and Mod Settings that uses the same hook and offsets as Option B, DirectInput FFB, and a Let There Be Flight bridge. Game 2.31; released on Nexus; v3.3.1, 2026-06-01. Its physics pointers (`+0x2C8`/`+0x2D0` on 2.31) are `+0x2D0`/`+0x2D8` on 2.50. See [Direct Wheel comparison](direct-wheel-comparison.md). |
| [Logitech G-series wheel mod (clevergrant)](https://github.com/clevergrant/cp2077-wheel-mod) | The upstream of the above, for Logitech [G923](../using/hardware/g923.md)/G920 through the Logitech Steering Wheel SDK, with rev LEDs and a music visualizer. Game 2.31, v2.31.0, 2026-04-25. MIT. See [Direct Wheel comparison](direct-wheel-comparison.md). |

# Other driving mods in the log

When the player gets into another car, the CET mod sends the plugin the names of the TweakDB records the car uses (vehicle, drive model, engine, drive helpers). A mod that adds its own records names them with its own prefix, so the log can say which mod changed the car, with values read from it:

`other mod: Authentic Shift on Vehicle.<car>: drive model AuthenticShiftShared.<...>_tuned, uphill assist 0.5`

- **Known mods:** Authentic Shift (`AuthenticShift.`, `AuthenticShiftShared.`). The list is `OTHER_MODS` in `crates/plugin/src/other_mods.rs`.
- **Uphill assist** is the car's `slopeCompensationFactor` at that moment, 0 with the setting `physics.uphill_assist` off, `none` without an uphill helper.
- **Not found:** mods that change the game's own records in place, such as General Vehicle Fixes, and records whose name CET can't look up.
