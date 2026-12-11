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
- [ ] **CSV `maxWheelTurnDeg`.** Record with F6 at highway speed. The `maxWheelTurnDeg` column should stay at the car's own value and not change with speed.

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

- [ ] **Data holds under downforce.** On the Semimaru (or another car with a lot of downforce) past 65 km/h up to top speed, the wheel data stays: the CET debug window or the CSV shows chassis values, not the no-data path. It drops only in the air or mid-crash.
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

# H-shifter handbrake gate

From `feat/h-shifter-handbrake` ([#56](https://github.com/adam-huganir/dryverpunk/issues/56), 2026-12-10). Unit tested (`input/handbrake_bind.rs`) and `task reds`. An earlier version (an Int row for the H-shifter's gate) passed in game: setting the gate from the row, cancelling with a second click, setting it back and the slider not starting to listen. See [Settings](../using/settings.md) and [Input mappings](../using/input-mappings.md).

- [ ] **The row.** Passed (owner, 2026-12-10): `Unset (Click to bind)`, binding from a click, middle click to unset, Restore Defaults unsets, a letter key binds as `Key: Q` with no `q` typed after it, and a click on the label listens too. Still to see: click it, leave the page and drive: after 30 s the bind pulls again. From the main menu too (the log line `handbrake bind row: ...` says whether the plugin saw the input).
- [ ] **Pull and release.** Bound to 4th: driving, the lever in 4th holds the handbrake (the car slides or holds on a slope, the HUD shows it), neutral and every other gate release it.
- [ ] **Gears.** Bound to an H-shifter gate, with the manual gearbox on and **Shift with** on H-shifter or both: the lever chooses no gears and the paddles shift; the CET Dryverpunk window says `Gearbox: manual (paddles)` and `H-shifter handbrake gate: D-input: 15`. Unset: the H-shifter shifts as before. With the manual gearbox off, the game's automatic drives.
- [ ] **Gates only.** Click the row, then press a key, a wheel button that isn't a gate (a face button) or a real gamepad's button: the row keeps listening and doesn't take it. Passed (owner, 2026-12-10), and so did the prompt: while listening, the row's label reads "Move the H-shifter into the gate", and it goes back to "H-shifter handbrake gate" once a gate is taken or on a second click.
- [ ] **On foot and in menus.** Leave the lever in the bound gate, get out: V doesn't jump or keep A held. Open the pause menu or the map while driving with it held: nothing is selected by itself. Get into a car with the lever in the gate: the handbrake is on until the lever leaves it.
