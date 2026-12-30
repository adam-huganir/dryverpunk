---
type: Requirements
title: Gearbox rules
description: Every rule in the manual gearbox and PRND as it works now, with its state, numbers and settings, as the reference for the 1.0 redesign.
tags: [gearbox, clutch, stall, prnd, design]
status: draft
generated:
  by: claude-code/claude-opus-5-6
  at: 2026-12-21
---

# Gearbox rules

What the old gearbox (`crates/core/src/gearbox.rs`, deleted on 2026-12-29, last in commit `17b4535`) did, for the owner's redesign, which replaced it on 2026-12-28 ([Task 16](../tasks/16-core-rewrite.md)). It lists behavior, not a design. The background is on [Task 9](../tasks/09-manual-gearbox.md).

**Kind** says what a number is: *feel* (chosen, so a config field in the new style), *game* (works around or measures the game, so a const) or *safety* (keeps the car from doing something absurd).

# Order each tick

1. **Read the shifter.** `tick/mod.rs` settles the lever, applies the rules under [Picking a gear](#picking-a-gear), and gets one gear.
2. **Refuse it or not.** The rules under [Refusing a gear](#refusing-a-gear).
3. **Decide.** `decide()` applies the automatic clutch, finds a stall cause and works out the hold. It returns the target and engaged gears.
4. **Write.** `game/transmission.rs` writes both gears, then updates `Engine`, then does the rev matching.

`Engine` therefore learns of a stall after `decide()`, and its state counts from the next tick.

# Picking a gear

| Rule | Type | State | Numbers |
| --- | --- | --- | --- |
| A lever gear counts after it has held; neutral counts at once | `Lever` | Raw gear and since when, held gear | 40 ms (feel) |
| In a new car, or when switched on, the lever is ignored until it moves | `LeverStart` | Resting gear, moved | |
| Paddles step R, N, 1, up to the top gear, once per press | `Sequential` | Gear, paddles held, last lever gear, set by the lever, clutch in | |
| Down from 1st to N only when slow, or with the clutch in | `next_down` | | 4 m/s (feel) |
| N to 1st not while rolling backward, N to R not while rolling forward | `next_up`, `next_down` | | 1 m/s (safety) |
| A paddle gear that would lug steps down until it pulls | `Sequential::fit` | | Stall speeds |
| A paddle downshift that would over-rev waits | `downshift_waits` | | See [Refusing a gear](#refusing-a-gear) |
| Paddles held while a menu is open don't shift | `Sequential::hold` | | |
| Lever position 1 can mean 7th, on a car with over six gears | `HighGears`, `SettledGear` | Last lever gear, chosen gear, settled gear | 400 ms (feel) |

**PRND** (`PrndSelector`) steps P, R, N, D with the same paddles and follows the same lever. It enters R under the same rule as the gearbox, and P only under 1 m/s. A lever move that isn't allowed yet waits; a paddle press cancels it. D and R creep with the brake released, by the `gearbox.prnd_creep` share of throttle, fading out at 1.5 m/s (feel).

`Sequential` and `PrndSelector` repeat the same three things: paddle press edges, following the lever when it moves, and `hold` in menus.

# Refusing a gear

A refused gear stays out and the target gear stays where it was. The first match wins, in this order:

| Refused | When | Until |
| --- | --- | --- |
| `RollingForward` | R while rolling forward over 1 m/s (safety) | The clutch is pressed again once slow enough, or the lever moves |
| `OverRev` | See below | Same |
| `NoClutch` | The lever moved into a gear without the clutch, and the revs didn't fit. Needs `gearbox.clutch_to_shift` or strict clutch | The clutch is pressed, neutral, or a paddle |

- **Over-rev, guard on** (`gearbox.over_rev_guard`): over 1.25 times the gear's top speed, or 0.97 times for a downshift (feel).
- **Over-rev, guard off:** past 1.05 times the speed at the rev limit, and never past 1.5 times the gear's top speed (safety). The top gear is never refused.
- **Clutch timing:** a clutch press up to 400 ms before the lever arrives counts. The buzz starts 200 ms after the lever arrives and lasts 350 ms (feel).
- **Revs fit:** the engine is within 5% of the speed the gear needs, above 3 m/s (feel).

# Clutch

| Rule | Type | State | Numbers |
| --- | --- | --- | --- |
| The pedal is in at the bite point and out a little below it | `ClutchPedal` | Down | `gearbox.clutch_bite`, 0.08 slack (feel) |
| Slip runs from open to closed around the bite point | `clutch_share` | | 0.2 of travel each side (feel) |
| Hard braking off the throttle opens the clutch until the brake is released | `clutch_assist` | Latched (`brake_clutch`) | Brake 0.6 on, 0.1 off (game) |
| Braking or the handbrake opens it when slow | `clutch_assist` | | 4 m/s or the gear's stall speed, whichever is higher (feel) |
| On the plugin's own clutch, the handbrake opens it at any speed | `decide` | | |

The last three are the automatic clutch. Strict clutch turns it off for the lever, but not for the paddles.

# Stalling

`decide()` finds at most one cause. The first match wins:

| Order | Cause | When | Strict only | Paddles exempt |
| --- | --- | --- | --- | --- |
| 1 | `NoClutch` | The gear was refused for `NoClutch` | Yes | |
| 2 | `WrongWay` | Clutch closed and rolling against the gear over 1 m/s | | Yes |
| 3 | `StoppedInGear` | Braking without throttle under the gear's stall speed (at least 1 m/s), or held still in 1st or R for 1 s (`Blocked`) | Yes | Yes |
| 4 | `Clutch` | The slipping clutch held the engine down until it died | | |
| 5 | `Speed` | 2nd or higher, clutch closed, under the gear's stall speed | | Yes |

- **Stall speed per gear** (`ForwardGear::stall_speed_for`): where the gear turns the engine at idle, with strict clutch or without. Without throttle, 5% of the engine's range over idle, since the game holds the engine at idle and drives the car along. A gear whose line in the game never reaches idle doesn't stall with the throttle pressed; without it, it stalls where a real ratio to its top speed would be at idle.
- **Pulling away in 2nd:** cause 5 is skipped in 2nd with the throttle on and enough revs: a fifth of the engine's range over idle at a standstill (`StallConfig::pull_away_margin_over_idle`, feel), down to idle at the gear's stall speed. After that the spinning wheels keep the engine alive until its revs fall. 3rd and up stall.
- **On the plugin's own clutch** the engine's torque decides instead of the road speed, so cause 5 is skipped unless the clutch has choked the engine or it was already stalled. Only a clutch that is open all the way saves such a stall: the pedal can count as pressed while the clutch still slips.

# The engine after a stall

`Engine` is a state machine. It knows nothing about gears or speed.

| From | To | When |
| --- | --- | --- |
| Running | Stalling | Any stall cause |
| Stalling | Running | Clutch in or neutral; or, for `Speed` only, the cause is gone (a downshift) |
| Stalling | Off | After 1 s, or 0.5 s with strict clutch (feel) |
| Off | Cranking | The start input, with the clutch in or in neutral |
| Off | Cranking | The throttle, from 1.5 s after the stall began (feel), when `auto_start` allows it |
| Cranking | Running | After 0.5 s (feel) |
| Cranking | Off | What turned the starter is let go |
| Off | Running | A push start, with no cranking |

- **Throttle start** (`auto_start`): not with strict clutch, throttle over 0.1 (feel), and a lever gear must pull at this speed. Without a lever gear, `gear_for_speed` then picks the lowest gear that pulls and is under 0.8 of its top speed (feel).
- **Start input:** a press of `controls.engine_start` or the game's Engine bind. With `controls.engine_start` unset and strict clutch on, the throttle over 0.5 counts as the press (feel).
- **Push start** (`push_start`): the pedal let up in a forward lever gear, over 4.47 m/s (10 mph, feel) and the gear's stall speed.
- **What reads it:** the shudder and crank effects, the HUD and recordings (state and cause), the log, the "no gear" write, and the game's own engine switch.

# Holding still

| Rule | Type | State | Numbers |
| --- | --- | --- | --- |
| Out of gear with the brake or handbrake on, the car is held (target gear −1) | `holds` | Was holding | Starts under 0.3 m/s, ends over 1 m/s (game) |
| A stalled car in gear with the clutch out is held too | `decide` | | |
| Hill start keeps the hold after the brake is let go, uphill only | `HillHold` | Until when | 2 s, 0.03 rad, 10% clutch (feel) |

# Pedals

`route_pedals` sends the throttle to the game's decelerate in R, and the brake against the direction of travel. Under 0.05 m/s the brake sends nothing (game). `throttle_brakes` keeps the throttle from the car when it would act as a brake.

# Rev matching

The rules are split between this file and `game/transmission.rs`. This is the largest group and the one most tied to the game's behavior.

| Rule | Type | State | Numbers |
| --- | --- | --- | --- |
| The throttle is cut while the lever moves between gears | `ShiftLift` | Last gear, left when and at what throttle | 500 ms, throttle 0.1, blip 0.15 (feel) |
| A blip brings a slow engine up | `blip_throttle` | | Ends 20% under, nudge from 0.3 (game) |
| The gear waits for its engine speed | `SeatWait` | Gear, side, started over, blip wait | 80 ms, 120 to 250 ms, 500 ms, 750 ms at most (game) |
| A closed clutch pulls the engine up | `clutch_pull` | | 5 engine ranges per second (feel) |
| The engine revs freely with the clutch in | `FreeRev` | RPM | 0.25 s up, 0.6 s down (feel) |

`matched_rpm`, `limiter_speed` and `GearBands` are the formulas underneath: a gear's engine speed at a road speed, from the car's gear table. They are objective.

# What makes it hard to change

- **`Inputs` has 20 fields**, and `decide()` takes six more arguments, two of them `&mut` state the caller keeps.
- **Two flags cut across everything.** `strict_clutch` and `paddles` are checked in the stall causes, the automatic clutch, `Engine`, `auto_start`, the refusals and the rev matching.
- **A gear has three forms:** the `Gear` enum, an `i32` (−1 neutral, 0 reverse) and an `Option<i32>`. The gear table is four parallel slices, where `Spec` already has one `GearSpec` per gear.
- **Last tick's results come back as inputs:** `was_stalled`, `slipping`, `choked`, `dead` and `was_holding`.

# Not on this branch yet

[#101](https://github.com/adam-huganir/dryverpunk/pull/101) is the only open PR of the stack (#101 to #104) that changes `gearbox.rs`. The owner ports what he wants from the stack by hand. It adds:

- **An ignition** (in the new gearbox since 2026-12-29). Holding the start input switches a running engine off. Only the start input starts it again. It is written as a `StallCause::SwitchedOff` that `auto_start` and the push start each make an exception for.
- **`gearbox.throttle_start`** (in the new gearbox since 2026-12-29), off by default: whether the throttle starts a stalled engine.
- **A parking brake** (`ParkingBrake`, in the new gearbox since 2026-12-29): latches after 1 s of handbrake under 0.5 m/s, and lets go on the next press or on pulling away.
- **A longer automatic clutch:** it stays open under the gear's stall speed until the throttle is pressed.
