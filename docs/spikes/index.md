# Phase 0 spikes

Each spike answers one question and has a pass/fail result. Spike 4 decides the input design, so Phase 1 waits for it. Results are recorded on each page; see [Wiki conventions](../wiki-conventions.md#spikes).

# Spikes

- [Spike 1: VR Port baseline](01-vr-port-baseline.md) - Does the game at 2.31 run with the VR Port and all its dependencies?
- [Spike 2: Plugin language](02-plugin-language.md) - Rust (red4ext-rs) or C++ (RED4ext SDK) for the plugin?
- [Spike 3: Device and FFB in game](03-device-ffb-in-game.md) - Can the plugin open the G923 and play FFB from inside the game?
- [Spike 4: XInput steering linearity](04-xinput-steering-linearity.md) - Is XInput steering linear, or does the game smooth and limit it?
- [Spike 5: Vehicle telemetry](05-vehicle-telemetry.md) - What vehicle state can be read every tick?
- [Spike 6: Rumble source](06-rumble-source.md) - How is controller rumble produced, and can it be tied to in-game events?
- [Spike 7: In-game wheel lock-to-lock](07-ingame-wheel-lock-to-lock.md) - What is the in-game steering wheel's lock-to-lock angle?
