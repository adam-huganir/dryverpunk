# Tasks

Tasks 1–7 are Phase 0; task 8 is the Phase 2 force feedback work; tasks 9–16 came later (gearbox, wheel physics, HUD, binds, bindable actions, car controls, bind gestures, the core rewrite). Each task answers one question and has a pass/fail result. Task 4 decided the input design (Option B plus startup drive-model changes), so Phase 1 can start. Results are recorded on each page; see [Wiki conventions](../contributing/wiki-conventions.md#tasks).

# Tasks

- [Task 1: VR Port baseline](01-vr-port-baseline.md) - Does the game run with the VR Port and all its dependencies? Done; it works on 2.50.
- [Task 2: Plugin language](02-plugin-language.md) - Rust (red4ext-rs) or C++ (RED4ext SDK) for the plugin? Rust; the plugin loads and ticks in game 2.50.
- [Task 3: Device and FFB in game](03-device-ffb-in-game.md) - Can the plugin open the G923 and play FFB from inside the game? Pass; DirectInput8 with the game window.
- [Task 4: XInput steering linearity](04-xinput-steering-linearity.md) - Is XInput steering linear, or does the game smooth and limit it? Pass: it isn't, so the plugin writes the vehicle's inputs directly and removes the drive model's smoothing at startup.
- [Task 5: Vehicle telemetry](05-vehicle-telemetry.md) - What vehicle state can be read every tick? Partial; speed, RPM, gear and velocity, with yaw and g derived, but no script-visible steering angle or tire data ([task 10](10-wheel-physics.md) reads them from memory).
- [Task 6: Rumble source](06-rumble-source.md) - How is controller rumble produced, and can it be tied to in-game events? Pending; the game's motor levels are logged, not yet tied to events.
- [Task 7: In-game wheel lock-to-lock](07-ingame-wheel-lock-to-lock.md) - What is the in-game steering wheel's lock-to-lock angle? Measured via CyberpunkVR Port: 130° vanilla (±65°), 325° with VR Port archive (±162.5°).
- [Task 8: Force feedback](08-ffb.md) - Which standard sim force feedback effects can be built from Cyberpunk's vehicle state, and how should each be computed? In progress: safety gate, aligning torque, centering, damping and impacts pass; soft lock, road and slip partial; engine and damage open.
- [08-ffb/](08-ffb/index.md) - Task 8 subtasks, one per effect.
- [Task 9: Manual gearbox](09-manual-gearbox.md) - Can Dryverpunk own the gearbox, with the H-shifter and clutch pedal (or the paddles) choosing the gear through the transmission state found in memory? Pass.
- [Task 10: Wheel physics from memory](10-wheel-physics.md) - Can the game's per-wheel physics (road-wheel angle, suspension, slip) be read from memory, using the layout in the Let There Be Flight SDK fork? Pass, with offsets corrected for 2.50.
- [Task 11: HUD widgets](11-hud-widgets.md) - Can Dryverpunk draw its own in-game HUD widgets (steering wheel, tachometer, pedals, force feedback cue) with the game's UI system while driving? Partial; runs in game, later layout changes unseen.
- [Task 12: Device binds](12-device-binds.md) - Can every input Dryverpunk reads be bound by pressing it, on any game controller, so separate pedals, handbrakes, shifters and button boxes work without VID/PID settings? Pass (in game, 2026-12-12).
- [Task 13: Bindable actions](13-bindable-actions.md) - Can every game action a wheel button gives (horn, lights, exit, camera, radio, ...) be a bind, along with Dryverpunk's own toggles, and can a brief dial click always count? Pass (in game, 2026-12-12).
- [Task 14: Car controls](14-car-controls.md) - Which of Enhanced Vehicle System's car controls can be Vehicle binds, and can the blinkers cancel themselves from the wheel angle? Pending; works in game except the crystal dome, police lights and siren (not tried yet); the ignition stages wait for #66.
- [Task 15: Tap, hold, double tap and the modifier](15-bind-gestures.md) - Can one button do several actions (tap, hold, double tap, a modifier's layer) without breaking the game's own holds, and can the radio volume and Crystal Coat be binds? Pass (in game, 2026-12-12).
- [Task 16: Hand rewrite of the core crate](16-core-rewrite.md) - Can the core crate (src/), written by AI, be rewritten by hand in a more object-oriented style, module by module, while an equivalence harness proves it behaves exactly the same? Pending; the harness is set up, no module rewritten yet.
- [16-core-rewrite/](16-core-rewrite/index.md) - Task 16 briefs, one per rewrite step.
