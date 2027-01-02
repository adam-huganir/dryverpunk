---
type: Guide
title: Development
description: Repo layout, prerequisites, task commands, VR dash editor, CI, and releases.
tags: [build, toolchain, red4ext, rust]
status: draft
generated:
  by: claude-code/claude-opus-5-5
  at: 2026-11-24
---

# Layout

| Path | Role |
| --- | --- |
| `crates/plugin/` | RED4ext `cdylib` (`dryverpunk_plugin.dll`): `tick/`, `natives/`, `game/` (hooks, offsets, memory reads, physics, transmission, taper), `input/` (binds, extra devices, XInput detour), `device/` (250–1000 Hz FFB thread), `settings/` (schema, migrations, redscript gen), `vr.rs`, `rev_lights.rs`. |
| `crates/core/` | Shared game-free library: DirectInput8 (`directinput/`), wheel profiles (`profile/`), FFB model/shaper/safety (`ffb/`), plus bench probes in `examples/`. |
| `crates/input/` | New gearbox (`gearbox/`), cruise control (`cruise.rs`), Forza UDP telemetry (`telemetry/`), `frame` stream, `hardware` metadata. |
| `crates/logic/` | Pure shared math & types: `steering/`, `car/` (`Chassis`, `Spec`, `gear`), `time.rs`, `units.rs` (`SpeedUnit`). |
| `crates/record/` | `.drvp` v3 binary format, `Recording`, and bug report zip builder. |
| `crates/ffb/`, `crates/plumbing/` | `ffb_model` stream; paths, zero-PII env scan, saved settings (`user.ini`) migrator. |
| `crates/feel/`, `crates/game/`, `crates/link/` | Target crates for the 1.0 split ([Split into mods](../design/mod-split.md)). |
| `crates/binds/` | Standalone `input-binds` crate (bind text, listener, tap/hold/double-tap gestures). |
| `crates/mixer/` | Game-free FFB mixer ([FFB mixer](../design/ffb/mixer.md)). |
| `crates/bench/` | `task bench`: a window with a mixing board and pads, to try force feedback without the game. |
| `crates/overlay/` | Standalone CLI rendering `.drvp` FFB video overlays via `resvg` + `ffmpeg`. |
| `cet/dryverpunk/` | CET Lua mod: TweakDB startup tweaks, TweakDB car data, debug window, FFB mixer window (debug builds), player status window. |
| `redscript/dryverpunk/` | Codeware HUD stack (`hud.reds`), VR 3D dash (`vr_dash.reds`), car actions (`vehicle_actions.reds`), and generated Mod Settings (`settings.reds`). |
| `scripts/`, `nexus/`, `docs/` | Build/analysis scripts, Nexus page metadata/BBCode, OKF wiki. |

# Prerequisites & dependency pins

- **Tools:** Rust `1.100.1` (`rust-toolchain.toml`), VS 2022 C++ build tools + Windows SDK (`rc.exe`), CMake 3.21+, LLVM/`libclang`, `Task`, `pre-commit`, `uv`, Java 25+ (docs site only).
- **`red4ext-rs` / `red4ext-rs-bindings`:** Move in lockstep on game patches; workspace `[patch]` unifies them onto the 2.51 fork.
- **`bindgen` + `syn`:** Keep `bindgen` on `syn` 3 in `Cargo.lock` (resolving to `syn 2` breaks prettyplease).

# Common commands (`Taskfile.yaml`)

- **Build & run:** `task plugin` (release), `task deploy` (debug default; copies DLL/CET/redscript to game; close game first), `task undeploy`, `task start`, `task plugin:log`, `task version`.
- **Checks:** `task check` (`fmt`, `clippy -D warnings`, `cargo test`, `.drvp` self-test, `task lint`), `task lint` (StyLua, selene, Ruff, whitespace), `task reds` (compile redscript against game), `task docs` (Kiso wiki).
- **Codegen & tools:** `task settings:reds`, `task telemetry:decode`, `task memscan`, `task overlay`, `task nativedb`.
- **Bench probes (game closed):** `task bench`, `task probe`, `task probe:release`, `task probe:slots`, `task probe:latency`, `task probe:sweep`, `task probe:replay`, `task probe:telemetry`, `task leds`.
- **Releases:** `task release [-- --push]`, `task nexus:page [-- --apply]`.

# Conventions

- Follow [Code style](code-style.md). Comments describe current code only (history goes in the commit and PR description).
- Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) (`type(scope): summary`, `!` for breaking). PRs squash-merge; branch fresh from `main` afterward.
- Use `.yaml` (except tool-mandated `.yml`: `config.yml`, `cet.yml`).
- Renamed settings need an entry in `crates/plugin/src/settings/migrations.rs`.
- Player-visible changes update `CHANGELOG.md`, `nexus/file-descriptions.yaml` (≤255 chars), `nexus/description.bbcode`, and `README.md` in the same PR.
- Credit all external facts/code in [Credits](../references/credits.md). Project is MIT; never copy GPL code without asking.

# Tuning VR dash mounts (debug builds)

In VR with NumLock on, press **Num /** to toggle edit mode on `crates/plugin/data/vr-dash-mounts.txt`:
- **Move:** `Num 4/6` (L/R), `Num 8/2` (U/D), `Num 9/3` (Fwd/Back)
- **Rotate / size:** `Num 7/1` (yaw), `Num +/-` (pitch), `PgUp/PgDn` (scale)
- **Step / save:** `Num 5` (step size), `Num 0` (reset fallback), `Num .` (undo), `Num *` (save to source tree)

# CI, versions & releases

- **CI (`.github/workflows/ci.yaml`):** Windows `check` (fmt, clippy, test, decoder self-test, release build), Ubuntu `lint`, and PR `version` check (`scripts/release.py --pr-check` ensures bumped version, changelog section, and Nexus description). Docs workflow publishes `docs/` to GitHub Pages.
- **Versions:** Single `[workspace.package] version` in root `Cargo.toml`; `build.rs` stamps `ProductVersion` (`0.x.y` on tag, `+g<sha>[.dirty]` otherwise; override with `DRYVERPUNK_VERSION`). `task deploy` stamps `cet/dryverpunk/version.lua`.
- **Releasing:** Bump `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `nexus/file-descriptions.yaml`, `nexus/metadata.yaml`, `README.md`, bug form, and `docs/using/reporting-a-bug.md`. Merging to `main` triggers `.github/workflows/release.yaml` to tag, build, publish GitHub Release, upload to Nexus, and update the Nexus page.
