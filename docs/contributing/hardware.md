---
type: Guide
title: Adding hardware support
description: Measuring a wheel and adding a WheelProfile or action bind.
tags: [hardware, contributing, profiles, directinput]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-05
---

# Measure the device (game closed)

1. Run `task probe -- --list` for hex `VID:PID`, FFB flag, DirectInput type (`0x16` driving, `0x18` first person), and matched profile. (Or check Windows Device Manager → Hardware Ids across all wheel modes.)
2. Run `task probe` to identify steering/pedal axes, pedal rest polarity (`+1` vs `-1`), button indices (shifter R/1st, paddles, handbrake, toggles), and **force sign** (hold right arrow; if wheel turns left, flip `force_sign`). `task probe:release` also checks force sign.
3. Unmeasured wheels can be driven immediately via **Custom wheel overrides** in [Settings](../using/settings.md); copy working values into the profile.

# Add a `WheelProfile`

1. Add `pub const <NAME>: WheelProfile` under `crates/core/src/profile/` (copy `G923` or use `..BASE`). Set `verified: true` only when measured on real hardware.
2. Register in `PROFILES` in `crates/core/src/profile/mod.rs` — put `Products::Only(&[...])` before vendor-wide `Products::Any`. Never use `Products::Any` when the VID is shared with non-wheels (e.g. Moza `346E`, STMicro/Simagic `0483`).
3. Add ID tests in `crates/core/src/profile/mod.rs`, update [Wheels and hardware](../using/wheels.md), and run `task check`.

# External devices & new actions

- **Separate pedals, handbrakes, shifters:** No code needed — bind directly in Mod Settings (`crates/plugin/src/input/devices.rs` opens bound devices non-exclusively by VID:PID).
- **New bindable action:** Add a `Bind` entry in `crates/plugin/src/settings/schema.rs` → run `task settings:reds` → resolve in `Mapping::resolve` & `Mapping::devices` (`crates/plugin/src/tick/mapping.rs`) → read via `Tick::held` / `Probe::actions` → update [Settings](../using/settings.md).
- **Community reports:** Use the [Wheel report](https://github.com/adam-huganir/dryverpunk/issues/new/choose) template with a `.drvp` recording moving every axis and button.
