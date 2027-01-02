---
type: Model Spec
title: FFB mixer
description: Tracks, envelopes and how they share the motor, and the bench to tune them on.
tags: [ffb, mixer, tuning]
status: draft
generated:
  by: claude-code/claude-opus-5-6
  at: 2026-12-31
---

`crates/mixer/` knows nothing about cars or the game. The mod's tracks are in `crates/core/src/ffb/sounds.rs`, used by both the device stage of the [FFB model](model.md) and the bench.

# Parts

| Part | Meaning |
| --- | --- |
| `Force` | One push, right positive, 1.0 is the whole motor. |
| `Signal` | The pattern: steady, a wave (sine, saw, square) or a recorded clip. |
| `Envelope` | Rise, hold and decay (until 5% is left). Held forces rise and decay with it too. |
| `Track` | One sound: a signal, an envelope, a volume and a guaranteed share of the motor. |
| `Mixer` | Plays hits (end by themselves) and held forces (until released), with mute, solo and a meter per track. |

# Rules

- Hits on one track add up, so they can also cancel each other out, by where each is in its wave.
- When the strengths add up to more than the motor has (after the mixer's volume), held forces make room first, in track order (steering first), then the oldest hits; by only as much as needed and never below the track's guaranteed share. A guaranteed share is free for others while unused. The soft lock is guaranteed all of it, so the wall stays hard whatever else plays.
- Strength is shared out, not the force of the moment, so a wave gets weaker as a whole instead of losing its peaks.
- Of the vibrations that play on (slips, brake, road, engine, stall, starter), the three strongest lead and the others step back to 30% of their volume. Another takes the lead once it is 25% stronger. Hits and the steering always play in full.
- Muted tracks take no room.
- Waves that play together get pitches far apart. Any two cancel for the same share of the time, but the dips come and go at the difference of their pitches, so close ones drop out slowly enough to feel.

# In game

The **Dryverpunk mixer** window (CET overlay, debug builds with `debug.enabled`) has a strip per track: mute, solo, volume, a meter of its recent peak before the master gain, pitch (not for road and engine, whose pitch the car sets) and its wave (sine, square or saw). **Leading** sets how many vibrations play in full, and how loud the rest are. The master slider sets `ffb.gain` for the session. Strips last until the game closes; **Copy changes** copies the changed values for `sounds.rs`.

# Bench

`task bench` (game closed). Pads play one or more tracks, each at its own time and strength: as a hit (also repeated or looped), while held, or switched on and off. Keys 1 to 9 play the pads, space stops everything.

- The wheel is off at the start, and at half strength. The force is cut when the rim turns more than 120° from where it began, and everything stops when the window stops drawing.
- Waves reach the motor as they are, without the minimum-force lift that the FFB model gives to steering.
- A new bench starts with the mod's tracks; **Load**, **(the mod's effects)** brings them back. Values that feel right go into `sounds.rs`.
- Boards are saved in `crates/bench/boards/`. Closing the window keeps the current one.
