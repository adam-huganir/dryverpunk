# Design

What Dryverpunk is meant to do and how it's built: scope and roadmap, the plugin's architecture, the force feedback model and its safety rules, and the project's risks.

- [Overview](overview.md) - Goal, v1/v2 scope, target setup and the phase roadmap for the Cyberpunk 2077 G923 wheel and FFB plugin.
- [Architecture](architecture.md) - One RED4ext plugin in the game process that owns the wheel device, input injection, telemetry, the FFB model and the safety gate.
- [.drvp recording format](drvp-format.md) - The .drvp v3 debug recording, one file per drive with self-describing row and event streams in compressed column blocks, and how to add a channel or a stream.
- [Gearbox rules](gearbox-rules.md) - Every rule in the manual gearbox and PRND as it works now, with its state, numbers and settings, as the reference for the 1.0 redesign.
- [Split into mods](mod-split.md) - Dryverpunk becomes two RED4ext DLLs on shared library crates, input (with force feedback) and a feel add-on, with the tires as the line between them.
- [Risks](risks.md) - Known project risks, their effects and mitigations.

# Sections

- [ffb/](ffb/index.md) - Force feedback model and safety rules.
