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
- [ ] **Braking cues:** Light braking is quiet; the buzz comes near the grip limit and fades before a stop; a locked front wheel pulses; no pulse at the end of a plain hard stop.
- [ ] **Wheelspin buzz:** Plays on hard launches and burnouts, stays quiet at full throttle with grip, and doesn't hide the slide rumble; also on a motorcycle.
- [ ] **Flat tire:** A flat front left pulls left and a front right pulls right, more under the brake; the wobble follows the speed; a rear flat only wobbles, and weaker.
- [ ] **`steer.linear_lock` off:** Speed-taper stays inactive; verify crash behavior on affected systems; toggling `general.enabled` cleanly restores vanilla steering.
- [ ] **VR:** Mid-drive wheel unplug/replug; `vr.match_cabin_lock` with autodrive handoff; leaving car despawns dash HUD; release build hides numpad editor; unlisted motorcycle fallback position; 600-frame flat HUD fallback.
- [ ] **Hardware:** 7-gear H-shifter (`wheel.shifter_gears = 7`), Moza base force sign/axes/paddles, separate USB pedals.
- [ ] **Recordings & telemetry:** Bike wheel slots & ramp vertical speed/g; F6 manual record/stop, Mark/Pause events, crash-truncated decode, CET Recordings buttons (fullscreen behavior), frame-time cost.
