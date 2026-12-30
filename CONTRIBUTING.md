# Contributing to Dryverpunk

Thanks for helping. Dryverpunk is a RED4ext plugin in Rust, a Cyber Engine Tweaks (CET) Lua mod and some redscript. It drives Cyberpunk 2077 with a force-feedback wheel. This page is the short version. The full guide is in the docs wiki:

- [Development](docs/contributing/development.md): layout, prerequisites, every `task` command, CI and releases.
- [Adding hardware](docs/contributing/hardware.md): how to add a wheel profile, separate pedals, an external handbrake or another device.
- [Wiki conventions](docs/contributing/wiki-conventions.md): how the `docs/` pages are written.
- [Architecture](docs/design/architecture.md) and the [overview and roadmap](docs/design/overview.md).

## Reporting a problem

Open an issue with the matching form: a bug, a report for a wheel that hasn't been tested yet, or an idea. Include:

- the game version;
- the Dryverpunk version, shown in the Dryverpunk window while the CET overlay is open;
- the wheel;
- whether you play in VR;
- the end of the plugin's log (`<game>/red4ext/logs/dryverpunk_plugin-*.log`).

For security problems, see [SECURITY.md](SECURITY.md).

## Setting up

You need Windows, the [prerequisites](docs/contributing/development.md#prerequisites--dependency-pins) (Rust is pinned and installs itself; MSVC, CMake and LLVM you install), [Task](https://taskfile.dev) and [pre-commit](https://pre-commit.com).

```sh
pre-commit install   # once per clone
task plugin          # build the DLL
task check           # what CI runs: Rust format, clippy, tests, and `task lint`
```

You don't need the game to build, test or lint. You need it, closed, for `task deploy`. You also need it for `task reds`, which compiles the redscript against the game's scripts, and for checking a change in game.

## Making a change

1. **Branch from `main`.** PRs are squash-merged, so a branch ends when its PR merges; start follow-up work from `main` again.
2. **Title the PR with [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/)**, for example `fix(hud): ...` or `feat(ffb)!: ...` (`!` marks a breaking change). The scopes are in [Conventions](docs/contributing/development.md#conventions).
3. **Run `task check`**, and `task reds` if you touched redscript and have the game.
4. **Keep the docs current in the same PR.** If your change alters something a wiki page describes, update the page, and keep it short ([What to write](docs/contributing/wiki-conventions.md#what-to-write)). A result, a decision or a breaking change also gets one sentence in [`docs/log.md`](docs/log.md). `task docs` builds the site and catches pages it can't read.
5. **Update the release notes if players would notice the change:** the version's `CHANGELOG.md` section (with **Breaking:** for a changed setting or file format), its entry in `nexus/file-descriptions.yaml`, `nexus/description.bbcode` and the `README.md` feature list. If the requirements or tested game versions change, update `nexus/metadata.yaml` too, and if a credit is added, update `nexus/credits.bbcode` too ([Conventions](docs/contributing/development.md#conventions)).
6. **Say whether it was tried in game.** A change merged without an in-game check goes on [In-game checks pending](docs/contributing/in-game-checks.md), with what to look for.

## Code style

- **Comments describe the code as it is now:** what it does and why, plus safety constraints (for example "never write −1 while moving"). History goes in the commit and PR description, not in code comments or the docs: earlier versions, dates, test runs, recordings and who decided what. A comment may link to the page that explains a value.
- **Formatting is automatic:** rustfmt for Rust, StyLua for the CET Lua and Ruff for the Python scripts. The pre-commit hooks run them; `task fmt` formats the Rust.
- **The redscript settings page is generated.** Change `crates/plugin/src/settings/schema.rs`, then run `task settings:reds`.
- **Use American English** in docs and comments (tire, center, color).
- **YAML files use `.yaml`.** The only exceptions are names a tool requires (`.github/ISSUE_TEMPLATE/config.yml`, `cet.yml`).

## Outside code and licenses

The project is [MIT](LICENSE).

- **Credit every outside source in the same PR**, in [Credits and attribution](docs/references/credits.md): what was taken, where it's used, and its license. This covers code, offsets, hashes, data and ideas.
- **Don't copy code from GPL-licensed projects.** Facts such as offsets and call order are fine, with credit.

## Conduct

Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md).
