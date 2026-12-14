---
type: Task
title: "Task 9: Manual gearbox"
description: "Can Dryverpunk own the gearbox, with the H-shifter and clutch pedal (or the paddles) choosing the gear through the transmission state found in memory?"
tags: [task, gearbox, transmission, memory, shifter, paddles]
status: stable
task_result: pass
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-25
---

# Question

Can the [G923](../using/hardware/g923.md)'s H-shifter and clutch pedal drive a real manual gearbox in game, without another mod?

# Background

- The script API can't change gear: the blackboard `GearValue` is a display copy, and `Vehicle/BlockChangeGear` only freezes the game's automatic ([log, 2026-11-25](../log.md)).
- MANUAL TRANSMISSION V10 (Nexus 28342) does it with a closed native plugin; working around its keyboard-oriented design was dropped in favor of owning the gearbox.
- The [memory scan](../internals/memory-scan.md#transmission-state-2026-11-25) found the transmission state, first through `[vehicle+0x5f8]` and now (2026-11-26) through `[vehicle+0xbc8]`, the same object `0x1e0` further in (offsets in [Memory layout](../internals/memory-layout.md#transmission)): target gear `+0x1c4`, engaged gear `+0x1c8`, previous gear `+0x1cc`, post-shift RPM `+0x1d0`, shift timer `+0x1ac` (`+0x3a4` to `+0x3b0` and `+0x38c` through `+0x5f8`).
- Write tests 1–3 and the `BlockChangeGear` run ([memory scan findings](../internals/memory-scan.md#transmission-state-2026-11-25)):
  - Target and engaged gear written together engage the gear; the engaged gear decides the drive.
  - Neutral as engaged −1 with a real target gear is safe; **target −1 while moving crashes** (gear table index).
  - With the automatic on, its shift attempts set the post-shift RPM and surge the car; `BlockChangeGear` stops them (timer idle, the HUD gear follows the target gear).
  - Each gear holds a minimum speed: about 1.4 m/s in 1st and 7.8 m/s in 2nd with no throttle; RPM read 800 throughout.

# Implementation (first version, 2026-11-25)

- **Plugin** `src/gearbox.rs` (the logic) and `plugin/src/game/transmission.rs` (the writes), each tick while enabled, focused and driving:
  - H-shifter: 1–6 → that gear (clamped to the car's forward gears), R → 0, neutral → engaged −1.
  - Target gear = the last real gear selected (kept in the current car's range), never −1 except during the standstill hold (started under 0.3 m/s, ended by 1 m/s); engaged gear = that gear, or −1 in neutral or with the clutch in.
  - Clutch: the clutch pedal past half, or automatic while braking over 0.6 or braking below 4 m/s (each gear holds a minimum speed, so a stop needs it).
  - Safety: reads both fields first and writes only if they hold gear values (−1 to the forward gear count) and the pointer looks valid; otherwise the overlay's `gearbox` line says why.
  - **Stall** (2026-11-26): the game holds each gear's minimum speed (TweakDB `minSpeed`) whatever the throttle, so 6th from a crawl pulled about 0.45 g from 10 to 25 m/s at idle RPM (`telemetry-20261126-204428.csv`). Now, in 2nd or higher with the clutch out below that gear's `minSpeed`, the engine stalls: engaged gear −1 (no push), throttle cut to 0 and an 8 Hz shudder on the vibration effect (FFB category "Stall shudder"). Not latched: shifting down to a gear the speed allows (1st always does), or the clutch, ends it. The CET mod sends the forward gears' `minSpeed` each tick (`Dryverpunk_SetGearMinSpeeds`); the status line shows `STALLED (needs X m/s; shift down)`. Assumes `minSpeed` is in m/s (unchecked: compare with 1st about 1.4 and 2nd about 7.8 measured, and 6th about 25 from that run).
  - **Pedal routing** (2026-11-26): the game's inputs depend on direction: while it counts the car as reversing, decelerate drives backward and accelerate brakes. The throttle goes to decelerate in R and to accelerate otherwise; the brake goes to decelerate rolling forward and to accelerate rolling backward. A first version routed the brake by the game's `isReversing`, but the brake pressed at a standstill sets that flag itself (decelerate there means "reverse"), so it latched onto decelerate and revved the engine to 5,200 rpm with about 10 N·m of brake (`telemetry-20261126-210520.csv`).
  - **Standstill hold** (2026-11-26): with a real target gear the car can't be stopped: on a slope it sat at a steady ~0.1 m/s under the handbrake (rears about 1,000 N·m) and under full brake (700–3,000 N·m on all four), and turned in place at up to 0.29 rad/s; with the clutch in and no brakes it rolled away normally (`telemetry-20261126-210520.csv`). On the automatic the game holds a stopped car at exactly 0 with target gear −1 and about 250 N·m on all wheels (`telemetry-20261126-210452.csv`). So below 0.3 m/s, with the gear disengaged and the brake or handbrake on, the gearbox writes target −1 and the brake sends nothing (status `held`); released, the selected gear is the target again and neutral rolls freely. Target −1 crashed while moving, at an unrecorded speed, hence the low threshold. First version in game (`telemetry-20261126-211208.csv`): it fluttered, the target gear flipping between the gear and −1 several times a second (280 changes in 99 s), because the hold also ended above 0.3 m/s and the car sat at 0.29–0.30, and because a handbrake guess from rear-only brake torque was changed by the hold itself. Now the hold, once started, lasts until the brake and handbrake are released, the gear engages or the car passes 1 m/s; the torque guess is gone, so only the wheel's handbrake button (22) counts. That run's handbrake wasn't the wheel button. Second run (`telemetry-20261126-212137.csv`): the handbrake hold worked (exactly 0 on a slope), and the brake held a stopped car still, but braking downhill the hold pulsed about once a second at 0.5–0.8 m/s: the brake input was withheld for the whole hold, and target −1 keeps a stopped car still without braking a moving one, so the car rolled past 1 m/s, the hold ended, the brake slowed it and the hold started again. Now the brake keeps braking during a hold until the car is under 0.05 m/s. Confirmed in game (`telemetry-20261126-213104.csv`): braking downhill the car stopped at exactly 0 and stayed held, no pulsing.
  - **Handbrake wins over 1st** (2026-11-26): without strict clutch, the handbrake below 4 m/s disengages the gear like the brake's automatic clutch, so in 1st it holds the car instead of the gear pulling. Confirmed in game (user).
  - **Strict clutch** switch (setting `gearbox.strict_clutch`, before 2026-11-26 `Dryverpunk_SetStrictClutch`; finished 2026-11-27): no clutch assists, so the brake and handbrake never disengage the gear. Braking or the handbrake with the clutch out and no throttle stalls under the gear's full minimum speed, at least 1 m/s (1st about 1.4 m/s; R has none, so 1 m/s), in any gear, 1st and R included (status `STALLED (clutch in to stop)`), which also lets the hold start. Review fixes (2026-11-27): the stall first used the automatic clutch's flat 4 m/s, so a light brake while creeping in 1st at 3 m/s stalled; the throttle over 0.05 now keeps the engine running against the brakes, since the throttle cut made hill starts on the handbrake impossible; and once the car has stopped a stop stall is silent (engine off), since the 8 Hz shudder played for as long as the car waited at a light in gear; a gear also stalls below its full minimum speed (below). Hard braking at speed keeps the gear in. Kept mild on purpose (decided 2026-11-27): like every stall here nothing latches and there's no restart, so pressing the clutch, picking neutral or releasing the brake ends it at once. No grind, and shifting without the clutch still works. Not yet checked in game.
  - **Stall margin** (2026-11-26): without strict clutch a gear stalls below half its minimum speed, with it below the full minimum. Between the two the game's minimum-speed hold still pushes the car, which gives some room to pull away or lug in a high gear. Not yet checked in game.
- **CET** `cet/dryverpunk/gearbox.lua`: follows the `gearbox.manual` [setting](../using/settings.md) (`Dryverpunk_Setting`; a CET checkbox until 2026-11-30): on, it turns on `Vehicle/BlockChangeGear` (set back to false, the game's default, when turned off or on unload; not to the value found at start, which after a crash could be our own block) and the plugin side, which stays off if the option can't be set; pushes the car's forward gear count (TweakDB gear table entries minus the first, reverse). The gear table is cleared on every car change, and the count is 0 when there's no table or the telemetry update fails, so the plugin never writes with the previous car's count.
- **Gear table readout** (`vehicle_data.lua`): the Drive model section and the methods dump list each gear's record, minSpeed, maxSpeed, min/max engine RPM and torque multiplier.

# Test in game

Direct input mode, a throwaway save, F6 recording on.

1. Drive model section: check the gear table, and whether 1st and 2nd's minSpeed match the 1.4 and 7.8 m/s measured.
2. Tick **Manual gearbox**. The overlay's `gearbox` line should read `on, gear N (engaged N)`.
3. 1st from a stop, then 2nd, 3rd while accelerating: does each engage and pull? Does the HUD gear follow?
4. Neutral (shifter in neutral) while moving: coasting, free revs.
5. Clutch pedal while moving: same as neutral; release: the gear re-engages.
6. Brake to a stop in 2nd or higher without the clutch: the automatic clutch should let the car stop instead of the gear's minimum speed pushing it.
7. Reverse: select R at a stop; the throttle drives backward, the brake stops it.
8. Strict clutch on: brake to a stop in 1st and in 3rd without the clutch: `STALLED (clutch in to stop)`, a shudder while slowing that stops once the car is still, and the car stops and is held. Again with the clutch in: no stall. Creep in 1st at about 3 m/s with a light brake: no stall. Hill start: handbrake on, 1st, some throttle, release the clutch: no stall, the car pulls once the handbrake is released. Hard braking at speed keeps the gear in.
9. Turn `gearbox.manual` off: the automatic should take over again.

# Open questions

Answered: reverse drives on the game's decelerate input, so the throttle is routed there in R (pedal routing above); a high gear at low speed stalls instead of launching the car (stall above), so the minimum speeds stay as TweakDB has them.

Left for later, outside this task (decided 2026-11-27: no serious penalties for skipping the clutch for now):

- A real stall (engine off until restarted), gear grind, or refusing a shift without the clutch.
- RPM: does the game compute RPM from the speed's place in the gear band? Then RPM below a gear's band may be wrong.
- Engine braking, the post-shift RPM and shift timer (`+0x1d0`, `+0x1ac`) for a realistic shift.
- ~~The paddles as a sequential alternative.~~ Added 2026-11-30, below.

# Paddle shifting

Added 2026-11-30 (`gearbox::Sequential`). An earlier try tapped the arrow keys for MANUAL TRANSMISSION V10 and went with it; now the paddles feed this gearbox's `Inputs::shifter`, and everything after that (gear clamp, hold, stall, pedal routing) is unchanged.

- **Mode** (`gearbox.shift_mode`, [Settings](../using/settings.md)): shifter (the H-shifter only), paddles, or both (the default). In both, each change of the H-shifter's position, neutral included, sets the gear, and the paddles go on from there. So the lever in 3rd plus an upshift is 4th, and moving the lever to neutral is neutral. With H-shifter only, or with the manual gearbox off, the paddles are the pad's RB and LB ([Input mappings](../using/input-mappings.md)).
- **Sequence:** R ↔ N ↔ 1 ↔ … ↔ the car's top gear, one step per press (holding doesn't repeat). Up from the top and down from R do nothing. N ↔ R only under 1 m/s, so a missed downshift while rolling can't pick reverse.
- **Reset:** the paddles' gear starts again from neutral when the player's car changes or paddle shifting is turned on, so a new car doesn't get the last car's gear (say 4th) written while stopped (2026-11-30, review fix). Exception (2026-12-07): switched on while driving (over 1 m/s), the paddles go on from the game's gear, so the toggle at 86 km/h in 3rd no longer drops to neutral with 1st as the next upshift. The H-shifter is ignored until it moves (`gearbox::LeverStart`, 2026-12-10), with the H-shifter only too: entering a car, the gear is neutral whichever gate the lever rests in, and switched on while driving the game's gear stays; the lever's first move sets the gear. Until then the lever resting in a gear won at once, and nothing else carries over from the last car.
- **Clutch:** none needed. A paddle shift goes straight from gear to gear (2026-12-07). Until then each shift held the gear out for 150 ms, like the game's own shift; with the throttle held the engine revved up 7 to 12 points in that gap, the gear went in at that speed and the rear wheels spun up to it (slip ratio +0.3 to +0.5 after every upshift in a G29 test log, against none on the game's automatic). A setting that brought the gap back (`gearbox.paddle_dip_ms`) was removed on 2026-12-10. Stall, the automatic clutch and strict clutch otherwise work as with the H-shifter.
- **Rev matching** (`gearbox.rev_match`, on by default, 2026-12-07; H-shifter too): when a forward gear engages above 3 m/s, the engine speed that gear needs at the car's speed is written into the transmission's post-shift RPM (`+0x1D0`, which the game's automatic sets on its own shifts), and the throttle is cut while the engine is over that speed by more than 5% of its range: with a gear selected and the clutch in, and for up to `gearbox.rev_match_ms` (150 ms; 300 ms until 2026-12-06) after the gear engages; the throttle then comes back over 100 ms. The matched speed takes the gear's `maxSpeed` as its `maxEngineRPM` and scales with the road speed (`gearbox::matched_rpm`). In game (G29, 2026-12-06): with it on, the revs drop at each upshift (Shion, H-shifter into 2nd: 99 → 79%, against 99 → 97% with it off) and the wheelspin after 3rd and up falls to a slip ratio of +0.09 to +0.18; 1st to 2nd still spins about +0.5. The 300 ms cut felt like a bog (the car stops pulling, then goes again), hence the shorter cut and the ramp. Which of the written RPM and the throttle cut brings the revs down isn't known yet.
- **Over-rev guard** (`gearbox.over_rev_guard`, off by default since 2026-12-10, so by default no shift is refused; an opt-in assist; H-shifter too): a gear that isn't in yet isn't taken above 1.25 times its `maxSpeed` (`gearbox::over_revs`), as 1st at 88 km/h was in a test (the lever passing through the 1st gate on the way to 2nd). The H-shifter's gear stays out (engaged −1, status "too fast for this gear") until the car is slow enough; a paddle downshift waits the same way. A gear already in is kept, and the top gear is never refused. A downshift (a gear below the last one engaged) is refused above 0.97 times the gear's `maxSpeed` (1.05 until the second test of 2026-12-06: 1st went in at 53 km/h and sat on the limiter): at 1.25 the paddles took 7th down to 3rd at 123 km/h and the engine sat on the limiter for half a second in each gear (G29, 2026-12-06).
- **Free revving** (`gearbox.free_rev`, off by default since 2026-12-10, needs rev matching; experimental): with the engaged gear −1 the game still ties the engine to the wheels through the target gear, so with the clutch in the revs fall with the car whatever the throttle does. While rolling (over 3 m/s) with a gear selected and the clutch pedal in, `gearbox::FreeRev` follows the throttle between idle and the limiter (0.25 s up, 0.6 s down) and its value is written into the post-shift RPM (`+0x1D0`) every tick; the rev-matching throttle cut is off meanwhile. Not in neutral (the game revs the engine with the throttle there by itself: with free rev off the revs still climbed in neutral), nor during the automatic clutch, a stall or the hold. The game follows the written value: the engine read matched it in all 19 free-rev stretches of a 2026-12-07 recording. The clutch-pedal case alone still has to be checked in game.
- **H-shifter needs the clutch** (`gearbox.clutch_to_shift`, off by default, 2026-12-06): when the lever moves into a gear with the clutch pedal not past its bite point, the gear stays out (`Inputs::no_clutch`, status "needs the clutch"), the rim plays the stall shudder for 0.35 s, and the gear goes in once the clutch is pressed. Neutral or a paddle clears it. Strict clutch is unchanged.
- **A refused gear isn't the last gear** (2026-12-06): `decide` keeps `last_gear` (the target gear) on the gear before a refused one, and the high gears' "last gear" is the last forward gear that stayed engaged for 0.4 s (`HIGH_GEAR_SETTLE`), so 6 → "1" is 7th even when the lever brushes 4th on the way. Until a gear has stayed in on this car there is no last gear (0), so the lever means its own gear.
- **After the second test (2026-12-06):** the game does follow the engine speed written every tick, and keeps the last value written once the gear is in (6th engaged at 99% and stayed; 2nd engaged at idle). So the gear's own engine speed (`matched_rpm`) is written for 0.3 s after it engages (`REV_SEAT`). A refused gear (over-rev guard or clutch to shift) free-revs like neutral instead of cutting the throttle. Clutch to shift accepts a clutch press from 0.4 s before the lever arrives, plays its buzz only if the clutch hasn't come 0.2 s after, and is no longer cleared by a menu.
- **After the third test (2026-12-06):** writing the engine speed after the gear is in does nothing (3rd went in at 13% at 86 km/h after a free rev off the throttle; 7th sat at 0% at 99 km/h): the game only follows the value while the gear is out. So a gear coming in from neutral or the clutch waits up to 80 ms (`REV_PRESEAT`) while its engine speed is written, until the engine reads within 5% of it. The clutch pedal has a margin (in at the bite point, out 0.08 below; a foot resting at the bite point flipped the gear five times in 0.8 s), and the lever's position counts once it has held for 40 ms (a gate brushed on the way is not a gear).
- **After review (2026-12-10):**
  - **Throttle lift between gears** (`gearbox::ShiftLift`, under `gearbox.rev_match`): above 3 m/s, from the moment the lever leaves a forward gear without the clutch pedal until the next gear is selected, the throttle is cut, for at most 0.5 s. Without it an H-shift with the throttle held revved the engine in neutral (4,553 to 5,753 rpm in a 2 to 3 shift) and the next gear spun the rear wheels for up to 0.6 s; with it, shifts under 0.5 s spun them 0 to 60 ms (2026-12-07).
  - **Neutral counts at once:** only a gear waits the 40 ms settle, so a quick H-shift always passes through neutral.
  - **Clutch release:** the pedal is out at the bite point minus 0.08, or minus half the bite point if that is less, so a bite point of 0.05 can still be released.
  - **Nothing carries over between cars:** the last gear and the last forward gear start again in each car.
  - **Motorcycles shift with the paddles only**, whatever **Shift with** says: a motorcycle gearbox is sequential.
  - **H-shifter handbrake gate** (`handbrake.gate`, `handbrake.bind` until 2026-12-11; 2026-12-10, [#56](https://github.com/adam-huganir/dryverpunk/issues/56)): set, that gate of the lever holds the pad's handbrake and chooses no gears, so the shift mode is paddles, whatever **Shift with** says. The gearbox sees that handbrake like the wheel's button, for the standstill hold and the handbrake-over-1st rule. See [Settings](../using/settings.md).
  - **Where the code is:** the clutch pedal's in/out gap (`ClutchPedal`), the lever settle (`Lever`), clutch to shift (`ClutchToShift`), the settled last gear (`SettledGear`) and both over-rev checks (`downshift_waits`, `refuses_over_rev`) are in `src/gearbox.rs` with unit tests; the tick only wires them. `Inputs` carries the clutch as pressed or not and one `refused` reason.
- **Menus** (2026-12-06): in a menu, photo mode or a VR menu the paddles are the pad's bumpers (menu tabs) again and don't shift; in slowed time they shift (until 2026-12-10 slowed time counted as a menu, so the paddles never shifted in slow motion); a paddle still held when the menu closes doesn't shift either.
- Buttons: the profile's `upshift_button` / `downshift_button` (G923 4 / 5), or the `controls.upshift` / `controls.downshift` binds, on any device ([Binds](../using/settings.md#binds)). A sequential shifter on its own USB device binds `controls.seq_up` / `controls.seq_down` (2026-12-11): each shifts like its paddle, ORed with it, so the paddles keep working; they aren't the pad's bumpers when the paddles don't shift.

To check in game: paddles only, pull away in 1st, up through the gears, back down to 1, N, then R at a stop; R not reachable while rolling; the shift kick plays on each paddle shift. Both: lever in 3rd gives 3; then an upshift gives 4; lever to neutral gives N. Unit tests cover the sequence (`paddle_tests`).

# More than six gears

2026-11-30. The H-shifter has six forward positions, and how many forward gears the game's cars have at most isn't known yet: a CET console scan of every `gamedataVehicleEngineData_Record` (`GetGearsCount()` minus reverse) would tell. The paddles already step up to the car's top gear. For the H-shifter (`gearbox::HighGears`, used in the "shifter" and "both" shift modes):

- When the lever moves into position $`p`$, it selects gear $`p + 6`$ instead if the car has that gear, the last gear was next to it (one below or one above), that gear fits the current speed, and gear $`p`$ doesn't. So 6 → "1" at motorway speed is 7th, "2" from there is 8th, and "1" from 8th is 7th again; 5 → "1" is always 1st, so the high gears can't be skipped into (owner's rule, 2026-11-30). The last gear is the gearbox's last real gear, kept through neutral and set by the paddles too.
- A gear fits from the speed it would stall under (its TweakDB `minSpeed` times the stall share, all of it with strict clutch) up to its `maxSpeed`. An unknown value is no limit, so with no gear table the lever means its own gear.
- It's decided once per move: the gear holds while the lever stays, whatever the speed does. A slow "1" after neutral is 1st again, since 1st fits.
- The CET mod sends each forward gear's `maxSpeed` (`Dryverpunk_SetGearMaxSpeeds`, `gearbox.lua`) next to the min speeds. It assumes `maxSpeed` is in m/s, like `minSpeed` (unchecked).

Unit tested; not yet tried in game, and only matters on a car with more than six forward gears.

# PRND automatic

Added 2026-12-13 (owner's request), setting `gearbox.prnd` ([Settings](../using/settings.md)), on by default (owner, 2026-12-14; off on the first day). With the manual gearbox off, the pedals went straight to the game's accelerate and decelerate. The game's automatic takes decelerate at a standstill as "drive backward", so holding the brake at a light put the car into reverse. PRND keeps the game's automatic for the forward gears and puts a P/R/N/D selector in front of the pedals. Only P, R, N and D for now (owner): no L. The manual gearbox wins when both are on.

- **No transmission writes:** the automatic stays unblocked (no `Vehicle/BlockChangeGear`), and the plugin writes no gears, since writes fight the automatic's shifts (background above). Everything is done through the inputs the plugin sends anyway.
- **Pedals** (`gearbox::prnd_pedals`):
  - D and R route like the manual gearbox (`route_pedals`, pedal routing above): the throttle drives, on decelerate in R; the brake brakes against the direction of travel and sends nothing once the car is under 0.05 m/s. With nothing sent, the stopped car stays still.
  - **Creep:** in D and R with the brake released (under 0.05), the throttle is at least `gearbox.prnd_creep` (0.25), fading to none at 1.5 m/s in the gear's direction, so the car pulls away like an automatic. Rolling the wrong way gets the full creep.
  - In N the throttle sends nothing. In P neither pedal does.
- **P** holds the game's handbrake (the pad's A), never in a menu, where A is accept.
- **Selector** (`gearbox::PrndSelector`, `plugin/src/tick/prnd.rs`), following `gearbox.shift_mode`:
  - The paddles (and `controls.seq_up` / `seq_down`) step P ↔ R ↔ N ↔ D, up toward D, one step per press. Into P and R only under 1 m/s; out of them, and N ↔ D, at any speed.
  - The H-shifter's R gate is R, neutral is N and any forward gate is D. It has no P. A lever moved into the R gate while rolling waits until the car is under 1 m/s, unless a paddle steps first.
  - With "both", a lever move sets the position and the paddles go on from there.
  - Like the manual gearbox: the lever is ignored in a new car until it moves; held paddles don't step after a menu; and in a menu the paddles are the pad's bumpers.
- **Start:** each car, and switching the mode on, starts in N. Above 1 m/s it starts in D, so switching on while driving keeps driving.
- **HUD and status:** the HUD's gear shows P, R, N or D (`Hud::Prnd`); AUTO stays under it. The overlay's `gearbox` line, and the recordings' `gearbox_status`, read `prnd D`.
- **First test (owner, 2026-12-14, `telemetry-1797258496.drvp`):**
  - The brake no longer reversed the car.
  - The first version held the game's handbrake whenever the car stopped on the brake. The owner doesn't want the handbrake on when braking, so now only P holds it.
  - The car didn't move off with the brake released, in D or R, until the throttle was pressed. Creep added.
  - R → N wasn't possible while rolling backward: leaving R is now free at any speed.
  - The throttle doesn't rev the engine in N. That would need the engaged gear written −1 while the game's automatic runs; not done.

- **Second test (owner, 2026-12-14):** everything passes in game: no reverse and no handbrake on the brake, creep in D and R, R → N while rolling, P, N, the H-shifter gates, the HUD letters, and the gear numbers back in manual and the plain automatic.

Unit tested (`prnd_tests`); passes in game (owner, 2026-12-14).

# Result

**Pass** (2026-11-27). The H-shifter and clutch drive the game's transmission through memory: every gear and R shift in game, neutral and the clutch disengage, the standstill hold stops the car at exactly 0 (also downhill), and the handbrake wins over 1st (`telemetry-20261126-204428.csv`, `telemetry-20261126-213104.csv`). Still to check in game: the stall margin and strict clutch (both mild, see above). History:

**Partial** (2026-11-26). First in-game try: the H-shifter worked on the first car, but after a reload the car stayed in neutral (the shifter had no effect; flooring it in neutral revved to the 5,250 rpm limiter while the car crept at about 0.07 m/s, `telemetry-20261126-203331.csv`). The plugin's transmission pointer `[vehicle+0x5f8]` pointed at unrelated data after the reload, so the sanity check refused to write (that was the error shown). Moved to `[vehicle+0xbc8]`, which held the gear in all 13 scans with gear changes; rechecked in game (`telemetry-20261126-204428.csv`): shifting works, including R. Earlier the CET checkbox also failed to block the automatic (`GameOptions.SetBool` fails; the string `GameOptions.Set` fallback restored).
