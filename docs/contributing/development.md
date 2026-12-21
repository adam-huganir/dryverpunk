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

# In short

- The code is a Rust RED4ext plugin (`crates/plugin/`), a shared wheel library (`crates/core/src/`), a CET Lua mod (`cet/`) and redscript (`redscript/`). See the [layout](#layout).
- Day to day: `task plugin` builds, `task deploy` installs into the game (game closed), `task start` launches it and `task plugin:log` shows the log. `task check` runs what CI runs, including `task lint` for the Lua and Python.
- New contributors start at [`CONTRIBUTING.md`](https://github.com/adam-huganir/dryverpunk/blob/main/CONTRIBUTING.md); this page is the full reference.
- Work happens on branches squash-merged into `main` by pull request; commit messages and PR titles follow [Conventional Commits](#conventions). A `v*` tag builds a release and uploads it to Nexus ([CI and releases](#ci-and-releases)).
- Building needs Rust (pinned), the MSVC build tools, CMake and LLVM ([Prerequisites](#prerequisites)).

# Layout

| Path | What it is |
| --- | --- |
| `crates/core/src/` | `dryverpunk`, the core library (`crates/core/src/lib.rs`): everything that doesn't need the game, shared by the plugin and the probes and covered by most of the tests. |
| `crates/core/src/directinput/` | The DirectInput8 device layer: the wheel and its effects (`wheel.rs`), input-only devices such as pedals and handbrakes (`input_device.rs`), and the Logitech driver's rev-light escape (`logitech.rs`). |
| `crates/core/src/profile/`, `crates/core/src/input.rs`, `crates/core/src/pad.rs` | The wheel profiles, one file per vendor ([Wheels](../using/hardware/wheels.md)), a device's state (axes, buttons, the H-shifter's gear), and the Xbox pad's buttons. |
| `crates/core/src/ffb/` | The FFB model ([task 8](../tasks/08-ffb.md)): the frame stage (`Ffb::effects` in `mod.rs`, with a file per effect group: `aligning.rs`, `base.rs`, `road.rs`, `surfaces.rs`, `impact.rs`, `vibration.rs`), the device stage's output shaping (`shaper.rs`) and the [safety gate](../design/ffb/safety.md) (`safety.rs`). |
| `crates/core/src/gearbox.rs`, `crates/plugin/src/game/gear_hook.rs`, `crates/plugin/src/game/transmission.rs` | Manual gearbox: the H-shifter's or the paddles' gear, stalls, the hold at a standstill and the pedal routing (`gearbox::decide`); `gear_hook.rs` blocks the game's automatic for the player's car only (`Transmission::ChangeGear`), and `transmission.rs` reads the inline gear table and live gears and writes the selected gear directly in `[vehicle+0xBC8]` ([task 9](../tasks/09-manual-gearbox.md)). |
| `crates/logic/` | `dryverpunk-logic`: steering math (`steering/`: `DirectSteering`, the VR `CabinWheel`, the autodrive follow), the car read from the game (`car/`: `Chassis`, the per-tick state with a `WheelState` per `Wheel`, and `Spec`, the car's fixed values: masses, engine, gears and a `WheelSpec` per wheel; `physics.rs`: `Motion`), and timing (`time.rs`: `Rate`, `Since`, and `Pacer`, which paces rows and packets at a target rate). |
| `crates/record/` | `dryverpunk-record`: the [`.drvp` recording format](../design/drvp-format.md) (`drvp/`: schemas, the `drvp_stream!` macro, compressed column blocks, the writer thread with `Session` and `Sink`, and a minimal reader for tests, probes and the overlay), and `recording.rs`: `Recording`, when a drive's file opens and closes; each tick's `Step` tells the streams' owners to register, write a row or add their section to the metadata (`drvp::Meta`, which `Recording` starts with its own `recording` section). |
| `crates/core/src/telemetry_export/` | External UDP telemetry export ([Phase 6](../design/overview.md#roadmap)) and `.drvp` recordings: protocol-neutral `Sample`, local acceleration tracker, Forza Data Out UDP encoders (`forza.rs`: 311 B Car Dash and 324 B Horizon Dash), the `frame` stream (`frame.rs`), the recording's `environment` and `hardware` sections (`metadata.rs`), and non-blocking rate-limited `Exporter` (`sender.rs`). |
| `crates/input/`, `crates/ffb/`, `crates/feel/`, `crates/game/`, `crates/plumbing/`, `crates/link/` | The other crates of the [split into mods](../design/mod-split.md#crates), empty for now. Code moves into them for 1.0 ([task 16](../tasks/16-core-rewrite.md)). |
| `crates/binds/` | `input-binds`, the binds on their own, with no dependencies and nothing of Dryverpunk's in them, so another mod or tool can use them. A bind is kept as text that names its device by USB VID and PID (`bind.rs`); an action's bind can carry a kind (tap, hold, double tap) and the modifier's layer (`Trigger`). Also in it: the row that listens for its bind (`Listener`), and the gestures (`gesture.rs`: `Gestures` and `Capture`, with tap-dance double taps). Its texts use the caller's words (`Words`: the default and unset texts, and the main device's name, `Source::Primary`); the plugin passes its own (`WORDS`: `Profile (Click to bind)`, `Unset (Click to bind)`, `wheel`), so saved binds read as before. Devices are read through its `Device` trait, which the core crate implements for its DirectInput `State`; `Snapshot` is a plain implementation for other input layers. The plugin's `input/bind.rs` adds Dryverpunk's side: the rows' kinds (`accepts`), the H-shifter and the overlay text. |
| `crates/overlay/` | `dryverpunk-overlay`, a command-line tool that renders the [FFB video overlay](../design/ffb/overlay.md) from a recording, through ffmpeg: a ProRes 4444 `.mov` with alpha or PNGs for a video editor, or burned onto footage. The recording is read into the tool's own model (`recording.rs`) by one module per format (`input/`); the drawing (`draw/`) builds each frame as SVG, which resvg rasterizes (`raster.rs`). Not part of the mod. |
| `crates/plugin/` | `dryverpunk-plugin`, the RED4ext plugin. A `cdylib` built on [red4ext-rs](../references/tools.md) `0.12.0` (patched in root `Cargo.toml` for game 2.51 SDK support until upstream releases) and its generated types, red4ext-rs-bindings (pinned to a commit); it produces `dryverpunk_plugin.dll`. |
| `crates/plugin/build.rs` | Stamps the build version into the DLL ([Versions](#versions)). |
| `crates/plugin/src/lib.rs` | The plugin's entry: load and unload, and the module list. |
| `crates/plugin/src/tick/` | The game loop: each tick reads the wheel, the settings and the car and drives everything else, one method per phase (`mod.rs`), and the wheel's mapping from its profile and the settings (`mapping.rs`). |
| `crates/plugin/src/natives/` | The global natives (`Dryverpunk_*`) for CET and redscript, grouped by who calls them: the overlay and wheel status, settings, what CET pushes about the car, the HUD, debug telemetry and the VR dash. |
| `crates/plugin/src/game/` | Everything that touches the game: every memory offset and, per game build, what differs (`offsets/`, [Memory layout](../internals/memory-layout.md)), memory reads (`mem.rs`), the player's car (`player_vehicle.rs`), the `UpdateVehicleCameraInput` detour that writes steering and pedals (`input_hook.rs`, [Architecture](../design/architecture.md#components)), the `Transmission::ChangeGear` detour that blocks automatic shifting for the player's car only (`gear_hook.rs`), photo mode and the time system (`systems.rs`), the car physics read from memory (`wheel_phys.rs`, [task 10](../tasks/10-wheel-physics.md)), live engine RPM and limits (`engine.rs`), the steering speed-taper patch (`steer_taper.rs`), the transmission reader and manual-gearbox writes (`transmission.rs`), and the memory scan (`memscan.rs`, with `scripts/memscan.py`, [Memory scan](../internals/memory-scan.md)). |
| `crates/plugin/src/input/` | Binds (`bind.rs`, Dryverpunk's side of `crates/binds/`; [Binds](../using/settings.md#binds)) and the devices they read besides the wheel, found, opened and read on a thread of their own (`devices.rs`): separate pedals ([Separate pedals](../using/hardware/wheels.md#separate-pedals)), a handbrake lever (`handbrake.rs`, [External handbrake](../using/hardware/handbrake.md)), a shifter or a button box; the wheel's buttons, D-pad and handbrake as Xbox pad buttons (`pad_buttons.rs`), injected by the `XInputGetState` hook (`xinput.rs`) in every input mode ([Input mappings](../using/input-mappings.md)). |
| `crates/plugin/src/device/` | The device thread: owns the wheel, reads it and shapes and sends the force at 250–1000/s (setting `ffb.device_rate`, 500 by default), apart from the game frame ([Update rate](../design/ffb/model.md#update-rate)). Each tick goes to an open `.drvp` recording's `device` stream (`record.rs`). |
| `crates/plugin/src/settings/` | The plugin's settings ([Settings](../using/settings.md)): the list (`schema.rs`), parsing (`value.rs`), the current values, debug-build defaults and the master switch (`mod.rs`), legacy `user.ini` detection and `.bak` backup (`legacy.rs`), and the Mod Settings page generator (`reds.rs`). |
| `crates/plugin/src/env_scan.rs` | Cached one-time scanner for `.drvp` headers: `Cyberpunk2077.exe` version, zero-PII PC specs (OS/CPU/RAM/GPU) and installed mods (PE/manifest versions strictly inside `<game_dir>`, skipping symlinks). |
| `crates/plugin/src/triage.rs` | Triage file: things found in game that need a decision (for now, a surface material the road texture has no value for) are appended once per session to `triage.txt` in the CET mod folder, as `<unix time>  <key>  <message>`, while the debug tools are on (`debug.enabled`). Check it after a drive. |
| `crates/plugin/src/rev_lights.rs`, `crates/core/examples/rev_lights.rs` | Rev lights through the Logitech driver (`Wheel::play_leds` in `crates/core/src/directinput/logitech.rs`, sent by the device thread), fed from the RPM, and a probe that sweeps them (`task leds`) ([G923 rev lights](../using/hardware/g923.md#rev-lights)). |
| `crates/plugin/src/vr.rs` | Runtime compatibility bridge for CyberpunkVR Port: lazy DLL & `CyberpunkVR_Hands_Shared` detection, OpenXR focus heartbeat, VR menu gate, and `CyberpunkVR_WheelRoadCurve` suppression ([VR compatibility](../using/vr-compatibility.md)). |
| `crates/core/examples/ffb_probe.rs` | Standalone wheel and FFB probe ([task 3](../tasks/03-device-ffb-in-game.md)) |
| `crates/core/examples/ffb_release.rs` | Release probe (`task probe:release`, game closed, hands off): the plugin's high-speed effect set on the bench, released from ±60° with parts switched off case by case, samples in `target/ffb_release.csv` ([08.2](../tasks/08-ffb/08.2-centering.md#high-speed-centering)). |
| `crates/core/examples/ffb_slots.rs` | Effect slot probe (`task probe:slots`, game closed): lists the effect types the wheel reports, adds sines until the device refuses one, `--steps` adds a sine a second from 10 Hz, `--seq [-]<shape>@[<magnitude>:]<hz>[hz],...` stacks periodic shapes, each at its own magnitude if given and started half a period in by a leading `-` (a triangle's single period then swings the other way) (`--solo` plays them one at a time, `--period` plays each for a single period and `--period=0.5` half of one, stopped `--allowance-ms` (100) after it; `--no-exit` keeps the wheel until Esc, since handing it back to Windows recenters the rim) ([#41](https://github.com/adam-huganir/dryverpunk/issues/41)) |
| `crates/core/examples/ffb_latency.rs` | FFB latency probe (`task probe:latency`, game closed, hands off): times the rim's response to force steps at 60–1000 writes a second, samples in `target/ffb_latency.csv` ([Update rate](../design/ffb/model.md#update-rate)). |
| `crates/core/examples/telemetry_probe.rs` | Standalone UDP telemetry probe (`task probe:telemetry`): streams synthetic Forza Data Out packets to test Stryder-IT SIM Dashboard or SimHub without launching the game. |
| `crates/core/examples/common/` | What the probes share: the hidden window they open the wheel with, and stopping on Esc or Ctrl+C. |
| `cet/dryverpunk/` | CET mod: the game-side work the plugin can't do itself, and the **Dryverpunk** window ([CET mod](#cet-mod)). |
| `redscript/dryverpunk/` | In-game HUD widgets in redscript: a stack in the bottom right: the autodrive steering wheel icon that turns with the rim, indicator lights, the tachometer, pedals and a force feedback cue, drawn on the HUD layer while driving with values from `Dryverpunk_Hud`. `hud.reds` is the HUD system; `natives.reds` declares the plugin's natives and the `Dryverpunk_Hud` indices; `hud_layout.reds` has the sizes and positions, `widgets.reds` the widget helpers, `plugin_bridge.reds` what the script tells the plugin each frame (autodrive, flat tires) and `vr_dash.reds` the car-attached VR dash. Needs Codeware. `task deploy` copies it to `r6/scripts/dryverpunk/`; `task reds` compiles it without touching the game ([task 11](../tasks/11-hud-widgets.md)). |
| `redscript/dryverpunk/settings.reds` | The plugin's settings on a Mod Settings page in the game menu. **Generated** from `crates/plugin/src/settings/schema.rs` by `task settings:reds`; a test fails when it's stale ([Settings](../using/settings.md#how-it-works)). |
| `docs/` | This wiki ([Wiki conventions](wiki-conventions.md)) |
| `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `.github/` | The contributor entry point, conduct and security policies; issue forms, the PR template, Dependabot, CODEOWNERS and the [workflows](#ci-and-releases) |
| `.editorconfig`, `.gitattributes`, `rustfmt.toml`, `stylua.toml`, `selene.toml`, `cet.yml`, `ruff.toml`, `.pre-commit-config.yaml` | Editor defaults and LF line endings; the formatter and linter settings ([Linting](#linting)) |
| `nexus/` | Nexus Mods page metadata (`metadata.yaml`), BBCode page description (`description.bbcode`), permissions/credits text (`credits.bbcode`), and `media/` staging for screenshots and banners |
| `CHANGELOG.md` | Curated release highlights read by `scripts/release_notes.py` during tagged releases |
| `scripts/` | Build and analysis helpers: the docs site (`okf_site.py`), the memory scan analysis (`memscan.py`), the `.drvp` binary telemetry decoder (`drvp_decode.py`), the game folder lookup (`game_dir.ps1`), the CET version stamp (`stamp_cet_version.ps1`), release notes generation (`release_notes.py`), the Nexus file description (`nexus_file_description.py`) and mod page update (`nexus_mod_page.py`), the redscript compile check (`reds_check.ps1`) and the vehicle API pages from [NativeDB](../references/game-api/nativedb.md) (`nativedb_ref.py`) |

# CET mod

`cet/dryverpunk/` holds the game-side work the plugin can't do itself, and two ImGui windows, shown only while the CET overlay is open.

- **Dryverpunk**, for players, in plain words: the version (and a warning if the plugin DLL's differs), any settings warning, the wheel and its profile (the first line of `Dryverpunk_Wheel()`, without the USB IDs), force feedback (the `ffb.enabled` and `ffb.gain` settings, else the FFB gate from `Dryverpunk_Ffb` as a reason such as "paused (menu, slow motion or photo mode)"), the steering range (`Dryverpunk_Hud` and `Dryverpunk_WheelRotation`), the gearbox (`gearbox.manual`, `gearbox.shift_mode`), a hint to turn on Debug when telemetry fails, and where the settings are. No raw values.
- **Dryverpunk debug**, only with the debug tools on ([settings](../using/settings.md) `debug.enabled`, off by default): the mod and plugin versions, telemetry errors, the plugin's full status text (`Dryverpunk_Status()`: frame rates, focus, FFB gate and output, input path, pad, pedals, gearbox, telemetry out, VR), the full wheel mapping (`Dryverpunk_Wheel()`), the gearbox's settings for the session (`gearbox_settings.lua`, through `Dryverpunk_SetSetting`), the input mode, recording (F6: a `.drvp` of the drive and the memory scan together), the Recordings section (the last recording, **Show in folder** and **Make bug report zip**, `crates/plugin/src/report.rs`), the memory scan controls, the vehicle method dump, the drive model and the export telemetry section (`export_telemetry.lua`, dashboard values).
- **Settings.** It reads `debug.enabled` from the plugin (`Dryverpunk_Setting`) each tick for its debug tools, plus display values for the Dryverpunk window. The debug window's gearbox section sets settings for the session (`Dryverpunk_SetSetting`).
- **Files.**
  - `init.lua` registers the events and runs each tick's steps in order; `window.lua` draws both windows.
  - `plugin_bridge.lua` holds every call to the plugin's natives, and the `Dryverpunk_Hud` and `Dryverpunk_Ffb` index tables (a plugin test checks them against the plugin's enums). `util.lua` has the shared helpers.
  - `telemetry.lua` reads the vehicle every tick for the window and the open `.drvp` recording's `cet` stream (`Dryverpunk_LogSchema`, `Dryverpunk_LogRow`), and sends the car's name/record ID plus the blackboard gear and RPM fallback. `vehicle_data.lua` reads the car's TweakDB data once per car (drive model, gear table, RPM range, wheel presets).
  - `memscan_ui.lua` draws the Memory scan section and `reflection_dump.lua` lists the blackboard entries and dumps the vehicle's methods.
  - `export_telemetry.lua` builds the export channels (when `debug.enabled` is on), and `startup_tweaks.lua` sets drive-model steering for every car at startup.

# Conventions

- **Code follows [Code style](code-style.md).** Existing code doesn't yet; it's being brought there for 1.0 ([task 16](../tasks/16-core-rewrite.md)).
- **Commit messages and PR titles follow [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/).** The form is `type(scope): summary`, for example `feat(ffb): ramp the minimum force through center` or `fix(hud): end a stale tick chain after detach`. Types: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`. The scope is optional; use the area (`ffb`, `hud`, `vr`, `steer`, `settings`, `cet`, `wheel`). Mark a breaking change, such as a renamed setting key, with `!` (`feat(settings)!: ...`). A squash merge uses the PR title as the commit on `main`, so the PR title must follow the form too.
- **Pull requests are squash-merged, and a branch ends when its PR merges.** Commits pushed to a branch after its PR merges never reach `main`. Branch again from the current `main` for follow-up work.
- **No settings migrations until the first non-prerelease version.** While versions are prereleases (`0.x` alphas, `v*-alpha.*` tags), don't write code to migrate saved settings when a key, choice list or default changes; note the change in the [log](../log.md) and the [Settings](../using/settings.md) row instead, and mark it breaking in the commit (`!`). Migrations start with the first stable release.
- **Code comments describe the code as it is now**: what it does, why it does it that way, safety constraints and credits. History goes in the docs: earlier versions, dates, test runs, recordings and who decided what. Task results go on their [task page](../tasks/index.md) and changes go in the [log](../log.md). A comment may point to the page that explains a value.
- **YAML files use the `.yaml` extension**, never `.yml` (for example `Taskfile.yaml`). The exceptions are names a tool requires: `.github/ISSUE_TEMPLATE/config.yml` and selene's `cet.yml`.
- **Release notes, the Nexus page and the README go with the change.** A change players would notice updates, in the same PR:
  - the version's section in `CHANGELOG.md`, with **Breaking:** for a changed setting or file format;
  - its entry in `nexus/file-descriptions.yaml` (at most 255 characters);
  - `nexus/description.bbcode`;
  - the feature list in `README.md`.

  A changed requirement or tested game version also updates `nexus/metadata.yaml` and the README's requirements. A new credit also goes in `nexus/credits.bbcode`. Otherwise these files fall behind the code until the release, when nobody remembers what changed. `uv run scripts/release.py --pr-check origin/main` checks that the version, its changelog section and its file description agree, but not that they're current.
- **Credit every outside source.** When code, data, offsets, hashes, techniques or ideas from another project, site or write-up go into the repo, add or update its entry in [Credits and attribution](../references/credits.md) in the same change. Say what was taken, where it's used, and its license.
- **The project is MIT** (`LICENSE`). **Don't copy code from GPL-licensed sources** (for example Immersive Driving or Cyber Engine Tweaks) without asking first. Facts such as hashes, offsets and call order, and calling their APIs, are fine with credit. If real GPL code turns out to be needed, the owner is open to relicensing the project under the GPL. Raise it as a decision; don't do it implicitly.

# Prerequisites

- **Rust 1.100.1.** Pinned in `rust-toolchain.toml`; rustup installs it on the first build. red4ext-rs 0.12 / 2.51 needs 1.100.1 or later.
- **Visual Studio 2022 C++ build tools** (MSVC, C++20) and the **Windows SDK**. red4ext-rs builds the RED4ext SDK with them.
- **CMake 3.21+** on PATH.
- **LLVM / libclang.** bindgen uses it to generate bindings from the SDK headers. `winget install LLVM.LLVM` puts it in `C:\Program Files\LLVM`, where it's found automatically. Otherwise, set `LIBCLANG_PATH`.
- **[Task](https://taskfile.dev)** for the commands below, and **[pre-commit](https://pre-commit.com)** for the hooks and `task lint`.
- **uv** for the Python scripts (`task check` runs one), and **Java 25+**, only for building the docs site.

# Dependency pin

**red4ext-rs-bindings** is a second git dependency that has to move in lockstep with red4ext-rs: bump both on a game patch. red4ext-rs is referenced by `tag` (not `rev`) in `crates/plugin/Cargo.toml` because the bindings reference it that way, and workspace `Cargo.toml` applies `[patch."https://github.com/jac3km4/red4ext-rs"]` to unify both onto the 2.51 fork (`adam-huganir/red4ext-rs`) until upstream releases a 2.51 tag. A full release build of the bindings adds about 7 s. The bindings' `Vector4` lacks `Default`, which `call!` needs for return values, so `game/types.rs` has its own. Watch how much this dependency costs over time.

`Cargo.lock` makes bindgen use `syn` 3.0.6, the same as red4ext-rs's own lockfile. Left alone, Cargo resolves bindgen to `syn` 2, because the `windows` crate already depends on it. bindgen's prettyplease formatter is built on `syn` 3, so the build then fails with `syn::File: ParseQuote is not satisfied`. If a `cargo update` brings the error back, set the `syn` entry under `bindgen` in `Cargo.lock` back to `syn 3.0.6`.

# Commands

| Command | What it does |
| --- | --- |
| `task plugin` | Build the plugin DLL (`PROFILE=release\|debug`, default `release`) |
| `task version` | Show the version stamped into the last built DLL (`PROFILE=release\|debug`, default `release`) |
| `task deploy` | Build (`PROFILE=debug\|release`, **default `debug`** — flips `debug.enabled` and `debug.telemetry_dump` defaults to `true` in the deployed `settings.reds` without touching git) and copy the DLL and PDB to `<game>/red4ext/plugins/dryverpunk/`, the CET mod to `<game>/bin/x64/plugins/cyber_engine_tweaks/mods/dryverpunk/` and the redscript to `<game>/r6/scripts/dryverpunk/`. A `.reds` file there that the repo no longer has is deleted, since a stale script can name natives the plugin no longer exports, which RED4ext reports at startup (`Missing native global function`). The game folder is found through Steam (`scripts/game_dir.ps1`: Steam's path from the registry, the library in `libraryfolders.vdf` that holds app 1091500, then the app manifest's `installdir`); override it with `GAME_DIR=...`. It also writes the DLL's version into the CET mod as `version.lua` ([Versions](#versions)). Close the game first, because the DLL is locked while the game runs. A debug build compiles the mod's own crates at `opt-level = 2` (workspace `Cargo.toml`), so its timing stays close to release; debug assertions and overflow checks stay on. |
| `task undeploy` | Remove what `task deploy` installed (`scripts/undeploy.ps1`): the plugin folder, the redscript folder and every `.lua` in the CET mod folder, including old ones a newer deploy no longer copies. The data the CET mod wrote there (recordings, memory scans, wheel presets, dumps) stays; `ALL=true` removes the whole CET mod folder too. Close the game first. |
| `task start` | Start the game (`bin/x64/Cyberpunk2077.exe` in the game folder) without waiting for it; game arguments go after `--` |
| `task plugin:log` | Show the end of the newest dryverpunk log written by RED4ext |
| `task probe` | Run the standalone wheel probe |
| `task probe:telemetry` | Stream synthetic Forza Data Out UDP packets to test SIM Dashboard / SimHub without the game (`-- --host ... --port ... --format dash\|horizon`) |
| `task probe:release` | Release the rim from ±60° into the plugin's high-speed effects on the bench, case by case (game closed, hands off the wheel; `crates/core/examples/ffb_release.rs`). `-- --rev-lights` writes the rev lights through the driver meanwhile |
| `task probe:slots` | List the wheel's effect types and count how many effects it plays at once; `-- --steps N` or `-- --seq 'sine@0.5:15hz,saw@10hz' --solo` plays shapes to feel (game closed; `crates/core/examples/ffb_slots.rs`) |
| `task probe:latency` | Time the wheel's response to force steps at 60–1000 writes/s (game closed, hands off the wheel; `crates/core/examples/ffb_latency.rs`) |
| `task leds` | Sweep and blink the rev lights through the Logitech driver (G HUB running; plays no force) |
| `task release` | Check `main` is ready to release `Cargo.toml`'s version and change nothing (merging a version bump releases by itself); `-- --push` tags it and starts the Release workflow by hand, a fallback, `-- --watch` follows the run ([CI and releases](#ci-and-releases), `scripts/release.py`) |
| `task nexus:page` | Preview the Nexus mod page's summary and description from `nexus/` against the live page; `-- --apply` updates them through the v3 API (`NEXUSMODS_API_KEY`; [`nexus/README.md`](https://github.com/adam-huganir/dryverpunk/blob/main/nexus/README.md)) |
| `task settings:reds` | Regenerate the Mod Settings page (`redscript/dryverpunk/settings.reds`) from `crates/plugin/src/settings/schema.rs` |
| `task reds` | Compile the redscript against the game's scripts, Codeware and (when installed) Mod Settings, in `target/reds-check` |
| `task nativedb` | Regenerate the [Vehicle API](../references/game-api/vehicle-api.md) and [Vehicle TweakDB records](../references/game-api/vehicle-tweakdb.md) pages from NativeDB's dump (downloads it; `-- --source DIR` uses local copies) |
| `task memscan` | Rank a memory scan's offsets against a reference value (`-- --ref gear`; [Memory scan](../internals/memory-scan.md)) |
| `task overlay` | Render the [FFB video overlay](../design/ffb/overlay.md) from a recording: `-- <recording> -o overlay.mov` (ProRes 4444 with alpha), `-o frames/%05d.png`, `--burn footage.mp4 --offset <s> -o out.mp4`, or `--still <s> -o look.png` to check one frame (needs ffmpeg on the PATH; `-- --help` for every option) |
| `task telemetry:decode` | Decode a `.drvp` recording into a Markdown summary, or one stream's rows as JSON, JSONL or CSV (`-- --format json\|jsonl\|csv --stream frame\|phys\|device\|cet [file]`; [format](../design/drvp-format.md#decoding)) |
| `task docs` | Build this wiki as a static site |
| `task check` | Run the CI checks locally: `cargo fmt --check`, clippy with warnings as errors, the tests, and `task lint` |
| `task lint` | Check the CET Lua (StyLua, selene), the Python scripts (Ruff) and whitespace over every file, through pre-commit ([Linting](#linting)) |
| `task fmt` | Format all Rust code |
| `task test` | Run the workspace tests |

# Tuning VR dash mounts

Each car's VR dash HUD position comes from `crates/plugin/data/vr-dash-mounts.txt`, compiled into the plugin ([VR compatibility](../using/vr-compatibility.md)). A debug build (`task deploy`) has a numpad editor for it (`crates/plugin/src/vr_mounts.rs`, `editor`); release builds don't contain it. With the game's window in front and NumLock on, get in the car in VR:

| Key | Action |
|---|---|
| Num / | Edit mode on/off: a yellow readout on the panel shows the car's record, its mount and the step |
| Num 4 / 6 | Left / right |
| Num 8 / 2 | Up / down |
| Num 9 / 3 | Forward / back |
| Num 7 / 1 | Yaw: face more left / right (starts from the automatic angle) |
| Num + / - | Pitch: face more up / down (starts from the automatic angle) |
| Page Up / Page Down | Panel larger / smaller |
| Num 5 | Step: 1 cm, 1° and 5 % size; 5 mm, 0.5° and 2 %; 1 mm, 0.1° and 1 % |
| Num 0 | Back to the fallback mount (the Outlaw's on a car, the bike one on a motorcycle) with the automatic tilt |
| Num . | Undo the edits since the last save |
| Num * | Save this car's line |

Held nudge keys repeat. The numpad and Page Up / Page Down only act while edit mode is on. Saving writes the car's line into `crates/plugin/data/vr-dash-mounts.txt` in the source tree the DLL was built from (it needs CET's record name for the car, so CET must be running). Review the `git diff` and commit it; the next build bakes it in. Numpad Enter isn't used because Windows reports it as Enter.

# Linting

`task lint` (part of `task check`) runs these over every file through pre-commit; the hooks run them on staged files at each commit.

| Code | Tools | Settings |
| --- | --- | --- |
| Rust | rustfmt, clippy (`-D warnings`) | `rustfmt.toml`; lints in `[workspace.lints]` in the root `Cargo.toml` |
| CET Lua (`cet/`) | [StyLua](https://github.com/JohnnyMorganz/StyLua) (format), [selene](https://github.com/Kampfkarren/selene) (lint) | `stylua.toml`; `selene.toml` and `cet.yml`, which declares the globals CET and the game provide. Add a global there when the mod starts using one. |
| Python (`scripts/`) | [Ruff](https://docs.astral.sh/ruff/) (lint and format) | `ruff.toml` |
| Redscript | `task reds` compiles it against the game's scripts | Needs the game installed, so it isn't in CI or `task check` |

# CI and releases

The repo is public on GitHub at `adam-huganir/dryverpunk`. Work happens on feature branches squash-merged into `main` through pull requests ([Conventions](#conventions)).

- **CI** (`.github/workflows/ci.yaml`) runs on pushes to `main` and on pull requests. The `check` job runs on `windows-latest`, which has MSVC, CMake and LLVM: fmt (`cargo fmt --check`), clippy (`-D warnings`), the tests and a release build of the plugin. The `lint` job runs every pre-commit hook except rustfmt and clippy on Ubuntu. Each step blocks. On pull requests the `version` job (Ubuntu) runs `scripts/release.py --pr-check`: if the branch changes anything that ships (`crates/core/src/`, `crates/plugin/`, `cet/`, `redscript/`, `Cargo.toml`, `Cargo.lock` or `rust-toolchain.toml`), the version in `Cargo.toml` must not have a `v*` tag yet, so bump it in that PR. Because merging releases that version, the job also runs the release checks that don't need `main` (every hand-written version matches, a dated `CHANGELOG.md` section with no Unreleased entries left, a usable Nexus file description), so a PR that ships code is a release PR. The root `rustfmt.toml` pins `style_edition = "2024"`, so a `rustfmt.toml` in a parent folder can't change local formatting.
- **Pre-commit hooks** (`.pre-commit-config.yaml`, needs [pre-commit](https://pre-commit.com)): run `pre-commit install` once per clone. On each commit they trim trailing whitespace, fix file endings, check YAML and TOML, format and lint the staged Lua and Python files ([Linting](#linting)), run rustfmt on the staged Rust files, and run clippy with `-D warnings` when Rust or TOML files change. selene has no hook of its own, so pre-commit builds it with cargo the first time. rustfmt also formats the modules a file declares, so a commit that touches `lib.rs` can reformat other files; stage them and commit again. Install the hook only on branches that have the config file, because pre-commit refuses to commit where the file is missing.
- **Docs site** (`.github/workflows/docs.yaml`) builds this wiki with `scripts/okf_site.py` (the same build as `task docs`) and publishes it to GitHub Pages at <https://adam-huganir.github.io/dryverpunk/>. It runs on pushes to `main` that touch `docs/`, the build script or the workflow, and by hand from the Actions tab. Pull requests that touch them only build the site, so a page Kiso can't read fails before the merge.
- **Dependabot** (`.github/dependabot.yaml`) opens weekly PRs for Cargo crates and GitHub Actions, grouped. red4ext-rs, its bindings and `syn` are left out: they move by hand ([Dependency pin](#dependency-pin)).
- **Releases** (`.github/workflows/release.yaml`) run on every push to `main` and on pushed `v*` tags. On `main`, a `decide` job (Ubuntu) reads the version from `Cargo.toml`: if `v<version>` is already tagged it stops (docs and CI merges release nothing); otherwise it runs `scripts/release.py --skip-ci` and the release job tags the commit (locally, so the DLL is stamped with exactly the version), builds, pushes the tag and publishes. So merging a version-bump PR releases it. The job builds the plugin, builds the release title and page with `scripts/release_notes.py` (preview one with `uv run scripts/release_notes.py --tag v<version>`): a banner for alpha, beta and rc versions; a facts table (version and channel, date, game version and requirements from `nexus/metadata.yaml`, tested and unverified wheels from the `verified` flags in `crates/core/src/profile/`, the zip's size and SHA-256, the commit); the version's `CHANGELOG.md` section as highlights (else an annotated tag message), with a caution box for anything marked **Breaking:**; the commits since the previous `v*` tag grouped by Conventional Commit type with PR links (leaving out the version bumps, `chore(release): ...`); the issues those PRs closed; install steps; and links to the full changelog, docs, Nexus and the bug form. It publishes a GitHub release marked Latest (alpha versions aren't flagged as prereleases, since GitHub can't mark a prerelease Latest) attaching `dryverpunk-<tag>.zip` and `dryverpunk_plugin-<tag>.pdb`. The zip mirrors the game folder (`red4ext/plugins/dryverpunk/`, the redscript under `r6/scripts/dryverpunk/` (the settings page and the HUD) and the CET mod under `bin/x64/plugins/cyber_engine_tweaks/mods/dryverpunk/`), so it unpacks straight into the install. It then runs `Nexus-Mods/upload-action@v1.0.0-beta.11` (using the `NEXUSMODS_API_KEY` secret) to upload `dryverpunk-<tag>.zip`, the generated changelog and the version's file description (its entry in `nexus/file-descriptions.yaml`, at most 255 characters, read by `scripts/nexus_file_description.py`) to Nexus Mods (mod `40225`, main file `8502294`; the changelog step names the mod by its v3 ID, `14315126037793`, see [`nexus/README.md`](https://github.com/adam-huganir/dryverpunk/blob/main/nexus/README.md)), archiving the existing version, updating the mod version, and showing the requirements popup. To cut a release, bump `version` under `[workspace.package]` in the root `Cargo.toml`, add a `## v<version> — <subtitle>` section to `CHANGELOG.md` (optional — falls back to the annotated tag or commit log), add the version's short file description at the top of `nexus/file-descriptions.yaml` (required), and bump the version by hand everywhere else it's written (`Cargo.lock`, the README's status line, `nexus/metadata.yaml`, the bug form's placeholder, the example in [Reporting a bug](../using/reporting-a-bug.md)). Merging that PR releases it. `task release` checks the same by hand on an up-to-date `main` (on `main`, clean and at `origin/main`; the tag doesn't exist and the version is newer than the last one; every hand-written version matches; `CHANGELOG.md` has a dated section and no Unreleased entries left; the Nexus file description is usable; CI passed on that commit) and changes nothing; `task release -- --push` tags `v<version>` and pushes the tag, which runs the workflow for that tag (`-- --watch` follows the run). That's a fallback, for example to retry a release that failed after the merge. After the upload, the job's last step (`Update Nexus mod page`) runs `scripts/nexus_mod_page.py --apply`, which logs a preview and then sets the mod page's summary (`nexus/metadata.yaml`) and description (`nexus/description.bbcode`) through the v3 API with the same key. The upload action doesn't touch the page. The API can't set the Permissions and credits text, so if `nexus/credits.bbcode` changed since the previous tag, the step adds a warning to paste it on the site. If that step fails, the release is already out: run `task nexus:page -- --apply` locally instead of rerunning the job, which would upload the file again. `task nexus:page` also updates the page between releases. The workflow fails if the tag isn't `v` + that version, if that version has no file description (or it's empty or over 255 characters; checked before the build, so nothing is published), or if the built DLL doesn't report exactly that version (a clean build at the tag; see [Versions](#versions)).

# Versions

Every DLL and every installed copy of the CET mod says which source it came from.

- **One version number**, `[workspace.package] version` in the root `Cargo.toml`. Every crate inherits it.
- **`crates/plugin/build.rs` builds the version string** at compile time from that number and git:
  - `0.2.0`: a clean checkout at the tag `v0.2.0` (release builds);
  - `0.2.0+g1a2b3c4`: any other commit;
  - `0.2.0+g1a2b3c4.dirty`: local changes under `crates/core/src/`, `crates/plugin/`, `cet/` or the Cargo and toolchain files (edits elsewhere, such as `docs/`, don't count);
  - `0.2.0+nogit`: built without git. Setting the `DRYVERPUNK_VERSION` environment variable overrides the whole string.

  The script reruns on a commit, checkout or tag and on edits to those paths, so the string stays current without a clean build.
- **Where it shows up.** The plugin logs `loaded (version …)` and exports `Dryverpunk_Version()`. The DLL's Windows file properties carry it as `ProductVersion` and `FileVersion` (Explorer → Properties → Details, or `task version`). RED4ext's own log line shows the numeric part and the prerelease (alpha, beta or rc and its number), parsed from Cargo's prerelease at compile time; build metadata isn't shown there. Release PDBs are named after the tag.
- **CET mod.** Lua files aren't compiled, so `task deploy` and the release write `version.lua` next to them, read from the DLL's `ProductVersion` (`scripts/stamp_cet_version.ps1`). The Dryverpunk window shows that version and warns if the loaded plugin reports a different one. Without `version.lua` (files copied by hand) it shows `unknown`.

The version resource needs `rc.exe` from the Windows SDK, already a prerequisite. If it's missing, the build warns and the DLL has no file properties; the log and `Dryverpunk_Version()` still work.
