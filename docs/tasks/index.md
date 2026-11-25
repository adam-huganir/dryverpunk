# Phase 0 tasks

Each task answers one question and has a pass/fail result. Task 4 decides the input design, so Phase 1 waits for it. Results are recorded on each page; see [Wiki conventions](../wiki-conventions.md#tasks).

# Tasks

- [Task 1: VR Port baseline](01-vr-port-baseline.md) - Does the game run with the VR Port and all its dependencies? Done; it works on 2.5.
- [Task 2: Plugin language](02-plugin-language.md) - Rust (red4ext-rs) or C++ (RED4ext SDK) for the plugin? Rust; the plugin loads and ticks in game 2.5.
- [Task 3: Device and FFB in game](03-device-ffb-in-game.md) - Can the plugin open the G923 and play FFB from inside the game?
- [Task 4: XInput steering linearity](04-xinput-steering-linearity.md) - Is XInput steering linear, or does the game smooth and limit it?
- [Task 5: Vehicle telemetry](05-vehicle-telemetry.md) - What vehicle state can be read every tick?
- [Task 6: Rumble source](06-rumble-source.md) - How is controller rumble produced, and can it be tied to in-game events?
- [Task 7: In-game wheel lock-to-lock](07-ingame-wheel-lock-to-lock.md) - What is the in-game steering wheel's lock-to-lock angle?
