---
type: Task
title: "Task 8: Force feedback"
description: "Per-effect FFB status, mass weighting, bikes, and open damage work."
tags: [task, ffb, phase-2]
status: draft
task_result: partial
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-25
---

Tracks implementation status of each FFB effect defined in [FFB model](../design/ffb/model.md) and [Safety rules](../design/ffb/safety.md). Game frames compute forces (44–80 Hz); the device thread shapes and sends at 250–1000 Hz (`ffb.device_rate`).

# Effects status

| # | Effect | Status | Notes |
| --- | --- | --- | --- |
| 08.1 | Aligning torque | Pass (v4 unverified) | Lateral accel × grip window on front tire slip angle (12°–22°); lightens past peak grip. |
| 08.2 | Centering & low-speed weight | Pass | Device spring by speed, handing off to aligning torque and high-speed centering + damper. |
| 08.3 | Damping & friction | Pass | Speed-scaled DirectInput damper and friction; no inertia effect. |
| 08.4 | Soft lock | Partial | Linear wall + damper past lock (`shaper.rs`); G923 torque limit can be overpowered. |
| 08.5 | Road & suspension | Partial | Bump thump from damper force and suspension speed; texture by surface material, its pitch rising with speed (tuning open). |
| 08.6 | Impacts & landings | Pass | Directional jolts from velocity jumps, airborne lightening, landing thumps. |
| 08.7 | Slip effects | Partial | Front understeer buzz, rear-slide rumble, wheelspin, brake buzz and lock-up pulse from the wheels' own speed. |
| 08.8 | Engine & drivetrain | Built (unverified) | RPM engine buzz, shift kick, rev-limiter shudder. |
| 08.9 | Output shaping | Built | Master gain, minimum force ramp, clipping, smoothing. |
| 08.10 | Safety gate | Pass | Zero force outside active driving, fade-in, watchdog, Pause kill switch. |
| 08.11 | Damage feel | Open | Flat tire wobble and pull via native `isFlat`; health/damage wobble not yet built. |

# Special cases

- **Per-car mass weight:** Aligning torque, centering spring, damper, and friction scale by $`(m / 1500\,\text{kg})^{p}`$ clamped to 0.7–1.4 (`ffb.mass_weight`, default 0.5). Vibrations, impacts, soft lock, and bikes are unscaled.
- **Motorcycles:** Aligning torque and front grip buzz are disabled (`BIKE_OFF`); remaining effects use the single front wheel.
- **Open (08.11 damage):** Candidate signals are `StatPoolsSystem` Health %, `VehicleComponent.damageLevel`, `vehiclePersistentDataPS.destruction.gridValues`, and native 4-wheel `isFlat` bitmask (`WheelRuntime + 0x158`).
