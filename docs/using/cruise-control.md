---
type: Guide
title: Cruise control
description: Cruise control on Dryverpunk's own throttle, its one button and settings, what cancels it, and the HUD and recording fields.
tags: [driving, gearbox, settings]
status: draft
---

# Cruise control

It acts on the throttle Dryverpunk sends the game, so the engine, the plugin's clutch, the manual gearbox and the force feedback see the same throttle as the car (`src/cruise.rs`; `cruise` in `plugin/src/tick/mod.rs`). Neither one brakes, as a real car's doesn't. One is on at a time: switching one on switches the other off.

## Binds (Controls, unset by default)

| Row | Key | Does |
| --- | --- | --- |
| Cruise control | `cruise.toggle` | One button. **Held half a second:** on at the current speed (at least **Cruise control lowest speed**, 30 km/h), also when it is on already. **Tapped:** back on at the last set speed, or off when it is on. |
| Cruise speed + / - | `cruise.up`, `cruise.down` | The set speed by **Cruise step** (1 km/h) a press; held, 5 km/h each half second |

## Cruise

It holds the set speed with the throttle only, from the pedal it had when it came on, so taking over doesn't jolt the car. Downhill it closes the throttle and the car may run faster. Pressing the throttle past what cruise gives drives the car while held; let go and cruise holds the set speed again.

**It switches off** on any of these, with the reason on the HUD (`Cruise off: brake`):

- the brake pedal past 5%;
- the clutch pedal past its bite (manual gearbox);
- the handbrake;
- the lever in neutral (manual gearbox);
- a stall or the engine off;
- an impact (the speed dropping faster than about 2 g);
- lugging: in gear with the engine under idle + 200 rpm (shift down);
- 5 km/h under its lowest speed;
- leaving the car, a menu or the pause.

With the manual gearbox the driver still shifts: the clutch switches cruise off, and a tap of the button brings it back after the shift.

## HUD, log and recordings

- The HUD's mode text ends `CRUISE 80`.
- Each change shows on the game's warning line for 3 s (`Cruise 80 km/h`, `Cruise off: clutch`) and is in the plugin log (`cruise: ...`).
- Recordings have `cruise_mode` (off, cruise), `cruise_target` (km/h) and `cruise_throttle` (the throttle it sends).

The controller is a proportional-integral one on the speed error (0.12 throttle per m/s, 0.05 per m/s per second), unit tested on a simple car model only. Driven 2026-12-20: it held 57.0 and 63.0 km/h flat and switched off on the brake.
