---
type: Convention
title: Code style
description: "How the Rust code is written: comments, naming, units, types, functions, constants, errors, tests and file size."
tags: [rust, style, conventions]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-12-20
---

# Code style

This is the owner's style. Ports and reviews check against it ([task 16](../tasks/16-core-rewrite.md)). Existing code doesn't follow it yet.

## Comments

- **Offensively concise:** the least that says it.
- **No history:** no dates, earlier versions, test runs, recordings or who decided. That goes in the wiki.
- **No "why"**, with two exceptions: code that looks wrong but is deliberate (`// opt'd n.powi(3)`), and a concept the names can't carry.
- **Public functions:** one short `///` line, about 95% of the time.
- **Module header:** a short paragraph at most.
- **No sources in code** (measurements, wiki pointers), except a license credit for outside code or an outside approach.

## Naming

- **A name says what it means where it's used.** If a reader has to open the function to know whose behavior it is, what a `bool` being true means, or what a number measures, rename it (`game_brakes_on_throttle`, not `throttle_brakes`).
- **Full words.** Well-known short forms stay (`dt`, `rpm`, `ffb`, `deg`). No single letters outside tiny closures.
- **Our own terms inside** (`steer_input`, not `turn_x`). The game's names only at the memory and API boundary.

## Units

- **In the name** (`speed_m_s`, `heading_rad`) while a value stays within a few calls.
- **A newtype or enum** once it crosses modules or goes deep (`Wheel::FrontLeft`).

## Types and functions

- **Behavior is a method** on the type that owns the data. A stateless formula may stay a free function.
- **Variants are traits:** H-shifter, paddles and PRND implement one trait. Dynamic dispatch, generics or an enum, whichever fits.
- **Fields:** plain data and config types have pub fields; types with behavior keep theirs private. Keep writes through pub fields to a minimum: state and config are the expected writable ones.
- **Hook state:** per-subsystem owners reached through a small registry, not a static per value.

## Constants and config

- **Measured facts** (game physics, hardware) are consts.
- **Chosen feel values** are fields of a config struct, with today's values in its `Default`. Settings override the fields that are settings.

## Errors

- **Typed errors** (`Result` with an error type, `thiserror`) at least at the boundaries: memory reads, the device, files.

## Size

- **Split aggressively:** a file per concept, and functions short enough to see whole.

## Tests

- **The simplest tests stay inline**, and lean.
- **Longer or exhaustive tests** go in the module's `tests/` folder, so source files stay short.

## Dependencies

- **Small, well-known crates** are fine (`serde`, `thiserror`). Nothing heavy: units get hand-written newtypes, not `uom`.
