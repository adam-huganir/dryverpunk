---
type: Checklist
title: In-game checks pending
description: Changes merged with unit tests and compile checks only, waiting for a drive in game, with what to look for in each.
tags: [testing, checklist, in-game]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-03
---

# Shared logic crate

From `v1/logic` ([task 16](../tasks/16-core-rewrite.md#result), 2026-12-20): steering and the car state moved into `dryverpunk-logic`. The steering math is bit-identical to the old; the car state was reshaped, so its readers need a drive.

- [ ] **Steering and follow.** Direct mode steers as before, with `steer.curve` above 1 too; autodrive turns the rim with the tires.
- [ ] **VR cabin match.** In the headset with `vr.match_cabin_lock`, the cabin wheel still turns 1:1 with the rim.
- [ ] **Car spec.** `Spec` reads plausible values on a car and a motorcycle: mass, engine torque and flywheel, the gears, and the front and back presets (springs, friction, tire size).
- [ ] **FFB and telemetry.** Aligning, road texture, impacts and the mass weight feel as before, on a car and a motorcycle; a `.drvp` recording decodes with the chassis and motion channels filled, and with `phys`, `ffb_model`, `device`, `cet`, `log` and `setting` filled too; a second car makes a second file, and the CET debug window's Recordings section follows it. `task telemetry:decode` on it shows the car's mass, RPM range, gears and max lock (from the `car` section's `spec`).
- [ ] **Memory scan.** Debug window → Memory scan: a recording of a few gear changes saves `memscan-<time>.drvp` (`saved ... frames`), and `task memscan` ranks the gear at `[vehicle+0xbc8]+0x1c4`.

# The new gearbox

From `v1/logic` ([task 16](../tasks/16-core-rewrite.md#gearbox-where-it-stands), 2026-12-28): the manual gearbox and PRND run on `crates/input/src/gearbox/`. Driven by the owner on 2026-12-29 (game 2.51), who found it more or less correct. The recordings (`telemetry-1798558381.drvp` PRND, `telemetry-1798558820.drvp` manual) show H-shifter and paddle shifts through seven gears, with and without strict clutch, stalls, starter and push starts, rolling back, and PRND working as designed. Not covered by them:

- [ ] **Getting in and out.** Into another car with manual on, and manual switched off in neutral and on the move: the game's automatic shifts again.
- [ ] **A car with 5 gears.** The H-shifter's 6th is 5th.
- [ ] **Paddles.** A downshift that would over-rev is refused until pulled again.
- [ ] **Starting.** With strict clutch and no start button bound, the throttle starts it. The Vehicle Engine bind starts it too.
- [ ] **Ignition, the Vehicle Engine bind.** It starts the engine and switches it off like the start input, also on one button with it. While driving, the start input isn't its pad button as well. (The start input passed on 2026-12-29: `telemetry-1798573052.drvp` has 12 switch-offs, and neither full throttle nor letting the clutch up in gear started the engine.)
- [ ] **HUD states.** Under the gear: STALLED (the gear flashes red until it can't be saved), STARTING, OFF after switching off, STRICT with strict clutch, and CLUTCH, SPEED or ROLLING under an amber gear when it is refused. The words fit their frame, also STARTING. The force feedback cue says "Gear refused" for the buzz, not "Stalled".
- [ ] **Parking brake** (`handbrake.park` on), latched by holding the handbrake's button for a second at a stop: the next press lets it go. It holds the car on a hill. With PRND and the game's automatic it latches and lets go too.
- [ ] **Dash speed.** At a steady speed a recording's `dash_speed` is the number on the car's dash (in mph). (The log line and the values are there: `telemetry-1798580592.drvp`.)
- [ ] **Hill start assist** (`gearbox.hill_start` on).
- [ ] **Clutch slip** (`gearbox.clutch_slip` on): pull away on the pedal, hold it part-way, and drop it at idle.
- [ ] **PRND.** The handbrake stops the creep.
- [ ] **Alt-tab, menus, autodrive.** Move the lever while another window is in front: the gear follows once back. The paddles don't shift in menus. Autodrive takes over and hands back in gear.

# Game 2.51

From [#76](https://github.com/adam-huganir/dryverpunk/pull/76), [#80](https://github.com/adam-huganir/dryverpunk/pull/80) and `feat/game-2-51` (2026-12-17): one plugin for 2.50 and 2.51, built against merged [WopsS/RED4ext.SDK#241](https://github.com/WopsS/RED4ext.SDK/pull/241) via [adam-huganir/red4ext-rs](https://github.com/adam-huganir/red4ext-rs) (`c43a3eb`), picked by the exe version ([Memory layout](../internals/memory-layout.md#game-builds)). Every embedded DLL address hash (84/84) resolves on both 2.50 and 2.51, and all driving-input, engine, transmission, wheeled-physics, wheel-runtime, wheel-setup, rigid-body and steering-taper offsets were statically verified unchanged in the 2.51 exe. On 2.51 the build pick (`game code matches 2.51`, `hooked Transmission::ChangeGear`, no fallback warning), inputs, the steering taper (`maxWheelTurnDeg` held at 45° to 60 m/s), the physics reads (loads, steering angles, wheel spin, wheel count, surfaces, RPM) and the manual gearbox and PRND passed in game (G923, Caliburn, Aerondight and Apollo, 2026-12-17).

- [ ] **Still fine on 2.50.** The same plugin on 2.50: `game code matches 2.50`, and driving, steering taper, gearbox and FFB as before.
- [ ] **Unknown game version.** On the next game patch, before Dryverpunk knows it: the game starts, the plugin log and the status box say `isn't a game version Dryverpunk knows ... plugin not started`, and the car drives on the game's own input.

# Memory writes

From [#105](https://github.com/adam-huganir/dryverpunk/pull/105) (2026-12-25): writes to the game's memory without `WriteProcessMemory`.

- [ ] **The gearbox still writes.** The manual gearbox shifts, stalls and rev matches as before, and the steering lock doesn't shrink with speed.

# Opening the wheel and other controllers

From [#105](https://github.com/adam-huganir/dryverpunk/pull/105) (2026-12-26): one controller is opened at a time.

- [ ] **Wheel and handbrake both work, launch after launch.** Seven launches opened both (G923, PXN-HB, three on 2026-12-26 and four on 2026-12-27). With a handbrake bound, over more the log has both `opened G923 ...` and `opened controller PXN-HB`, and the wheel steers, shifts and has its pedals.

# Handbrake lever outside the car

From [#105](https://github.com/adam-huganir/dryverpunk/pull/105) (2026-12-26): the external lever is the pad's A only while driving and out of menus.

- [ ] **The lever only brakes.** Pulled on foot, V doesn't jump; pulled in the settings menu, nothing is selected; in the car it's the handbrake, also when it was already pulled on getting in.

# Redscript 1.0 syntax

From [#105](https://github.com/adam-huganir/dryverpunk/pull/105) (2026-12-26): the HUD scripts in redscript 1.0's syntax, and the game actions' names kept in a variable (`input_actions.reds`).

- [ ] **Game actions still work.** On redscript 1.0.6, a **Game actions** bind on a wheel button works. The HUD passed on 1.0.6 (2026-12-26).
- [ ] **HUD on redscript 0.5.32.** The scripts compile at game start (2026-12-27); the HUD looks as it does on 1.0.6.

# Car controls

From [task 14](../tasks/14-car-controls.md) (2026-12-12). The other binds of task 14 and task 15 passed in game on 2026-12-12.

- [ ] **Crystal dome and police.** The crystal dome toggles on an armored car and says `no crystal dome` elsewhere; police lights and siren on a police car.
- [ ] **Reverse lights.** With the manual gearbox in R, do the reverse lights come on before the car moves backward? (No code yet: the engine drives them.)
- [ ] **With EVS installed.** The plugin log notes EVS on the first Vehicle bind; the binds not named on [Input mappings](../using/input-mappings.md#vehicle-binds) still work.

# FFB on direct-drive wheels

From [#72](https://github.com/adam-huganir/dryverpunk/issues/72) (2026-12-12): the minimum force per wheel profile, a wider centering curve, the parking weight and a soft-lock wall with a damper ([08.2](../tasks/08-ffb/08.2-centering.md), [08.3](../tasks/08-ffb/08.3-damping-friction.md), [08.4](../tasks/08-ffb/08.4-soft-lock.md), [08.9](../tasks/08-ffb/08.9-output-shaping.md)). Unit tests only.

- [ ] **G923 soft lock.** Stopped and at speed, turn past the steering range: as firm as before (the 10° wall) but without a bounce, and let go it returns inside the range without a throw. Compare `ffb.soft_lock` 1 and 0.5.
- [ ] **Parking weight.** Stopped, compare `ffb.parking_weight` 0, 1 and 2: heavier each step, no stick or chatter at rest, and the same feel once rolling past 10 m/s.
- [ ] **Direct-drive base** (Moza or other, with `wheel.custom_min_force` off: the profile's 0): no notch at center while driving, no snap at full lock when stopped, and the parking weight raises the weight when stopped.

# Bindable actions

From [task 13](../tasks/13-bindable-actions.md) (2026-12-11): the game's pad actions as Game actions binds, the HUD and strict clutch toggles, and latched button pulses. Unit tests and a redscript compile pass only.

- [ ] **Defaults unchanged.** On the G923 with every Game actions row at Profile: X honks, D-pad left lights, B held exits, the Xbox button the radio, and A, B and the D-pad still work in menus. (LS autodrive passed on 2.51, 2026-12-17.)
- [ ] **Rebinding.** Bind **X button** to another wheel button or a key: it honks, and wheel X no longer does. Unset **B button**: wheel B does nothing, in menus too. Binding B on any row no longer goes back a screen while listening.
- [ ] **Toggles.** **HUD on/off** shows and hides the HUD once per press; **Strict clutch on/off** flips it with the manual gearbox on (plugin log `strict clutch on/off`) and does nothing with it off.
- [ ] **Vehicle binds.** Bind each Vehicle row (unset the matching Game actions row first, for X, D-pad left and RB) and drive: Engine on/off stops and starts the engine; Horn sounds while held and stops on release (and when opening a menu while holding it); Headlights steps off, on, high beams; High beams flips between high and normal (the plugin log names the mode reached, and the dashboard's light icon is full for high beams, half for on; the first try looked the same as on, in one car); each blinker and the hazards flash about 1.4 times a second and stop again, one set at a time, and stop when leaving the car; Interior and Utility light toggle (utility only on cars that have one); Radio on/off and Next station work. The plugin log says `vehicle action: ...` for each.
- [ ] **Dial clicks.** Bind a toggle to the G923's dial turn (button 20 or 21): each click toggles once, quick clicks included.

# Device binds

From [task 12](../tasks/12-device-binds.md) (2026-12-11): every override, the handbrake lever, the pedals and the actions are binds set by pressing the input ([Binds](../using/settings.md#binds)). Unit tests and a redscript compile pass only.

- [ ] **Listening a button.** Click **Upshift paddle** on the Dryverpunk page: the label reads "Press the upshift input". Press a wheel button: the row shows `D-input: <wheel name> (046D:C26E) button N`; Apply, and that button shifts up. Middle click the row: it reads `Profile (Click to bind)` again.
- [ ] **Listening an axis.** Click **Throttle axis** on the Advanced page and press the throttle all the way: the row shows `Axis: <wheel name> (046D:C26E) Y-`. Apply and drive: the throttle works. Resting pedals and the steering don't get taken by accident while it listens.
- [ ] **Another device.** With a second controller plugged in (any DirectInput gamepad or button box), bind **Upshift paddle** to one of its buttons: the row names it with its VID:PID, the plugin log says `opened controller <name>`, and the button shifts with the manual gearbox. Unplug it mid-drive and plug it back: it shifts again within about 5 s.
- [ ] **Keys.** Bind **Manual gearbox on/off** to a key: the key toggles the gearbox with the game in front and does nothing alt-tabbed. Bind **Force feedback on/off** to a key: Pause still kills the force too.
- [ ] **Handbrake gate.** Bind **H-shifter handbrake gate**: it takes only a gate the lever moves into (another wheel button is ignored), holds the handbrake there while driving, and the shift mode reads paddles.
- [ ] **No freeze while listening.** With every controller you have plugged in, click several bind rows one after another (pedal, button and action rows): the game never stops (the mouse keeps moving) and the first press is taken each time. Before the device thread, starting to listen froze the game for over 10 s on the owner's PC.
- [ ] **Timeout and page close.** Click a bind row and leave it 30 s: the label comes back. Click one and close the page: binds act again at once.
- [ ] **Sequential shifter.** Bind **Sequential shifter up** and **down** to a shifter on its own USB device (or two buttons on a second controller). With the manual gearbox and **Shift with** at paddles or both, they step the gears like the paddles, and the wheel's paddles still shift. In a menu they don't act as RB/LB.
- [ ] **Steering stays on the wheel.** Click **Steering axis** and press a pedal: nothing is taken; turn the wheel right: the row shows the wheel's X axis.

# Steering

From PR #19 (`ca5d77e`, 2026-12-03). See [task 4](../tasks/04-xinput-steering-linearity.md) and [Settings](../using/settings.md).

- [ ] **Taper cancellation with wheel disabled.** Set `general.enabled` to off and drive with a pad or keyboard at highway speed (`input.mode` was removed 2026-12-04; with `general.enabled` off, `steer_taper` is also off so vanilla behavior applies). Verify steering behaves cleanly with no stutter or stuck lock when toggling `general.enabled` off and back on.

# VR (CyberpunkVR Port)

From PR #19. See [VR compatibility](../using/vr-compatibility.md).

- [ ] **Wheel unplugged mid-drive.** In VR, in direct mode, unplug the wheel's USB while driving. Steering lock shouldn't jitter. Plug it back in: Dryverpunk should take over again.
- [ ] **Cabin lock with autodrive.** With `vr.match_cabin_lock` on, turn autodrive on. The rim should follow to where the cabin wheel is. Take over mid-turn: the steering shouldn't jump.
- [ ] **Dash HUD fallback** (only if convenient: it needs a VR Port build without the spawn natives, or a template that won't load). The flat HUD should appear after about 600 frames. The plugin log won't show `VR dash HUD spawned`.

# Code restructure

From the module restructure (`refactor/modules`, 2026-12-03): the FFB model, gearbox logic, steering math and DirectInput layer moved into the core crate, and the plugin was split into `tick/`, `natives/`, `game/`, `input/`, `device/` and `settings/`. It's meant to change nothing in game; unit tests and `task reds` pass. One drive covers it.

- [ ] **Cabin lock in VR.** With `vr.match_cabin_lock` on in VR, the cabin wheel still matches the rim.
- [ ] **Separate pedals and handbrake lever** (if you have them). Both open and work; unplug and replug one mid-drive: it's found again within a few seconds. The plugin log lists the game controllers once.

# VR dash HUD

From the per-car VR dash mounts (`feat/vr-dash-mounts`, 2026-12-04). See [Development](development.md#tuning-vr-dash-mounts). Mounting on the dash, the `vr.hud_*` offsets, the editor and per-car saves passed in VR.

- [ ] **Leaving the car** (in VR). The panel goes away when you get out.
- [ ] **Release build.** A release build shows no editor readout and ignores the numpad.
- [ ] **Motorcycle fallback** (in VR). On a motorcycle not in the table (anything but the Apollo), the panel sits just left of the bars at the quad's own size, not out past them.

# Telemetry out

From the telemetry export module (`crates/input/src/telemetry/`, `crates/plugin/src/tick/mod.rs`, 2026-12-03). Unit tested over loopback and verifiable standalone with `task probe:telemetry`. The Forza export, the `.drvp` v2 dump, its game-input capture and the first-drive scan passed in game on 0.4.0-alpha.0; the items below haven't been tried yet.

- [ ] **Bike wheels and slopes.** With `debug.telemetry_dump` or a Forza protocol on, ride a motorcycle: the front wheel shows on both front slots and the rear on both rear slots, none reading airborne while riding. Drive a car up a steady ramp: vertical speed and vertical g stay near 0.
- [ ] **Dump follow-up fixes.** With `general.enabled` off and the dump on, press the gearbox toggle key while driving: `Dryverpunk:GearboxToggle` doesn't appear in the decoded actions (the key doesn't act then). With a real Xbox pad plugged in mid-drive, the decoded XInput state shows the pad's buttons and sticks from the first connected frame.
- [ ] **Saved settings follow an update** (`v1/logic`, 2026-12-29; tried on a copy of a real `user.ini`). First start with this build: the RED4ext log lists the changes and the backup, the values on both Mod Settings pages are as before, and `user.ini` has `settings_version`. Change a setting: the version is still there. Start again: nothing about saved settings in the log.

# Slow curbs and hits

From `fix/curb-ffb` (GitHub #40, 2026-12-05). Slow curbs (front and rear) and slow pole hits passed in game (owner, 2026-12-05). See [Task 08.5](../tasks/08-ffb/08.5-road-suspension.md) and [Task 08.6](../tasks/08-ffb/08.6-impacts.md).

- [ ] **Light touches.** Brush a pole or wall at 2–3 km/h: a light thump; brushing it with one side also nudges the wheel toward that side. Drive through traffic and along a wall at speed: no steady buzz from scrapes you can't see.

# Wheel profiles

From the wheel support branch (`feat/wheel-support`, 2026-12-05): profiles in `crates/core/src/profile/`, the shifter with its own 1st gear button, the "first person" device-type fallback, and rev lights only for Logitech profiles. Unit tested; the G923's values are unchanged. See [Wheels](../using/hardware/wheels.md#profiles).

- [ ] **Shifter overrides.** Bind `wheel.shifter_reverse` to button 18 and leave `wheel.shifter_first_gear` at Profile: the debug window shows reverse 18 and 1st gear 12; bind 1st gear and it moves on its own.
- [ ] **7-gear shifter** (needs a reporter with one, such as a TH8A or HGP; 2026-12-29). Reverse and 1st bound, `wheel.shifter_gears` at 7: the 7th gate is 7th, reverse still reverse, and in an 8-gear car 1st from 7th at speed is 8th.
- [x] **G29 / G923 PlayStation**: verified on a G29 with the Driving Force Shifter ([#31](https://github.com/adam-huganir/dryverpunk/issues/31), game 2.5); the G923 PlayStation is untested. Profile `Logitech G29 / G923 PlayStation`; FFB pulls toward center; the Driving Force Shifter's reverse (18) and gears 1–6 (12–17) engage; the face buttons act as the Xbox buttons in the same place.
- [ ] **Moza base** (needs a reporter; Nexus R12 report). The base opens (it didn't before: its "first person" type was skipped) as `Moza wheel base (unverified)`. Check the force direction, which axes the pedals are on and whether they read released at the low end, and the paddles; with Pit House at 900°, the rim and the car's wheel turn together.

# Wheel load check

From [task 10's wheel load range](../tasks/10-wheel-physics.md#wheel-load-range) (2026-12-08): `plausible()` checks each wheel's load (0 to m·g) instead of the sum. Unit tested; the drives in game used the earlier 8 m·g limit on the sum.

- [ ] **Data holds under downforce.** On the Semimaru (or another car with a lot of downforce) past 65 km/h up to top speed, the wheel data stays: the CET debug window or the `.drvp` recording's `phys` stream shows chassis values, not the no-data path. It drops only in the air or mid-crash.
- [ ] **Landings.** After a jump, the wheel data comes back as the car lands.

# Manual gearbox: shifts without wheelspin

From [task 9](../tasks/09-manual-gearbox.md#paddle-shifting) (2026-12-07). Unit tested.

- [ ] **Paddle upshifts at full throttle.** The revs drop at each shift (as on the game's automatic) and the rear wheels don't spin up.
- [ ] **H-shifter upshift with the clutch, throttle held.** The engine doesn't stay on the limiter with a gear selected and the clutch in; on release the revs sit near the new gear's speed.
- [ ] **Downshift.** The throttle still raises the revs with the clutch in (the lower gear needs more), and the gear takes without a lurch.
- [ ] **Launch.** From a stop, revs and clutch as before: rev matching does nothing under 3 m/s.
- [ ] **No bog.** After an H-shifter upshift with the throttle held, the car pulls again without a pause (`gearbox.rev_match_ms` 150; 300 was the bog).
- [ ] **Over-rev guard** (`gearbox.over_rev_guard` on; it is off by default). 1st selected at motorway speed doesn't engage (status "too fast for this gear"); a paddle downshift at the limiter waits. A gear held to the limiter never drops out.
- [ ] **Menus.** With the manual gearbox on, the paddles change menu tabs, and the gear is the same after closing the menu. In slow motion (a dodge or Sandevistan while driving, if one can be had), the paddles still shift.
- [ ] **Toggle while driving.** Manual gearbox on at speed in 3rd: 3rd stays, and the next upshift is 4th. With the H-shifter resting in 5th (H-shifter only, or both): 3rd still stays until the lever moves.
- [ ] **H-shifter on entering a car.** Leave the lever in 3rd, get out and into another car: the gear is neutral until the lever moves; then 2nd on the lever gives 2nd.
- [ ] **Hard braking in gear.** Brake over 60% off the throttle from speed in a high gear without the clutch, easing the pedal on and off around 60%: the gear goes out once (status "clutch auto") and stays out until the brake is released; no flicker, on a car and on a motorcycle. The engine falls toward idle while it is out. On release with rev matching on, the revs rise (status "blip") and the gear comes back without dragging the driven wheels and without pushing the car forward.
- [ ] **Brake with the throttle held.** In gear at speed, hold the throttle and press the brake over 60% (left-foot braking): the gear stays in.
- [ ] **Downshift off the throttle, clutch pedal.** 3 → 2 at about 80 km/h with the throttle released. With the clutch held down the engine falls to idle and stays there (no blip). As the pedal comes up the gear goes in at once, with no wait and no "blip" or "waiting for the engine speed" in the status: a tug of engine braking, as the clutch let out on an idling engine. Then again with a throttle blip before the pedal comes up: a clean shift.
- [ ] **Downshift off the throttle, no clutch.** 3 → 2 at about 80 km/h with the throttle released, by paddle and by lever without the clutch. The revs rise toward the new gear's speed (status "blip", about 0.1 s) and the gear goes in with no lock of the driven wheels (no chirp, no sudden slowing) and no push forward. With strict clutch on, the paddle downshift does the same; the lever without the clutch gets no blip.
- [ ] **A blip that overshoots.** Paddle downshifts off the throttle where the status shows "blip" then "waiting for the engine speed" with the engine over the gear's speed: the gear goes in within about 0.1 s of the overshoot, never sitting in neutral for half a second.
- [ ] **Clutch held, throttle held.** In gear at speed, hold the clutch down and the throttle flat: after about half a second the engine revs freely to the limiter.
- [ ] **Out of reverse.** Creeping backward in R with no pedals, the up paddle gives neutral.
- [ ] **Paddle after the scanner.** Close the scanner with a paddle: no gear change.
- [ ] **H-shifter upshift without the clutch, throttle held.** The revs don't climb while the lever is between gears (the throttle is lifted for at most 0.5 s), and the rear wheels don't spin up as the next gear goes in. Left in neutral for longer, the throttle revs the engine again.
- [ ] **Free rev with the clutch pedal** (`gearbox.free_rev` on; it is off by default). Roll at speed, press the clutch with a gear selected, blip the throttle: the revs follow the throttle, and the gear goes back in smoothly. In neutral the game revs the engine itself, with or without the setting.
- [ ] **Blip on a downshift.** Downshift with a throttle blip, once with the clutch pedal and once without (throttle off, lever out, blip, lever in): the blip isn't cut either way.
- [ ] **Clutch at a low bite point.** With `gearbox.clutch_bite` at 0.05, the clutch pedal still counts as released when the foot comes off.
- [ ] **Motorcycle.** With **Shift with** on the H-shifter, a motorcycle still shifts with the paddles, and the lever does nothing on it.
- [ ] **Another car.** After 6th in one car, get into a 7-speed car and move the lever to "1" at speed: 1st (or refused), never 7th, until 6th has been in on this car.

# Manual gearbox: real stall

From [task 9](../tasks/09-manual-gearbox.md#real-stall) ([#57](https://github.com/adam-huganir/dryverpunk/issues/57), 2026-12-11). Unit tested. Ported onto 0.11.0 (binds, clutch slip, native reads) on 2026-12-17; the items after the throttle start are from that port.

- [ ] **A downshift saves a lug.** With the H-shifter, shift into a gear too high for the speed: the shudder starts. Shift down before it ends: the shudder stops and the lower gear pulls, with no start needed (log `engine saved (clutch, neutral or a gear that pulls)`).
- [ ] **The game's engine from the plugin.** Stalled, the game's engine goes off (sound, RPM, lights) after the shudder, and comes back once started, after switching the manual gearbox off, and in the next car. Now done by the plugin through `vehicle_actions.reds` instead of the CET mod.
- [ ] **Rolling with the engine off.** Stalled while moving, the car rolls on in neutral or with the clutch in, and in gear with the clutch out it doesn't roll freely.
- [ ] **Clutch slip death latches.** With `gearbox.clutch_slip`, let the clutch out slowly at idle until the engine dies: it stays off (`STALLED (the clutch held it down)`) until started, and the clutch in during the shudder saves it.

# Grip from the tires

From [08.1 version 4](../tasks/08-ffb/08.1-aligning-torque.md#version-4-grip-from-the-tires) (2026-12-05). Unit tested.

- [ ] **Normal corners keep their weight.** With `ffb.tire_peak_deg` at 12 and `ffb.tire_fade_deg` at 22, ordinary corners at city speed feel weighted, not light. The CET window's grip use stays well under 1.
- [ ] **Understeer goes light.** Too fast into a corner, the wheel goes light as the front tires push, before the car runs wide; turning more doesn't add weight. Compare a grippy car and a loose one: the loose one goes light sooner.

# Full steering lock switch

From the `steer.linear_lock` setting (2026-12-08, on by default; the crash it is for was seen on 2026-12-06). Unit tests only cover the settings page.

- [ ] **Off leaves the car alone.** With `steer.linear_lock` off, drive past 100 km/h: the plugin log has no `linear steering speed-taper compensation active` line, and the car's steering lock shrinks with speed as without Dryverpunk. Turn it on again while driving: the line appears and the lock is full again.
- [ ] **Crash check.** On a PC that shows the `Cyberpunk2077.exe+0x2FB6A8` crash: several drives with the setting off, accelerating hard as in the crashed sessions. No crash with it off and the crash back with it on points at the patch.

# .drvp v3 recordings

From the `.drvp` overhaul (released with the H-shifter handbrake gate in 0.6.0-alpha.0, 2026-12-10): one self-describing recording replaces the `DRVL` v2 file, the CET CSV and the device trace ([format](../design/drvp-format.md)). The per-drive recording, the device stream, the gearbox and model columns, the timing and the played cues passed in game (G923, 2.51, 2026-12-17).

- [ ] **Record key.** With `debug.telemetry_dump` off, press F6 in a car: the debug window's button reads "Stop recording" and the memory scan runs; press F6 again: the file closes and decodes. Stepping out also closes it.
- [ ] **CET stream.** The debug window's export telemetry pedals and wheel still move with a recording open. (The `cet` stream's blackboard and derived values passed, 2026-12-17; no text column was in it to check.)
- [ ] **Events.** Press Pause twice and the Mark bind (`debug.mark`, bind it first): the summary lists `marker` events and a `log` event for the FFB kill. (`setting` and `log` events passed, 2026-12-17.)
- [ ] **Cut short.** Kill the game mid-drive (Task Manager): the file decodes up to about the last second, and the summary says it was cut short.
- [ ] **Recordings section.** After a drive, the debug window shows the last recording's name and size (", recording" while one is open). **Show in folder** opens Explorer with it selected; **Make bug report zip** opens Explorer with `dryverpunk-report-<unix>.zip` selected, which Windows opens and holds the recording and the plugin log. With the game in exclusive fullscreen, note what happens.
- [ ] **Played cue on the same frame.** Drive through slides, bumps and shifts, then check `--stream frame`: each `ffb_played_<cue>` is at most its `ffb_<cue>` (the wall grind excepted: it plays at the wheelspin's level when that is higher; a cue no longer plays one frame after its level drops to 0), and `ffb_cue` changes on the same row as the cue levels. The wheel's vibration feels as before.
- [ ] **Frame time.** The plugin's frame-time cost (debug window status) with a recording open is about what it is without one.

# Effects from the wheels' own data

From [task 08.12](../tasks/08-ffb/08.12-tire-effects.md) (2026-12-07). Unit tested. A `.drvp` recording has each cue's level and each force.

- [ ] **Brake buzz.** Braking hard from 80 km/h: a buzz builds as the front tires start to slip (HUD cue "Brake slip"), and a slower pulse comes if a front wheel locks ("Wheels locked"). Gentle braking: nothing.
- [ ] **Wheelspin.** A launch at full throttle buzzes ("Wheelspin") and stops as the tires hook up. Gear changes at full throttle: does it still show on every shift, and do the recording's wheel speeds show the wheels really spinning?
- [ ] **Load.** Over a crest at speed the steering goes light and quiet; in a dip and under hard braking it gets heavier.
- [ ] **Heave.** A dip or a landing with the wheel straight: a short soft swell. Smooth road: nothing.
- [ ] **Flat tire.** Shoot out a front tire: a wobble that speeds up with the car, and a pull toward that side. A rear tire: a slower, softer wobble and no pull.
- [ ] **Wall grind.** Hold the car against a wall or a barrier with the steering: a rasp ("Wall grind"), a pull toward the wall, and the steering keeps its weight. Ends within about a second of steering away. No false grind in a long understeering corner or a drift.
- [ ] **Road thump.** A curb, a pothole and a speed bump each give a thud, stronger the harder the hit; a landing after a jump a strong one, and a small drop a light one. Smooth road: none. On sand and broken ground the thumps mustn't run together or cover the brake buzz, the lock-up pulse and the front buzz.
- [ ] **Road texture.** A fine buzz on asphalt at speed, clearly stronger on dirt, sand and grass, gone at a standstill. `ffb.fx.road` off: none.
- [ ] **Spin into a wall.** The steering stays light through the spin and against the wall, with the rasp; driving along a barrier it keeps its weight.
- [ ] **Crash.** A hard crash into traffic gives a strong thump.
- [ ] **Flat tire pull.** Stronger at speed and under braking than at 40 km/h; a rear flat shakes at a rate the wheel can show.
- [ ] **Counter-steer.** In a slide the rim turns into it by itself and goes quiet once caught; no pull in normal cornering (`ffb_counter_steer` 0 in a recording).
- [ ] **Torque steer.** A front- or all-wheel-drive car pulls under hard throttle with one front wheel on a loose surface; a rear-drive car never (`ffb_torque_steer` 0). Is the direction right?
- [ ] **Motorcycle.** The bars center harder with speed, go light in a wheelie, and the brake buzz, wheelspin and road thump play.
- [ ] **Load at speed.** Above 120 km/h in a car with downforce `out_load_factor` (the `ffb_model` stream) stays near 1.00 on a level road, rises under the brake and falls over a crest.
- [ ] **Hard landing.** A long jump (over 1 s in the air) thumps harder than a short one.
- [ ] **Recorded.** With a `.drvp` recording open, brake hard, grind a wall and slide: `--stream frame` has `ffb_brake`, `ffb_lockup` and `ffb_grind` rising with their cues and `ffb_counter_steer` in the slide.
