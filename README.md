# Dryverpunk

Drive Cyberpunk 2077 with a force-feedback steering wheel (tested on the Logitech G923): a real steering angle, analog pedals, an H-shifter and force feedback computed from the car's physics.

**Status: early alpha (`0.7.0-alpha.0`).** Exploratory, built for one setup, and expect rough edges. It reads and writes game memory found by scanning, so it works only on the game version below and a wrong offset can crash the game.

## Requirements

- Cyberpunk 2077 **2.5** (executable 3.0.88.46235)
- [RED4ext](https://github.com/WopsS/RED4ext) for game 2.5
- [Cyber Engine Tweaks](https://github.com/maximegmd/CyberEngineTweaks), for the game-side parts (the manual gearbox's game option, telemetry) and the Dryverpunk windows (status, and the debug tools with Debug on)
- [redscript](https://github.com/jac3km4/redscript) and [Codeware](https://github.com/psiberx/cp2077-codeware), for the settings page and the HUD widgets
- [Mod Settings](https://github.com/jackhumbert/mod_settings), where the settings are: game menu → Mod Settings → Dryverpunk. Without it the plugin runs on its defaults.
- A force-feedback wheel. Tested only with the Logitech G923 Xbox One and PC version (`046D:C26E`). Other Logitech wheels (G29, G920, G923 PlayStation, G25 / G27) and Moza bases get profiles built from outside sources, not yet checked on the device; any other force-feedback wheel gets a generic mapping. Their axes and buttons may be mapped wrong: fix them in the settings, and please send a [wheel report](https://github.com/adam-huganir/dryverpunk/issues/new/choose). See [Wheels](docs/using/hardware/wheels.md).

## Install

Download the zip from [Releases](https://github.com/adam-huganir/dryverpunk/releases) and extract it into the Cyberpunk 2077 folder. It holds `red4ext/plugins/dryverpunk/`, the scripts under `r6/scripts/dryverpunk/` and the CET mod under `bin/x64/plugins/cyber_engine_tweaks/mods/dryverpunk/`.

Settings are in the game menu under Mod Settings → Dryverpunk. The Dryverpunk window shows while the CET overlay is open. **Pause** turns force feedback off and on, and **F6** records with the debug tools on; both keys can be changed under Keys.

## Build

Windows, Rust (pinned in `rust-toolchain.toml`), the Visual Studio 2022 C++ build tools, CMake, LLVM, [Task](https://taskfile.dev) and [pre-commit](https://pre-commit.com) ([prerequisites](docs/contributing/development.md#prerequisites)):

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
- [javah88-dev](https://github.com/javah88-dev) ([JavaH](https://forums.nexusmods.com/profile/511766-javah/) on Nexus Mods): wheel physics data, tire grip, the manual gearbox and G29 testing

## License

[MIT](LICENSE). Outside sources are credited in [docs/references/credits.md](docs/references/credits.md).
