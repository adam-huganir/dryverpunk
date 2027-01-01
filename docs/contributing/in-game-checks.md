---
type: Checklist
title: In-game checks pending
description: Unverified changes waiting for an in-game drive.
tags: [testing, checklist, in-game]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-03
---

Remove items once verified in game.

# Core rewrite & new gearbox (`v1/logic`)

- [ ] **Shared logic crate:** Direct steering + `steer.curve`, autodrive rim follow, VR cabin match, car `Spec` (car & bike), FFB + `.drvp` decode (`car.spec`), and `memscan` gear ranking.
- [ ] **New gearbox:** Car switch & toggling manual off restores automatic; 5-gear car (shifter 6th = 5th); paddle over-rev refusal; strict-clutch throttle start (no start bind) & `vehicle.engine` ignition; HUD states (`STALLED`/`STARTING`/`OFF`/`STRICT`/`CLUTCH`/`SPEED`/`ROLLING` + "Gear refused" cue); parking brake latch/hill hold/release; hill start assist; clutch slip pull-away/choke; PRND handbrake stops creep; alt-tab/menu/autodrive handoff; `dash_speed` matches speedometer; saved settings migration on first start.
- [ ] **Over-rev guard** (`gearbox.over_rev_guard` on; off by default): the lever into 1st at motorway speed is refused.
- [ ] **Game forced braking & PRND brake/creep:** Dogtown border scan and El Capitan drop-off stop cleanly with no surge-and-slam fight (`game_force_braking` flips true in `.drvp`); PRND D/R low-speed braking never shifts into the opposite gear, and the car stops without 1st pushing against the brake; N at speed coasts freely, and D with throttle picks the right gear again; a pad or keyboard drives normally with no wheel connected; engine shut-off stops PRND creep.

- [ ] **Autodrive takeover:** Gas, brake and handbrake each switch it off, PRND goes on in D and manual in the game's gear; it never switches off by itself; a pedal held since before it started doesn't; the arrival braking ends on a pedal; a Delamain ride is untouched.
- [ ] **Autodrive arrival:** The car ends in P (PRND), neutral with the parking brake (manual) or with the parking brake (the game's automatic), engine running, no stall with strict clutch; switching autodrive off yourself at a red light doesn't park; starting it from a parked car works.
- [ ] **Getting into a standing car:** It is parked on a slope, also a motorcycle and with the lever resting in a gear; a pad's or the keyboard's throttle releases the parking brake; a rolling car isn't parked; leaving the car lets go of the handbrake.

# Game builds & plumbing

- [ ] **Game 2.50 & unknown patch:** Confirm 2.50 still matches (`game code matches 2.50`) and an unknown build disables cleanly.
- [ ] **Direct memory writes & controller open:** Gearbox/taper writes work without `WriteProcessMemory`; wheel + external handbrake open reliably across launches; handbrake lever does nothing on foot or in menus.
- [ ] **Redscript:** `pad.*` binds work on redscript 1.0.6; HUD matches on 0.5.32.

# Controls, FFB, VR & hardware

- [ ] **Cruise control:** The game's automatic without PRND; no speed to resume in another car; messages with the HUD hidden, and 3 digits fit under the gear; hills and fast cars without throttle twitch; **Faster** stops at the car's top speed.
- [ ] **`physics.uphill_assist` off:** The car rolls back in neutral on a slope; traffic still gets up the city's ramps.
- [ ] **Other driving mods:** With Authentic Shift, a car it tunes logs one `other mod:` line; without it, none.
- [ ] **Car controls:** Crystal dome (armored car), police lights/siren, reverse lights in manual R, and EVS coexistence.
- [ ] **Binds & gestures:** Rebinding/unsetting `pad.*`, HUD/strict-clutch toggles, `vehicle.*` actions, dial click latching, multi-device binds (unplug/replug), sequential shifter, timeout/page close without freezing.
- [ ] **FFB & direct drive:** G923 soft-lock damper (`ffb.soft_lock` 1 vs 0.5), `ffb.parking_weight` (0/1/2), direct-drive base (no center notch/lock snap), tire-grip v4 understeer lightening (`ffb.tire_peak_deg`/`fade_deg`), light wall/pole brushes, wheel load check under high downforce (Semimaru) & landings.
- [ ] **Wheelspin buzz:** On a motorcycle; in a burnout from a stop, in reverse and while rolling back down a hill.
- [ ] **Vibrations:** Wheelspin, rear slides, the brake buzz, the engine buzz and gear shifts are strong enough but not too strong, and none pulls the wheel to one side; a thump is felt through them.
- [ ] **Bumps:** A curb, a pothole and a joint thump by size, also at walking pace and from a rear wheel; a smooth road stays quiet, and no bump beats a crash.
- [ ] **Road texture:** Dirt, grass and sand buzz clearly, higher in pitch the faster you go; asphalt leaves the engine buzz alone, and bumps still come through on dirt.
- [ ] **Hits on the roof:** Sliding into something on the roof or side thumps.
- [ ] **Big hits:** A high-speed crash rattles and thumps and a long fall thumps, each harder than a slow hit or a small jump; crashes are strong enough at the default **Master gain**, and softer with less.
- [ ] **`steer.linear_lock` off:** Speed-taper stays inactive; verify crash behavior on affected systems; toggling `general.enabled` cleanly restores vanilla steering.
- [ ] **VR:** Mid-drive wheel unplug/replug; `vr.match_cabin_lock` with autodrive handoff; leaving car despawns dash HUD; release build hides numpad editor; unlisted motorcycle fallback position; 600-frame flat HUD fallback.
- [ ] **Hardware:** 7-gear H-shifter (`wheel.shifter_gears = 7`), Moza base force sign/axes/paddles, separate USB pedals.
- [ ] **Recordings & telemetry:** Bike wheel slots & ramp vertical speed/g; F6 manual record/stop, Mark/Pause events, crash-truncated decode, CET Recordings buttons (fullscreen behavior), frame-time cost.
