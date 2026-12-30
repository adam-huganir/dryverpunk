---
type: Task
title: "Task 8: Force feedback"
description: "Which standard sim force feedback effects can be built from Cyberpunk's vehicle state, and how should each be computed?"
tags: [task, ffb, phase-2]
status: draft
task_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-25
---

# Question

Which of the standard sim racing force feedback effects can Dryverpunk build from the vehicle state it can read, and how should each be computed? This is the [Phase 2](../design/overview.md#roadmap) work, starting from the sketch in [FFB model](../design/ffb/model.md), which the subtasks refine or replace.

# Pass

The Phase 2 check: the wheel self-centers with speed, goes light when the front tires slide, jolts on impact, and goes to zero force in menus, on pause and on alt-tab. Each subtask has its own pass check.

# Subtasks

| # | Effect | What it should feel like |
| --- | --- | --- |
| [08.1](08-ffb/08.1-aligning-torque.md) | Aligning torque and steering weight | The wheel gets heavier as cornering force builds, then goes light when the front tires pass peak grip (understeer). |
| [08.2](08-ffb/08.2-centering.md) | Centering and low-speed weight | The wheel returns to center when let go while rolling, and feels heavy when turning while parked or crawling, then lighter as the car starts to roll. |
| [08.3](08-ffb/08.3-damping-friction.md) | Damping, friction and inertia | The wheel has some resistance to quick movement, doesn't oscillate around center, and hides the G923's gear notchiness. |
| [08.4](08-ffb/08.4-soft-lock.md) | Soft lock | Turning past the point where the car's wheels are at full lock hits a firm wall, instead of the wheel spinning freely to the G923's 900° stop. |
| [08.5](08-ffb/08.5-road-suspension.md) | Road and suspension feel | Small bumps and road texture are felt in the rim; curbs rattle; going off-road feels rougher than asphalt. |
| [08.6](08-ffb/08.6-impacts.md) | Impacts and landings | Hitting something jerks the wheel in the direction of the hit; the wheel goes light in the air and thumps on landing. |
| [08.7](08-ffb/08.7-slip-effects.md) | Slip effects | A buzz in the rim when the driven wheels spin, when the brakes lock, or when the front tires scrub in hard understeer. |
| [08.8](08-ffb/08.8-engine-drivetrain.md) | Engine and drivetrain | A faint engine buzz that rises with RPM, and a short kick on each gear change. |
| [08.9](08-ffb/08.9-output-shaping.md) | Output shaping | Small forces are still felt, big ones don't clip into a flat wall, and nothing buzzes at center. |
| [08.10](08-ffb/08.10-safety-gate.md) | Safety gate | No force in menus, on pause, in photo mode, while loading, on alt-tab or as a passenger; force fades back in rather than snapping. |
| [08.12](08-ffb/08.12-tire-effects.md) | Effects from the wheels' own data | Braking, wheelspin, weight shifts, a flat tire and a wall felt through the wheel, each from that wheel's own speed, load or suspension. |
| [08.11](08-ffb/08.11-damage.md) | Damage feel | A damaged car feels rougher and shakier through the wheel, more so the worse the damage. |

Order: the safety gate (08.10) and output shaping (08.9) first, so every other effect is tested behind them. Then centering, damping and soft lock (08.2–08.4), which need no game data; then aligning torque (08.1), impacts (08.6) and slip (08.7); road feel (08.5) last, since it needs new data.

# Approach

1. **Prior work:** for each subtask, find how sims and wheel tools usually compute it and record it on the subtask page.
2. **Adapt** it to the data we have ([task 5](05-vehicle-telemetry.md), the export telemetry channels) and the [G923](../using/hardware/g923.md).
3. **Build and tune** in game, with the forces logged to the telemetry CSV.

# Constraints

- **Update rate:** the effects are computed each game frame (44–80 Hz, as low as 5 Hz in the background; [task 2](02-plugin-language.md)); since 2026-11-30 a device thread reads the wheel and shapes and sends the force at 500 Hz ([Update rate](../design/ffb/model.md#update-rate)). Sims usually update FFB at several hundred Hz or more. Effects that need a high rate (damping, vibrations) may be better as DirectInput effects that run on the device.
- **Device:** today the plugin owns one constant-force effect (`crates/core/src/directinput/wheel.rs`). DirectInput also offers spring, damper, friction, inertia and periodic effects ([G923](../using/hardware/g923.md)).
- **Data:** there's no tire, suspension or per-wheel data yet ([task 5](05-vehicle-telemetry.md)); forces come from body motion and estimates.
- **Safety:** every effect goes through the [safety rules](../design/ffb/safety.md).

# Result

In progress (2026-11-25). Built in `crates/core/src/ffb/` and `crates/core/src/directinput/wheel.rs`; per effect:

| # | State |
| --- | --- |
| 08.1 Aligning torque | Pass for version 3. Now [version 4](08-ffb/08.1-aligning-torque.md#version-4-grip-from-the-tires) (2026-12-05, reworked 2026-12-07): lateral acceleration times a grip window on the front tires' own slip angle; lightens at each car's limit. Version 4 not yet checked in game |
| 08.2 Centering | Pass: device spring by speed, handing over to aligning torque at speed |
| 08.3 Damping and friction | Pass: device damper and friction by speed; no inertia effect |
| 08.4 Soft lock | Partial: the wall works but can be overpowered at the G923's strength |
| 08.5 Road and suspension | Partial: bumps as a thump and a texture by surface material; as reworked on 2026-12-17 not yet checked in game |
| 08.6 Impacts | Pass: jolts toward the hit side, thumps, landings |
| 08.7 Slip effects | Partial: understeer buzz, rear-slide rumble and wheelspin; brake buzz and lock-up come from the wheels' own data ([08.12](08-ffb/08.12-tire-effects.md)) |
| 08.8 Engine and drivetrain | Built (engine buzz, on by default; shift kick; rev limiter shudder); not yet checked in game |
| 08.9 Output shaping | Built and in use; not judged on its own |
| 08.10 Safety gate | Pass |
| 08.11 Damage feel | Not started (todo) |
| 08.12 Effects from the wheels' own data | Built (unit tested); not yet checked in game |

Strengths and frequencies are first values, to tune with the Phase 1 config.

## Per-car steering weight

2026-11-30. Heavier cars steer heavier: the aligning torque, the centering spring, the damper and the friction are multiplied by $`(m / 1500\,\text{kg})^{p}`$, limited to 0.7–1.4, where $`m`$ is the car's total mass read from memory (`Chassis::mass`, [memory layout](../internals/memory-layout.md#rigid-body)) and $`p`$ the setting `ffb.mass_weight` (default 0.5; 0 turns it off). At 0.5 the cars measured in [task 10](10-wheel-physics.md) come out at 0.80 (960 kg), 1.08 (1,750 kg) and 1.13 (1,930 kg). Vibrations, impacts and the soft lock aren't scaled, and motorcycles stay at 1. Without chassis data the factor is 1. `ffb::mass_weight`, unit tested; not yet felt in game.

**Motorcycles** (2026-11-28): the model is built for cars. On a bike (`vehicleBikeBaseObject`, checked when the plugin looks up the player's vehicle each tick) aligning torque and the front grip buzz are off whatever the settings (`ffb::Category::BIKE_OFF`): on the Arch the aligning torque sat at its cap on 13% of ticks and the buzz fired on 267 moving ticks (`telemetry-20261127-164155.csv`). Everything else plays as on a car, on the bike's one front wheel ([Memory layout](../internals/memory-layout.md#motorcycles)). A bike model of its own (lean from `BikeTilt`) is a later option. In game (G29, 2026-12-06, a modded Arch): "dead apart from the road". Since then the wheel effects of [08.12](08-ffb/08.12-tire-effects.md) read a bike too (brake buzz, lock-up, wheelspin, load, heave, road thump; not the flat tire, the wall grind or torque steer, which need a left and a right), and the centering spring isn't handed over at speed: it keeps its 0.35 from 8 m/s, grows to 0.5 at 30 m/s, follows the front tire's load and drops to 30% with the front wheel in the air (`base::bike_spring`). Unit tested; not yet checked in game.
