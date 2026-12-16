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

# Wheel angular velocity and drive flags

From [#82](https://github.com/adam-huganir/dryverpunk/issues/82) item 4 (`plugin/src/game/wheel_phys.rs`, `src/car.rs`, 2026-12-15). Unit tested; not driven in game yet.

- [ ] **`wheelCount` and `angularVel` in `.drvp` `phys` stream.** Record with F6 on a car (forward, reverse, wheelspin, braking) and a motorcycle: confirm `wheelCount` reads `4` on cars and `2` on bikes, and check `w0..w3 angularVel * tireRadius` against `w0..w3 groundSpeed?` (note sign convention forward vs reverse and behavior during wheelspin/braking).

# Native full steering lock (`maxWheelTurnDeg`)

From [#82](https://github.com/adam-huganir/dryverpunk/issues/82) item 3 (`plugin/src/game/wheel_phys.rs`, 2026-12-15; replaces `Dryverpunk_SetMaxWheelTurn`). Unit tested; not driven in game yet.

- [ ] **Matches TweakDB (car and motorcycle).** Drive a car and a motorcycle with `steer.linear_lock` on (including at highway speed) and record with F6: `CarMetadata.max_wheel_turn_deg`, `Hud::FullLockDeg` and `phys` stream `maxWheelTurnDeg` all hold the vehicle's own TweakDB lock (not the speed-taper compensated value).
- [ ] **Autodrive follow.** Enable autodrive in direct mode: the rim follows the front tires smoothly without jumping when autodrive turns on or off.

# Native transmission gear table and live gear

From [#82](https://github.com/adam-huganir/dryverpunk/issues/82) item 2 (`plugin/src/game/transmission.rs`, 2026-12-15; replaces `cet/dryverpunk/gearbox.lua`, the five `Dryverpunk_SetGear*` natives, and primary blackboard `GearValue` reads). Unit tested; not driven in game yet.

- [ ] **No fallback warning (car and motorcycle).** Drive a car and a motorcycle: the plugin log has no `transmission state at [vehicle+0xBC8] unreadable` warning, and the `gear table:` log line matches the car's TweakDB gear table in CET's Drive model section (`minSpeed`, `maxSpeed`, `minEngineRPM`, `maxEngineRPM`).
- [ ] **Manual gearbox and shift adoption.** With `gearbox.manual` on, H-shifter, paddles, stalls, high gears (>6 forward gears if driving a 7-speed car), rev matching and over-rev guard work as before; toggling `gearbox.manual` on while moving adopts the current forward gear cleanly.
- [ ] **Automatic-mode consumers.** With `gearbox.manual` off, HUD gear readout (`N`/`R`/`1`..), rev-light per-gear shift points, FFB shift kick and `.drvp` metadata (`gear_count`, `gear_min_speeds_mps`, `gear_max_speeds_mps`, `gear_max_rpms`) all populate and match the car.
- [ ] **Works without CET gear push.** Manual gearbox, rev lights and HUD gear no longer depend on CET pushing the gear table (confirm no Lua errors in CET console after removing `gearbox.lua`).

# Native engine RPM and RPM range

From [#82](https://github.com/adam-huganir/dryverpunk/issues/82) item 1 (`plugin/src/game/engine.rs`, 2026-12-15; replaces `Dryverpunk_SetRpmRange` and blackboard `RPMValue`). Unit tested; not driven in game yet.

- [ ] **No fallback warning (car and motorcycle).** Drive a car and a motorcycle: the plugin log has no `engine state at [vehicle+0xBD0] unreadable` warning, and the `gear table:` log line shows the car's real `minRPM` and `maxRPM` (not the 800–9,000 fallback).
- [ ] **RPM matches blackboard.** Record with F6 and compare `frame` stream `rpm` against `cet` stream `bb RPMValue`: they track together from idle to redline, with `frame` `rpm` responding without smoothing lag.
- [ ] **Engine off.** Turn the engine off (Vehicle bind or sitting in an unstarted car): HUD tachometer, rev lights and engine buzz drop to 0/off.
- [ ] **Consumers work.** HUD tachometer, rev lights, FFB engine buzz and manual-gearbox rev matching / blip all behave cleanly.

# Per-vehicle manual gearbox hook

From the `Transmission::ChangeGear` hook (`plugin/src/game/gear_hook.rs`, 2026-12-15; replaces global `Vehicle/BlockChangeGear`, [task 9](../tasks/09-manual-gearbox.md)). Unit tested and verified in 2.50 and 2.51 address libraries; not driven in game yet.

- [ ] **Hook installs cleanly.** On launch the plugin log shows `hooked Transmission::ChangeGear at 0x...` and the debug overlay's `gearbox` line shows `gear hook on  blocked N` with `N` climbing while driving in manual mode.
- [ ] **Manual shifting unchanged on V's car and motorcycle.** With `gearbox.manual` on, H-shifter, paddles, neutral, reverse, rev matching and standstill hold work with no automatic shift surges; toggling `gearbox.manual` off mid-drive hands shifting cleanly back to the automatic.
- [ ] **NPC cars move in races.** With `gearbox.manual` on, start a race (e.g. *The Beast in Me*): opponent cars launch from the starting line and shift through gears normally while V's car stays manual.
- [ ] **Passenger scenes move.** With `gearbox.manual` on, ride as a passenger in an NPC-driven car: the NPC car pulls away and shifts normally.

# Game 2.51

From [#76](https://github.com/adam-huganir/dryverpunk/pull/76) and the offsets module (2026-12-14): one plugin for 2.50 and 2.51, picked by the exe version ([Memory layout](../internals/memory-layout.md#game-builds)). 2.51's steering taper addresses were read from the exe; every other offset is 2.50's, unchecked on 2.51. Needs redscript with 2.51 support to launch modded.

- [ ] **Build picked.** On 2.51 the plugin log has no `isn't a game version Dryverpunk knows` line, and the first drive logs `steering speed-taper: game code matches 2.51`.
- [ ] **Inputs.** Direct mode drives the car: steering, throttle and brake (`+0x264`…`+0x278`).
- [ ] **Steering taper.** With **Full steering lock at speed** on, the front wheels keep their full lock past 100 km/h, and the plugin log has `linear steering speed-taper compensation active`.
- [ ] **Physics.** The plugin log has no `physics pointers found at` or `no rigid body` line; a `.drvp` recording's `phys` stream has the mass, the four loads summing to m·g at a stop, the steering angles following the wheel and the surfaces as names.
- [ ] **Transmission.** A memory scan with gear changes (`task memscan -- --ref gear`) still puts the gear at `[+0xBC8]+0x1C4`; then the manual gearbox shifts and PRND drives.
- [ ] **Still fine on 2.50.** The same plugin on 2.50: `game code matches 2.50`, and driving, steering taper, gearbox and FFB as before.
- [ ] **Unknown game version.** On the next game patch, before Dryverpunk knows it: the game starts, the plugin log and the status box say `isn't a game version Dryverpunk knows ... driving is off`, and the car drives on the game's own input.

# Car controls

From [task 14](../tasks/14-car-controls.md) (2026-12-12). The other binds of task 14 and task 15 passed in game on 2026-12-12.

- [ ] **Crystal dome and police.** The crystal dome toggles on an armored car and says `no crystal dome` elsewhere; police lights and siren on a police car.
- [ ] **Reverse lights.** With the manual gearbox in R, do the reverse lights come on before the car moves backward? (No code yet: the engine drives them.)
- [ ] **With EVS installed.** The plugin log notes EVS on the first Vehicle bind; the binds not named on [Input mappings](../using/input-mappings.md#vehicle-binds) still work.

# FFB on direct-drive wheels

From [#72](https://github.com/adam-huganir/dryverpunk/issues/72) (2026-12-12): the minimum force per wheel profile, a wider centering curve, the parking weight and a soft-lock wall with a damper ([08.2](../tasks/08-ffb/08.2-centering.md), [08.3](../tasks/08-ffb/08.3-damping-friction.md), [08.4](../tasks/08-ffb/08.4-soft-lock.md), [08.9](../tasks/08-ffb/08.9-output-shaping.md)). Unit tests only.

- [ ] **G923 center.** With `wheel.custom_min_force` off (the profile's 0.04), on a straight at 20–30 m/s: the wheel still returns to center when let go, without a lazy drift or a swing (the centering now saturates at 90° instead of 40°). If it's lazy, try `ffb.centering` 1.5.
- [ ] **G923 soft lock.** Stopped and at speed, turn past the steering range: as firm as before (the 10° wall) but without a bounce, and let go it returns inside the range without a throw. Compare `ffb.soft_lock` 1 and 0.5.
- [ ] **Parking weight.** Stopped, compare `ffb.parking_weight` 0, 1 and 2: heavier each step, no stick or chatter at rest, and the same feel once rolling past 10 m/s.
- [ ] **Direct-drive base** (Moza or other, with `wheel.custom_min_force` off: the profile's 0): no notch at center while driving, no snap at full lock when stopped, and the parking weight raises the weight when stopped.

# Bindable actions

From [task 13](../tasks/13-bindable-actions.md) (2026-12-11): the game's pad actions as Game actions binds, the HUD and strict clutch toggles, and latched button pulses. Unit tests and a redscript compile pass only.

- [ ] **Defaults unchanged.** On the G923 with every Game actions row at Profile: X honks, D-pad left lights, B held exits, the Xbox button the radio, LS autodrive, and A, B and the D-pad still work in menus.
- [ ] **Rebinding.** Bind **X button** to another wheel button or a key: it honks, and wheel X no longer does. Unset **B button**: wheel B does nothing, in menus too. Binding B on any row no longer goes back a screen while listening.
- [ ] **Toggles.** **HUD on/off** shows and hides the HUD once per press; **Strict clutch on/off** flips it with the manual gearbox on (plugin log `strict clutch on/off`) and does nothing with it off.
- [ ] **Vehicle binds.** Bind each Vehicle row (unset the matching Game actions row first, for X, D-pad left and RB) and drive: Engine on/off stops and starts the engine; Horn sounds while held and stops on release (and when opening a menu while holding it); Headlights steps off, on, high beams; High beams flips between high and normal (the plugin log names the mode reached, and the dashboard's light icon is full for high beams, half for on; the first try looked the same as on, in one car); each blinker and the hazards flash about 1.4 times a second and stop again, one set at a time, and stop when leaving the car; Interior and Utility light toggle (utility only on cars that have one); Radio on/off and Next station work. The plugin log says `vehicle action: ...` for each.
- [ ] **Dial clicks.** Bind a toggle to the G923's dial turn (button 20 or 21): each click toggles once, quick clicks included.

# Device binds

From [task 12](../tasks/12-device-binds.md) (2026-12-11): every override, the handbrake lever, the pedals and the actions are binds set by pressing the input ([Binds](../using/settings.md#binds)). Unit tests and a redscript compile pass only.

- [ ] **G923 unchanged.** With every bind at its default, on the G923: steering, pedals, H-shifter, paddles, the handbrake button, + and − behave as before; the debug window's **Wheel mapping** shows `steering X+, throttle Y-, brake Rz-, clutch slider 0-`.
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
- [ ] **Recorded `maxWheelTurnDeg`.** Record with F6 at highway speed. The `phys` stream's `maxWheelTurnDeg` channel (`task telemetry:decode -- --format csv --stream phys`) should stay at the car's own value and not change with speed.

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

From the telemetry export module (`src/telemetry_export/`, `plugin/src/tick/mod.rs`, 2026-12-03). Unit tested over loopback and verifiable standalone with `task probe:telemetry`. The Forza export, the `.drvp` v2 dump, its game-input capture and the first-drive scan passed in game on 0.4.0-alpha.0; the items below haven't been tried yet.

- [ ] **Bike wheels and slopes.** With `debug.telemetry_dump` or a Forza protocol on, ride a motorcycle: the front wheel shows on both front slots and the rear on both rear slots, none reading airborne while riding. Drive a car up a steady ramp: vertical speed and vertical g stay near 0.
- [ ] **Dump follow-up fixes.** With `general.enabled` off and the dump on, press the gearbox toggle key while driving: `Dryverpunk:GearboxToggle` doesn't appear in the decoded actions (the key doesn't act then). With a real Xbox pad plugged in mid-drive, the decoded XInput state shows the pad's buttons and sticks from the first connected frame.
- [ ] **Legacy `user.ini` warning and `.bak` backup.** Launch once with a pre-split `red4ext/plugins/mod_settings/user.ini`: verify `user.ini.dryverpunk.bak` is created, the plugin log and CET Dryverpunk window show the warning, and loading a save shows the HUD notification. Launch again without changing anything: the backup isn't overwritten, there's no warning or notification, and the log notes the leftover keys. Note whether clicking **Defaults** on both pages removes the old keys from `user.ini` (unknown whether Mod Settings prunes them).

# Slow curbs and hits

From `fix/curb-ffb` (GitHub #40, 2026-12-05). Slow curbs (front and rear) and slow pole hits passed in game (owner, 2026-12-05). See [Task 08.5](../tasks/08-ffb/08.5-road-suspension.md) and [Task 08.6](../tasks/08-ffb/08.6-impacts.md).

- [ ] **Light touches.** Brush a pole or wall at 2–3 km/h: a light thump; brushing it with one side also nudges the wheel toward that side. Drive through traffic and along a wall at speed: no steady buzz from scrapes you can't see.

# Wheel profiles

From the wheel support branch (`feat/wheel-support`, 2026-12-05): profiles in `src/profile/`, the shifter with its own 1st gear button, the "first person" device-type fallback, and rev lights only for Logitech profiles. Unit tested; the G923's values are unchanged. See [Wheels](../using/hardware/wheels.md#profiles).

- [ ] **G923 regression.** On the G923: the plugin log says `profile Logitech G923` without "(unverified)", and the CET Dryverpunk debug window's **Wheel mapping** shows shifter reverse 11 and 1st gear 12. Reverse and gears 1–6 all engage with the manual gearbox, the paddles shift, + and − toggle FFB and the gearbox, the rev lights work, and FFB centers. `task probe -- --list` shows `type=0x16` for the wheel.
- [ ] **Shifter overrides.** Bind `wheel.shifter_reverse` to button 18 and leave `wheel.shifter_first_gear` at Profile: the debug window shows reverse 18 and 1st gear 12; bind 1st gear and it moves on its own.
- [ ] **G29 / G923 PlayStation** (needs a reporter). Profile `Logitech G29 / G923 PlayStation (unverified)`; FFB pulls toward center (the force sign is the G923's, a guess); the Driving Force Shifter's reverse (18) and gears 1–6 (12–17) engage; the face buttons act as the Xbox buttons in the same place.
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
- [ ] **Over-rev ceiling.** Over-rev guard off: 1st at about 1.3 times its top speed goes in and sits on the limiter; at twice its top speed (motorway speed) it stays out with "too fast for this gear", by lever and by paddle.
- [ ] **Out of reverse.** Creeping backward in R with no pedals, the up paddle gives neutral.
- [ ] **Paddle after the scanner.** Close the scanner with a paddle: no gear change.
- [ ] **H-shifter upshift without the clutch, throttle held.** The revs don't climb while the lever is between gears (the throttle is lifted for at most 0.5 s), and the rear wheels don't spin up as the next gear goes in. Left in neutral for longer, the throttle revs the engine again.
- [ ] **Free rev with the clutch pedal** (`gearbox.free_rev` on; it is off by default). Roll at speed, press the clutch with a gear selected, blip the throttle: the revs follow the throttle, and the gear goes back in smoothly. In neutral the game revs the engine itself, with or without the setting.
- [ ] **Blip on a downshift.** Downshift with a throttle blip, once with the clutch pedal and once without (throttle off, lever out, blip, lever in): the blip isn't cut either way.
- [ ] **Clutch at a low bite point.** With `gearbox.clutch_bite` at 0.05, the clutch pedal still counts as released when the foot comes off.
- [ ] **Motorcycle.** With **Shift with** on the H-shifter, a motorcycle still shifts with the paddles, and the lever does nothing on it.
- [ ] **Another car.** After 6th in one car, get into a 7-speed car and move the lever to "1" at speed: 1st (or refused), never 7th, until 6th has been in on this car.

# Grip from the tires

From [08.1 version 4](../tasks/08-ffb/08.1-aligning-torque.md#version-4-grip-from-the-tires) (2026-12-05). Unit tested.

- [ ] **Normal corners keep their weight.** With `ffb.tire_peak_deg` at 12 and `ffb.tire_fade_deg` at 22, ordinary corners at city speed feel weighted, not light. The CET window's grip use stays well under 1.
- [ ] **Understeer goes light.** Too fast into a corner, the wheel goes light as the front tires push, before the car runs wide; turning more doesn't add weight. Compare a grippy car and a loose one: the loose one goes light sooner.

# Full steering lock switch

From the `steer.linear_lock` setting (2026-12-08, on by default; the crash it is for was seen on 2026-12-06). Unit tests only cover the settings page.

- [ ] **Off leaves the car alone.** With `steer.linear_lock` off, drive past 100 km/h: the plugin log has no `linear steering speed-taper compensation active` line, and the car's steering lock shrinks with speed as without Dryverpunk. Turn it on again while driving: the line appears and the lock is full again.
- [ ] **Crash check.** On a PC that shows the `Cyberpunk2077.exe+0x2FB6A8` crash: several drives with the setting off, accelerating hard as in the crashed sessions. No crash with it off and the crash back with it on points at the patch.

# .drvp v3 recordings

From the `.drvp` overhaul (released with the H-shifter handbrake gate in 0.6.0-alpha.0, 2026-12-10): one self-describing recording replaces the `DRVL` v2 file, the CET CSV and the device trace ([format](../design/drvp-format.md)). Unit tests, a Rust-written fixture the Python decoder reads, and the telemetry probe only.

- [ ] **Per-drive recording.** With `debug.enabled` and `debug.telemetry_dump` on, drive about two minutes and step out. The plugin log has `telemetry dump saved (... 0 dropped ...)`, and `task telemetry:decode` lists the `frame`, `phys`, `device` and `cet` streams with rows. Note the file's bytes per second on the [format page](../design/drvp-format.md#size).
- [ ] **Record key.** With `debug.telemetry_dump` off, press F6 in a car: the debug window's button reads "Stop recording" and the memory scan runs; press F6 again: the file closes and decodes. Stepping out also closes it.
- [ ] **Device stream.** Turn the rim fast: the `device` stream (`--stream device`) has rows at the device rate (`ffb.device_rate`, 500/s by default) through the turn.
- [ ] **CET stream.** The `cet` stream has the blackboard and derived values (`bb SpeedValue`, `forward speed`...), and its text columns decode as text. The debug window's export telemetry pedals and wheel still move.
- [ ] **Events.** Change a setting mid-drive, press Pause twice and the Mark bind (`debug.mark`, bind it first): the summary lists `setting` and `marker` events, and `log` events for the plugin's log lines (the FFB kill).
- [ ] **Cut short.** Kill the game mid-drive (Task Manager): the file decodes up to about the last second, and the summary says it was cut short.
- [ ] **Gearbox and model.** With the manual gearbox on, shift through the gears, then `--stream frame` shows `gearbox_selected`, `gearbox_engaged` and `gearbox_game_engaged` following the shifts and `gearbox_status` reading as in the debug window; `--stream ffb_model` has rows with `chassis` 1 and the car's mass.
- [ ] **Timing.** The summary's Game Ticks gap matches the game's frame rate, and Device Ticks shows a tick gap near `1000 / ffb.device_rate` ms with 0 failed.
- [ ] **Recordings section.** After a drive, the debug window shows the last recording's name and size (", recording" while one is open). **Show in folder** opens Explorer with it selected; **Make bug report zip** opens Explorer with `dryverpunk-report-<unix>.zip` selected, which Windows opens and holds the recording and the plugin log. With the game in exclusive fullscreen, note what happens.
- [ ] **Played cue on the same frame.** Drive through slides, bumps and shifts, then check `--stream frame`: each `ffb_played_<cue>` is at most its `ffb_<cue>` (a cue no longer plays one frame after its level drops to 0), and `ffb_cue` changes on the same row as the cue levels. The wheel's vibration feels as before.
- [ ] **Frame time.** The plugin's frame-time cost (debug window status) with a recording open is about what it is without one.
