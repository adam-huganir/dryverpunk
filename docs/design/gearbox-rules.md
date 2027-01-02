---
type: Requirements
title: Gearbox rules
description: Manual gearbox, PRND, clutch, stall, hold, and rev-match rules.
tags: [gearbox, clutch, stall, prnd, design]
status: draft
generated:
  by: claude-code/claude-opus-5-6
  at: 2026-12-21
---

Rules implemented in `crates/input/src/gearbox/` (`DrivetrainControl`, `PrndSelector`) and written to the game via `crates/plugin/src/game/gear_writer.rs` + `gear_hook.rs`.

# Gear selection & PRND

- **H-shifter:** Gate settles after 40 ms (neutral is immediate). Ignored on entering a car or enabling manual until moved. On cars with >6 gears (or >7 with `wheel.shifter_gears = 7`), gate 1 after top gear selects the extra gear (400 ms settle).
- **Paddles / sequential:** Step `R ↔ N ↔ 1..top` (ignored in menus). `1 → N` requires slow speed (<4 m/s) or clutch in; `N ↔ R` and `N → 1` require not rolling the opposite way (<1 m/s). Auto-downshifts if a gear would lug; over-revving downshifts are refused.
- **PRND (`PrndSelector`):** Steps `P ↔ R ↔ N ↔ D` (into P/R only <1 m/s). D/R creep with engine on, not force-braked, and brake and handbrake released (`gearbox.prnd_creep`, fading out by 1.5 m/s). While the wheel drives, `gear_hook` turns shifts into reverse in D, forward in R, and any gear in N/P into neutral, so brake never reverses; N/P take the engaged gear out at any speed. Without the wheel driving, the game shifts alone. P holds handbrake.

- **Autodrive (`Autodrive`):** Has the gears while it is on and until the game's braking at its destination ends. The throttle or brake past 0.1 or the handbrake, pressed since it started, switches it off or ends that braking; steering doesn't, since the rim lags far behind the tires in turns. Then PRND is in D (R when rolling back) and manual goes on from the game's gear. Delamain rides are left alone.
- **Parked:** With a wheel, a car that stands (<0.5 m/s) when the driver gets in starts in neutral (N with PRND) with the parking brake latched (`handbrake.park`). Where autodrive has stopped at its destination it is the same, but PRND goes to P instead.

# Gear refusals (first match wins)

| Cause | Condition | Cleared by |
| --- | --- | --- |
| `RollingForward` | R while moving forward >1 m/s | Slowing + clutch press or lever move |
| `OverRev` | Guard on: >1.25× top speed (downshift 0.97×); Guard off: >1.05× limiter speed (cap 1.5× top). Top gear never refused. | Clutch press or lever move |
| `NoClutch` | H-shifter without clutch (`clutch_to_shift` or `strict_clutch`) unless revs match within 5% (>3 m/s) or clutch was pressed within 400 ms. Plays grind buzz. | Clutch press, neutral, or paddle |

# Clutch & automatic assists

- **Pedal:** Pressed past `gearbox.clutch_bite` (0.08 release hysteresis). Slipping clutch (`gearbox.clutch_slip`) modulates torque across ±0.2 travel around bite in the engine tick hook.
- **Auto-clutch** (disabled for H-shifter by `strict_clutch`, always active for paddles): opens on hard braking off-throttle (>0.6 brake, releases <0.1), braking/handbrake below `max(4 m/s, stall_speed)`, or handbrake at any speed with throttle released.

# Stalling & engine state machine

- **Stall causes** (paddles exempt from speed/stopped/wrong-way stalls): `NoClutch` (strict only), `WrongWay` (>1 m/s opposite), `StoppedInGear` (strict: braking off-throttle under stall speed or blocked still 1 s), `Clutch` (slipping clutch choked engine), `Speed` (2nd+ under idle stall speed; 2nd pulls away with throttle above idle margin).
- **States:** `Running` → `Stalling` (savable via clutch/neutral/downshift for 1 s, or 0.5 s strict) → `Off` → `Cranking` (0.5 s) → `Running`.
- **Ignition & restart:** Hold start input (`controls.engine_start` or `vehicle.engine`) 0.7 s to switch off (`SwitchedOff`). Start input (clutch in or neutral) cranks; `gearbox.throttle_start` allows throttle restart after 1.5 s (not from `SwitchedOff`); push start engages on releasing clutch in a forward gear >4.47 m/s (10 mph) and above stall speed.

# Holding, pedals & rev matching

- **Hold:** Out of gear while braking/handbraking <0.3 m/s (releases >1 m/s), or stalled in gear with clutch out. `gearbox.hill_start` extends hold up to 2 s on ≥3% uphill until clutch bites. `handbrake.park` latches parking brake after 1 s held <0.5 m/s; its button or pulling away, also with a pad or the keyboard, releases it.
- **Pedals:** Throttle maps to decelerate in R; brake acts against travel direction (0 below 0.05 m/s in the gear's direction, and below 0.4 m/s against the gear so suspension rebound does not flip brake into throttle); throttle suppressed when it would brake; `input_hook` leaves the game's zeroed pedals alone while `PedalController` force-braking is active.
- **Rev matching (`gearbox.rev_match`, disabled on H-shifter by `strict_clutch` except engine-speed write & `ClutchPull`):** Throttle lift between clutchless H-shifter shifts (≤500 ms), blip & seat wait for paddles/clutchless/auto-clutch, post-shift throttle cut (`gearbox.rev_match_ms`, 150 ms), `ClutchPull` pulling slow engines up on engage, and optional `gearbox.free_rev`.
