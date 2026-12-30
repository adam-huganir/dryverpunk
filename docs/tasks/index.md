# Tasks

Research and build tasks. Historical details live in [log.md](../log.md); living specs live under [design/](../design/index.md), [internals/](../internals/index.md), and [using/](../using/index.md).

# Summary

| # | Task | Result | Outcome / key finding |
| --- | --- | --- | --- |
| 1 | VR Port baseline | Pass | CyberpunkVR Port runs on game 2.50 ([VR compatibility](../using/vr-compatibility.md)). |
| 2 | Plugin language | Decided | Rust (`red4ext-rs`), loads and ticks cleanly. |
| 3 | Device & FFB in game | Pass | DirectInput8 exclusive/background on the game window drives FFB directly. |
| 4 | Steering linearity | Pass | XInput is smoothed/speed-limited; plugin detours `UpdateVehicleCameraInput` (`501486464`) to write inputs directly, and `startup_tweaks.lua` disables drive-model smoothing/alternative turn update. |
| 5 | Vehicle telemetry | Pass | Core vehicle state read from native memory ([Memory layout](../internals/memory-layout.md)); CET supplies TweakDB/debug helpers. |
| 6 | Rumble source | Pending | Game XInput rumble levels logged, not yet mapped to events. |
| 7 | In-game wheel lock-to-lock | Pass | Measured via VR Port: ±65° (130°) vanilla, ±162.5° (325°) with VR Port archive. |
| 8 | [Force feedback](08-ffb.md) | Partial | Core effects pass; soft lock/road/slip partial; damage (08.11) open. See [FFB model](../design/ffb/model.md). |
| 9 | Manual gearbox | Pass | H-shifter, paddles, PRND, real stall, and slipping clutch via native transmission memory. See [Gearbox rules](../design/gearbox-rules.md). |
| 10 | Wheel physics from memory | Pass | Per-wheel angle, load, damper force, slip, surface, and flat flags read from `WheeledPhysics` ([Memory layout](../internals/memory-layout.md)). |
| 11 | HUD widgets | Partial | Redscript/Codeware bottom-right stack (wheel, indicators, gear/state, tach, pedals, FFB cue) + VR 3D dash mount (`vr.hud_dash`). Avoid `inkMask` (crashes job dispatcher); VR dash mounts remain to be tuned for remaining vanilla/PL cars. |
| 12 | Device binds | Pass | Press-to-bind any DirectInput axis/button/hat across devices (pedals, shifters, handbrakes, button boxes). |
| 13 | Bindable actions | Pass | Game pad actions (`pad.*`), plugin toggles (`controls.*`), and vehicle script actions (`vehicle.*`) are all bindable. |
| 14 | Car controls | Partial | Self-cancelling blinkers, flash, doors, windows, hood/trunk, spoiler, crystal dome, police lights/siren (`vehicle_actions.reds`). Never call `GetVehicleRecord`/`GetSeats` from `DryverpunkVehicle_Act` (native crash); crystal dome/siren/EVS coexistence need in-game checks. |
| 15 | Bind gestures | Pass | Tap, hold, double-tap, and modifier layer on any bind; radio volume and Crystal Coat actions added. |
| 16 | [Restyle and split for 1.0](16-core-rewrite.md) | Pending | Modular crate split and style rewrite in progress; new gearbox merged, FFB/clutch/plugin next. |

# Active task pages

- [Task 8: Force feedback](08-ffb.md) - Per-effect FFB status, mass weighting, bikes, and open damage work.
- [Task 16: Restyle and split for 1.0](16-core-rewrite.md) - Scope, priorities, design decisions, and progress for the 1.0 rewrite.
