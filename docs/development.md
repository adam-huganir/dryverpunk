---
type: Guide
title: Development
description: Repository layout, build prerequisites and the task commands for building, deploying and testing the plugin.
tags: [build, toolchain, red4ext, rust]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Layout

| Path | What it is |
| --- | --- |
| `src/` | `dryverpunk` library. Code shared by the plugin and the tools, currently the DirectInput8 device layer `src/wheel.rs`. |
| `examples/ffb_probe.rs` | Standalone wheel and FFB probe ([task 3](tasks/03-device-ffb-in-game.md)) |
| `plugin/` | `dryverpunk-plugin`, the RED4ext plugin. A `cdylib` built on [red4ext-rs](references/tools.md) `v0.11.2`; it produces `dryverpunk_plugin.dll`. |
| `plugin/src/memscan.rs`, `scripts/memscan.py` | Memory scan: record memory around the player's car with reference values, rank offsets, hold a test value ([Memory scan](memory-scan.md)). |
| `plugin/src/wheel_keys.rs` | Testing aid: the wheel's accept button holds Space (the game's default handbrake) through `SendInput` scan codes, only while the game is focused and the player drives. |
| `cet/dryverpunk/` | CET mod with two ImGui windows. **Dryverpunk** is the config and debug window: the plugin's status (`Dryverpunk_Status()`: wheel, FFB gate, input path), the input mode button, CSV recording (F6), the memory scan (F7), the vehicle method dump, the drive model and a few plots. **Dryverpunk export telemetry** (`export_telemetry.lua`) shows the dashboard values. `telemetry.lua` reads the vehicle every tick for both windows and the CSV, and `startup_tweaks.lua` sets drive-model steering for every car at startup. Bind "Toggle Dryverpunk window" and "Toggle Dryverpunk export telemetry" in CET's Bindings tab to hide them. |
| `docs/` | This wiki ([Wiki conventions](wiki-conventions.md)) |
| `scripts/` | Build helpers (the docs site) |

# Conventions

- **YAML files use the `.yaml` extension**, never `.yml` (for example `Taskfile.yaml`).
- **Credit every outside source.** When code, data, offsets, hashes, techniques or ideas from another project, site or write-up go into the repo, add or update its entry in [Credits and attribution](references/credits.md) in the same change. Say what was taken, where it's used, and its license.
- **The project is MIT** (`LICENSE`). **Don't copy code from GPL-licensed sources** (for example Immersive Driving or Cyber Engine Tweaks) without asking first. Facts such as hashes, offsets and call order, and calling their APIs, are fine with credit. If real GPL code turns out to be needed, the owner is open to relicensing the project under the GPL. Raise it as a decision; don't do it implicitly.

# Prerequisites

- **Rust 1.95.0.** Pinned in `rust-toolchain.toml`; rustup installs it on the first build. red4ext-rs needs 1.95 or later.
- **Visual Studio 2022 C++ build tools** (MSVC, C++20) and the **Windows SDK**. red4ext-rs builds the RED4ext SDK with them.
- **CMake 3.21+** on PATH.
- **LLVM / libclang.** bindgen uses it to generate bindings from the SDK headers. `winget install LLVM.LLVM` puts it in `C:\Program Files\LLVM`, where it's found automatically. Otherwise, set `LIBCLANG_PATH`.
- **Java 25+** and **uv**, only for building the docs site.

# Dependency pin

`Cargo.lock` makes bindgen use `syn` 3.0.6, the same as red4ext-rs's own lockfile. Left alone, Cargo resolves bindgen to `syn` 2, because the `windows` crate already depends on it. bindgen's prettyplease formatter is built on `syn` 3, so the build then fails with `syn::File: ParseQuote is not satisfied`. If a `cargo update` brings the error back, set the `syn` entry under `bindgen` in `Cargo.lock` back to `syn 3.0.6`.

# Commands

| Command | What it does |
| --- | --- |
| `task plugin` | Build the plugin DLL (release) |
| `task deploy` | Build and copy the DLL and PDB to `<game>/red4ext/plugins/dryverpunk/`, and the CET mod to `<game>/bin/x64/plugins/cyber_engine_tweaks/mods/dryverpunk/`. The game folder defaults to `D:/steam/steamapps/common/Cyberpunk 2077`; override it with `GAME_DIR=...`. Close the game first, because the DLL is locked while the game runs. |
| `task plugin:log` | Show the end of the newest dryverpunk log written by RED4ext |
| `task probe` | Run the standalone wheel probe |
| `task docs` | Build this wiki as a static site |
