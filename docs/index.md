---
okf_version: "0.3"
title: Dryverpunk wiki
description: Design, hardware notes and task results for a RED4ext plugin that drives Cyberpunk 2077 with a Logitech G923 wheel and force feedback.
---

# Start here

Dryverpunk is a RED4ext plugin that lets you drive Cyberpunk 2077 with a steering wheel, with force feedback. Pick the path that fits:

- **Playing with it:** [Settings](using/settings.md) (steering range, force feedback strength and everything else on the Mod Settings page), [Input mappings](using/input-mappings.md) (what each wheel button does), [VR compatibility](using/vr-compatibility.md) (CyberpunkVR Port), [Wheels](using/hardware/wheels.md) (supported wheels and pedals) and [Reporting a bug](using/reporting-a-bug.md) (recording a `.drvp` telemetry dump and attaching it on GitHub).
- **Understanding how it works:** [Overview](design/overview.md) (goals and roadmap with status), [Architecture](design/architecture.md), the [FFB model](design/ffb/model.md) and [Safety rules](design/ffb/safety.md).
- **Working on the code:** [Development](contributing/development.md) (layout, build, deploy, CI), [Adding hardware](contributing/hardware.md) (wheel profiles, pedals, external devices), [Memory layout](internals/memory-layout.md) (every game offset used), [Wiki conventions](contributing/wiki-conventions.md).
- **What's been tried and measured:** the [tasks](tasks/index.md), each with a question, a test and a result, and the [log](log.md) of changes, newest first.

# Sections

- [using/](using/index.md) - Setting up and playing: settings, button mappings, VR, and the supported hardware.
- [design/](design/index.md) - Scope and roadmap, architecture, the force feedback model, safety rules and risks.
- [internals/](internals/index.md) - Reverse-engineering knowledge: the game memory offsets and how to find new ones.
- [tasks/](tasks/index.md) - Research and build tasks: questions, pass criteria and results.
- [references/](references/index.md) - External mods, SDKs and tools, credits, and the game's vehicle API.
- [contributing/](contributing/index.md) - Building and testing the plugin, wiki conventions and docs audits.
