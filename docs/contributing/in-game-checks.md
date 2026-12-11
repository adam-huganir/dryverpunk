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

# Manual gearbox: real stall

From [task 9](../tasks/09-manual-gearbox.md#real-stall) ([#57](https://github.com/adam-huganir/dryverpunk/issues/57), 2026-12-11). Unit tested.

- [ ] **Saved by the clutch.** Pull away in 3rd without the clutch, and press the clutch (or pick neutral) while the shudder plays: the shudder stops and the engine runs (no start needed; status `STALLING (...)` until then). The same for a shift without the clutch with strict clutch. Wait out the shudder instead: it's stalled, and the game's engine turns off only then. The log (`task plugin:log`) shows `engine stalling (...)`, then `engine saved by the clutch or neutral` or `engine off (...)`.
- [ ] **Lug stall latches.** Pull away in 3rd without the clutch: the rim shudders (a slow sawtooth) for about a second, then goes quiet; the status reads `STALLED (too slow for the gear): clutch in or neutral, then start`. Shifting to 1st doesn't restart it, and the throttle does nothing.
- [ ] **Start with the dial.** Clutch in (or neutral), turn the G923's dial one click clockwise: the crank (a faster, lighter sawtooth) plays for about 0.5 s, then the engine runs and 1st pulls away. A single quick click is enough.
- [ ] **Sawtooth on the wheel.** The stall shudder and the crank feel like the probe's `saw@0.3:5hz` and `saw@0.2:8hz`, the rev limiter shudder is a sawtooth too (18 Hz), and the other cues (road, engine buzz) still play their sine after them, with no sawtooth left running.
- [ ] **First pull to the right.** Each stall, crank and rev-limiter shudder starts with a pull to the right (`Cue::first_pull`); the road and engine buzz don't knock when they come in.
- [ ] **Start needs the clutch** (strict clutch on). In gear with the clutch out, the dial does nothing. Letting the clutch out while it cranks stops the starter.
- [ ] **The game's engine.** While stalled, the game's engine is off (sound, RPM, dash) and the car rolls freely; once started, the throttle drives again. Switching the manual gearbox off while stalled turns the engine back on. If `TurnEngineOn` fails, the CET window shows the error.
- [ ] **Wrong way.** Roll backward down a slope over 1 m/s, select 1st and let the clutch out: the engine stalls, and the car isn't pulled forward. R rolling forward does the same.
- [ ] **Strict clutch shift.** With `gearbox.strict_clutch` (and `gearbox.clutch_to_shift` off), shift 3rd to 4th with the H-shifter without the clutch: the engine stalls with the stall shudder (no grind buzz), status `STALLED (shifted without the clutch)`. With the clutch, or a quick dip just before the lever arrives, it shifts. With revs that fit (rolling in neutral, blip the throttle to the next gear's revs, then slot it in without the clutch) it shifts too, with or without strict clutch. The paddles still shift without it.
- [ ] **Strict clutch stop.** With `gearbox.strict_clutch`, brake to a stop in gear without the clutch: it stalls, the brake holds the car, and it stays stalled after letting go of the brake.
- [ ] **Alt-tab and cars.** Alt-tab while stalled: still stalled on return. Get out and back in, or into another car: the engine runs.
- [ ] **Throttle start** (a wheel whose profile has no start button, such as a G29, with `keys.engine_start` unbound). With the clutch in, the throttle past half starts the engine.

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
