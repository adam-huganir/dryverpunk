---
okf_version: "0.3"
title: Dryverpunk wiki
description: Design, hardware notes and task results for a RED4ext plugin that drives Cyberpunk 2077 with a Logitech G923 wheel and force feedback.
---

# Project

- [Overview](overview.md) - Goal, v1/v2 scope, target setup and the phase roadmap.
- [Architecture](architecture.md) - The single in-process RED4ext plugin and its components.
- [Risks](risks.md) - Known risks and their mitigations.
- [Development](development.md) - Repository layout, build prerequisites and the task commands for building, deploying and testing the plugin.
- [Input mappings](input-mappings.md) - How the wheel's buttons reach the game (as Xbox pad buttons), what each G923 button does, the game's pad bindings, and what's still unmapped.
- [Memory layout](memory-layout.md) - Every game memory offset found, read or written, per struct, with its status and source.
- [Settings](settings.md) - The plugin's settings on the Mod Settings page in the game menu, how they reach the plugin and are saved, and how to add one.
- [Memory scan](memory-scan.md) - How to find game state that scripts can't see by recording memory around the player's car and ranking offsets against known values.
- [Wiki conventions](wiki-conventions.md) - How pages in this wiki are written and maintained (OKF v0.3).

# Sections

- [hardware/](hardware/index.md) - Notes on the G923 wheel, pedals and shifter.
- [ffb/](ffb/index.md) - Force feedback model, tuning parameters and safety rules.
- [tasks/](tasks/index.md) - Tasks: questions, pass criteria and results (Phase 0, and force feedback).
- [references/](references/index.md) - External mods, SDKs and tools.
