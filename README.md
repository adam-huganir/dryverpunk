# Dryverpunk

Drive Cyberpunk 2077 with a Logitech G923: a real steering angle, analog pedals, an H-shifter and force feedback computed from the car's physics.

**Status: early alpha (`0.1.0-alpha.0`).** Exploratory, built for one setup, and expect rough edges. It reads and writes game memory found by scanning, so it works only on the game version below and a wrong offset can crash the game.

## Requirements

- Cyberpunk 2077 **2.5** (executable 3.0.88.46235)
- [RED4ext](https://github.com/WopsS/RED4ext) for game 2.5
- [Cyber Engine Tweaks](https://github.com/maximegmd/CyberEngineTweaks), for the Dryverpunk window (status, input mode, recording and tools)
- A Logitech G923. Tested only with the Xbox One and PC version (`046D:C26E`); the plugin opens the first Logitech force-feedback device, so other Logitech wheels may connect, but their axes and buttons may be mapped differently.

## Install

Download the zip from [Releases](https://github.com/adam-huganir/dryverpunk/releases) and extract it into the Cyberpunk 2077 folder. It holds `red4ext/plugins/dryverpunk/` and the CET mod under `bin/x64/plugins/cyber_engine_tweaks/mods/dryverpunk/`.

In game, open the CET overlay and use the Dryverpunk window. **F8** turns force feedback off and on.

## Build

Windows, Rust (pinned in `rust-toolchain.toml`), the Visual Studio 2022 C++ build tools and [Task](https://taskfile.dev):

```sh
task plugin   # build the DLL
task deploy   # build and copy into the game (game closed)
task check    # format, clippy and tests, as CI runs them
```

## Docs

The design, hardware notes, test results and the memory layout are in the docs wiki, published at **<https://adam-huganir.github.io/dryverpunk/>** (source in [`docs/`](docs/index.md)). Start with the [overview](docs/overview.md) and [development](docs/development.md).

## License

[MIT](LICENSE). Outside sources are credited in [docs/references/credits.md](docs/references/credits.md).
