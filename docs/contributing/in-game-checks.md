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
- [ ] **Shifter overrides.** With `wheel.shifter_reverse_button` 18 and `wheel.shifter_first_gear_button` left at -1, the debug window shows reverse 18 and 1st gear 12; set 1st gear and it moves on its own.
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
- [ ] **H-shifter upshift without the clutch, throttle held.** The revs don't climb while the lever is between gears (the throttle is lifted for at most 0.5 s), and the rear wheels don't spin up as the next gear goes in. Left in neutral for longer, the throttle revs the engine again.
- [ ] **Free rev with the clutch pedal** (`gearbox.free_rev` on; it is off by default). Roll at speed, press the clutch with a gear selected, blip the throttle: the revs follow the throttle, and the gear goes back in smoothly. In neutral the game revs the engine itself, with or without the setting.
- [ ] **Blip with the clutch while the lift is in.** Downshift with the clutch pedal and a throttle blip: the blip isn't cut (the lift only acts without the clutch pedal).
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
- [ ] **Events.** Change a setting mid-drive, press Pause twice and the Mark key (`keys.mark`, bind it first): the summary lists `setting` and `marker` events, and `log` events for the plugin's log lines (the FFB kill).
- [ ] **Cut short.** Kill the game mid-drive (Task Manager): the file decodes up to about the last second, and the summary says it was cut short.
- [ ] **Gearbox and model.** With the manual gearbox on, shift through the gears, then `--stream frame` shows `gearbox_selected`, `gearbox_engaged` and `gearbox_game_engaged` following the shifts and `gearbox_status` reading as in the debug window; `--stream ffb_model` has rows with `chassis` 1 and the car's mass.
- [ ] **Timing.** The summary's Game Ticks gap matches the game's frame rate, and Device Ticks shows a tick gap near `1000 / ffb.device_rate` ms with 0 failed.
- [ ] **Recordings section.** After a drive, the debug window shows the last recording's name and size (", recording" while one is open). **Show in folder** opens Explorer with it selected; **Make bug report zip** opens Explorer with `dryverpunk-report-<unix>.zip` selected, which Windows opens and holds the recording and the plugin log. With the game in exclusive fullscreen, note what happens.
- [ ] **Played cue on the same frame.** Drive through slides, bumps and shifts, then check `--stream frame`: each `ffb_played_<cue>` is at most its `ffb_<cue>` (a cue no longer plays one frame after its level drops to 0), and `ffb_cue` changes on the same row as the cue levels. The wheel's vibration feels as before.
- [ ] **Frame time.** The plugin's frame-time cost (debug window status) with a recording open is about what it is without one.

# Effects from the wheels' own data

From [task 08.12](../tasks/08-ffb/08.12-tire-effects.md) (2026-12-07). Unit tested. With `debug.drive_log` on, the plugin log's `drive:` lines show each reading.

- [ ] **Brake buzz.** Braking hard from 80 km/h: a buzz builds as the front tires start to slip (HUD cue "Brake slip"), and a slower pulse comes if a front wheel locks ("Wheels locked"). Gentle braking: nothing.
- [ ] **Wheelspin.** A launch at full throttle buzzes ("Wheelspin") and stops as the tires hook up. Gear changes at full throttle: does it still show on every shift, and does the log's `gear:` line show the wheels really spinning?
- [ ] **Load.** Over a crest at speed the steering goes light and quiet; in a dip and under hard braking it gets heavier. `ffb.load_feel` 0: no change with the road's shape.
- [ ] **Heave.** A dip or a landing with the wheel straight: a short soft swell. Smooth road: nothing.
- [ ] **Flat tire.** Shoot out a front tire: a wobble that speeds up with the car, and a pull toward that side. A rear tire: a slower, softer wobble and no pull.
- [ ] **Wall grind.** Hold the car against a wall or a barrier with the steering: a rasp ("Wall grind"), a pull toward the wall, and the steering keeps its weight. Ends within about a second of steering away. No false grind in a long understeering corner or a drift.
- [ ] **Road thump.** A curb, a pothole and a speed bump each give a thud, stronger the harder the hit; a landing after a jump a strong one. Smooth road: none. The log's `bump:` lines name the wheel and the suspension speed.
- [ ] **Road texture.** A fine buzz on asphalt at speed, clearly stronger on dirt, sand and grass, gone at a standstill. `ffb.texture_feel` 0: only the light floor is left.
- [ ] **Spin into a wall.** The steering stays light through the spin and against the wall, with the rasp; driving along a barrier it keeps its weight.
- [ ] **Crash.** A hard crash into traffic gives a strong thump and an `impact:` line with the speed lost.
- [ ] **Flat tire pull.** Stronger at speed and under braking than at 40 km/h; a rear flat shakes at a rate the wheel can show.
- [ ] **Counter-steer.** In a slide the rim turns into it by itself and goes quiet once caught; no pull in normal cornering (`counter +0.00` on the `drive:` line).
- [ ] **Torque steer.** A front- or all-wheel-drive car pulls under hard throttle with one front wheel on a loose surface; a rear-drive car never (`torque steer +0.00`). Is the direction right?
- [ ] **Motorcycle.** The bars center harder with speed, go light in a wheelie, and the brake buzz, wheelspin and road thump play.
- [ ] **Shift kick and engine.** The kick is felt on a G29; the engine buzz is stronger on the throttle than off it.
- [ ] **Load at speed.** Above 120 km/h in a car with downforce the `drive:` line's `load` stays near 1.00 on a level road (with `downforce x…` over 1), rises under the brake and falls over a crest.
- [ ] **Hard landing.** A long jump (over 1 s in the air) thumps harder than a short one.
- [ ] **Grip window per car.** `car:` lines for three different cars: do their slip angle scales differ, and does the car with the larger scale wash out at a smaller front slip angle (the `drive:` lines' front slip where the car stops following the steering)? Then `ffb.tire_per_car` on.
- [ ] **Recorded.** With a `.drvp` recording open, brake hard, grind a wall and slide: `--stream frame` has `ffb_brake`, `ffb_lockup` and `ffb_grind` rising with their cues and `ffb_counter_steer` in the slide; `ffb_hz_wheelspin` reads 45 while the wheels are read.
- [ ] **Drive log.** The log has a `car:` line with the car's name, `drive:` lines twice a second, `wheel 0..3:` lines every two seconds, and a `gear:` pair on each shift. With `debug.drive_log` off: none of them.
