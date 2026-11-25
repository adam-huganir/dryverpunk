---
type: Spike
title: "Spike 6: Rumble source"
description: How is controller rumble produced, and can it be tied to in-game events?
tags: [spike, rumble, xinput, texture]
status: draft
spike_result: pending
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Question

How is rumble produced? Can `XInputSetState` calls be tied to in-game events (collision, road surface, weapons)? This feeds the Phase 3 texture layer ([Overview](../overview.md#roadmap)).

# Pass

Logged `XInputSetState` calls are matched to in-game events.

# If it fails

Treat rumble as unlabeled intensity only.

# Result

Pending.

# Findings

- Event names or call sites that produce rumble:
