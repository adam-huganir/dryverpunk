# Dryverpunk

Drive Cyberpunk 2077 with a force-feedback steering wheel (tested on the Logitech G923):

- A real steering angle and analog pedals, with the car's full steering lock at any speed.
- Force feedback computed from the car's physics: self-aligning torque, a soft lock, road texture, bumps, crashes, flat tires, wheelspin, brakes near their limit, the engine and shifts, all at the same time. Each effect can be turned off.
- A manual gearbox, with an H-shifter (6 or 7 gears), the paddles or a sequential shifter, and an optional clutch pedal that can slip. Each gear has a real ratio between road and engine speed and stalls at idle, and a stall keeps the engine off until you start it again (or push start it). With rev matching, the car's own gear-change sound, free rolling in neutral, hill start assist and a parking brake.
- Cruise control on one button, with binds for faster and slower.
- Autodrive hands over when you press a pedal or the handbrake, and parks the car where it arrives.
- Rolling resistance from the tires, an experimental air drag from the car's own size in place of the game's, and a switch that turns off the game's uphill assist.
- A USB handbrake lever as the handbrake: a PXN handbrake works with nothing to set, others bind in a click.
- A PRND automatic: with the manual gearbox off, pick P, R, N or D and the game's automatic shifts. The brake no longer reverses the car at a stop, and D and R creep. A standing car starts in N with the parking brake on.
- The wheel's buttons as pad buttons, with tap, hold, double tap and modifier binds for game actions and car controls.
- A HUD with the gear, a tachometer, the indicators and what the engine is doing (stalled, starting, off), and the rev lights of Logitech wheels.
- [CyberpunkVR Port](docs/using/vr-compatibility.md) compatibility and UDP telemetry out in the Forza format for dashboard apps.

**Status: alpha (`0.19.0-alpha.0`).** Expect rough edges and changes between versions. It reads and writes game memory found by scanning, so it works only on the game versions below and a wrong offset can crash the game.

## Requirements

- Cyberpunk 2077 **2.50** (executable 3.0.88.46235) or **2.51** (executable 3.0.88.65183). On another version the plugin turns driving off and says so.
- [RED4ext](https://github.com/WopsS/RED4ext) for your game version (1.32.0 or newer for 2.51)
- [Cyber Engine Tweaks](https://github.com/maximegmd/CyberEngineTweaks), for the game-side parts (the manual gearbox's game option, each car's gear table and engine data, drive-model tweaks at startup, telemetry) and the Dryverpunk windows (status, and the debug tools with Debug on)
- [redscript](https://github.com/jac3km4/redscript) and [Codeware](https://github.com/psiberx/cp2077-codeware), for the settings page and the HUD widgets
- [Mod Settings](https://github.com/jackhumbert/mod_settings), where the settings are: game menu → Mod Settings → Dryverpunk. Without it the plugin runs on its defaults.
- A force-feedback wheel. Tested with the Logitech G923 Xbox One and PC version (`046D:C26E`) and the G29 (`046D:C24F`). Players report it working on the Moza R12 and R21, and on a Thrustmaster TMX (generic profile; its throttle and brake came up swapped, so bind them). Other Logitech wheels (G920, G923 PlayStation, G25 / G27) and the other Moza bases get profiles built from outside sources, with no reports yet; any other force-feedback wheel gets a generic mapping. Their axes and buttons may be mapped wrong: fix them in the settings, and please send a [wheel report](https://github.com/adam-huganir/dryverpunk/issues/new/choose). See [Wheels](docs/using/wheels.md).

## Install

Download the zip from [Releases](https://github.com/adam-huganir/dryverpunk/releases) and extract it into the Cyberpunk 2077 folder. It holds `red4ext/plugins/dryverpunk/`, the scripts under `r6/scripts/dryverpunk/` and the CET mod under `bin/x64/plugins/cyber_engine_tweaks/mods/dryverpunk/`.

Settings are in the game menu under Mod Settings → Dryverpunk ([Settings](docs/using/settings.md)). The Dryverpunk window shows while the CET overlay is open. **Pause** always turns force feedback off and on, and so does the button you bind under Controls → Force feedback on/off. With Debug tools on, **F6** starts and stops a recording for a [bug report](docs/using/reporting-a-bug.md); it can be changed under Debug → Record (debug tools).

## Build

Windows, Rust (pinned in `rust-toolchain.toml`), the Visual Studio 2022 C++ build tools, CMake, LLVM, [Task](https://taskfile.dev), [pre-commit](https://pre-commit.com) and [uv](https://docs.astral.sh/uv/) ([prerequisites](docs/contributing/development.md#prerequisites--dependency-pins)):

```sh
task plugin   # build the DLL
task deploy   # build and copy into the game (game closed)
task check    # format, clippy, tests and lint, as CI runs them
```

## Docs

The design, hardware notes, test results and the memory layout are in the docs wiki, published at **<https://adam-huganir.github.io/dryverpunk/>** (source in [`docs/`](docs/index.md)). Start with the [overview](docs/design/overview.md) and [development](docs/contributing/development.md).

## Contributing

Bug reports, wheel reports and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for how to report a problem, set up and send a change.

## Contributors

- [adam-huganir](https://github.com/adam-huganir)
- [javah88-dev](https://github.com/javah88-dev)

## License

[MIT](LICENSE). Outside sources are credited in [docs/references/credits.md](docs/references/credits.md).
